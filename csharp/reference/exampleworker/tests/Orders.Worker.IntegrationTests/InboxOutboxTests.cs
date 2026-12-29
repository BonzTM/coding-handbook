using System.Data.Common;
using System.Security.Cryptography;
using System.Text.RegularExpressions;
using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Diagnostics;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Logging.Abstractions;
using Microsoft.Extensions.Options;
using Microsoft.Extensions.Time.Testing;
using Npgsql;
using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;
using Orders.Worker.Core.Shipments;
using Orders.Worker.Infrastructure.Data;
using Orders.Worker.Infrastructure.Messaging;
using Xunit;

namespace Orders.Worker.IntegrationTests;

/// <summary>The inbox, the outbox and the dead letters against real PostgreSQL (platform/events.md).</summary>
public sealed partial class InboxOutboxTests(WorkerFixture fixture) : IAsyncLifetime
{
    private readonly FakeTimeProvider _time = new(DateTimeOffset.UtcNow);
    private readonly RecordingPublisher _publisher = new();
    private readonly ConsumerName _consumer = new("orders-worker");
    private string _database = string.Empty;
    private DatabasePing? _ping;

    private static CancellationToken Token => TestContext.Current.CancellationToken;

    public async ValueTask InitializeAsync()
    {
        _database = await fixture.CreateDatabaseAsync(Token);
        _ping = WorkerFixture.CreatePing(_database);
    }

    public ValueTask DisposeAsync() => _ping!.DisposeAsync();

    [Fact]
    public async Task DuplicateEvent_HasOneEffect()
    {
        var placed = Events.Placed();

        Assert.True(await HandleAsync(placed));
        Assert.False(await HandleAsync(placed));

        Assert.Equal((1, 1, 1), await CountAsync());
    }

    [Fact]
    public async Task ParallelDuplicates_HaveOneEffect()
    {
        var placed = Events.Placed();

        bool[] results = await Task.WhenAll(Enumerable.Range(0, 8).Select(_ => HandleAsync(placed)));

        Assert.Single(results, applied => applied);
        Assert.Equal((1, 1, 1), await CountAsync());
    }

    [Theory]
    [InlineData(false)]
    [InlineData(true)]
    public async Task LostConnectionAtTheCommit_HasOneEffect(bool afterCommit)
    {
        await HandleAsync(Events.Placed(), new CommitFailure(afterCommit));

        Assert.Equal((1, 1, 1), await CountAsync());
    }

    [Fact]
    public async Task SecondEventForOneOrder_IsRejected_AndLeavesNothing()
    {
        await HandleAsync(Events.Placed("order-1"));

        await Assert.ThrowsAsync<RejectedEventException>(() => HandleAsync(Events.Placed("order-1")));

        Assert.Equal((1, 1, 1), await CountAsync());
    }

    [Fact]
    public async Task Relay_SendsInOrder_Once()
    {
        for (int i = 0; i < 3; i++)
        {
            await HandleAsync(Events.Placed());
        }

        var first = await RelayAsync();
        var second = await RelayAsync();

        Assert.Equal((3, 0), (first.Sent, second.Sent));
        await using var db = WorkerFixture.CreateContext(_database);
        Assert.Equal(
            await db.OutboxMessages.OrderBy(m => m.Sequence).Select(m => m.EventId).ToArrayAsync(Token),
            _publisher.MessageIds);
    }

    [Fact]
    public async Task Relay_StopsAtAFailure_AndContinuesThereLater()
    {
        for (int i = 0; i < 3; i++)
        {
            await HandleAsync(Events.Placed());
        }

        _publisher.FailAt = 2;
        var broken = await RelayAsync();
        _publisher.FailAt = null;
        var repaired = await RelayAsync();

        Assert.Equal(1, broken.Sent);
        Assert.NotNull(broken.Failure);
        Assert.Equal(2, repaired.Sent);
        Assert.Equal(3, _publisher.MessageIds.Distinct().Count());
        Assert.Equal(3, _publisher.MessageIds.Count);
    }

    /// <summary>One event that the broker never takes must not stop the others (platform/events.md, Publish).</summary>
    [Fact]
    public async Task RefusedRow_BecomesADeadLetter_AndLaterRowsAreSent()
    {
        await HandleAsync(Events.Placed());
        await HandleAsync(Events.Placed());
        string refused = await FirstWaitingAsync();
        _publisher.Refused = refused;

        var passes = new List<RelayResult>();
        for (int i = 0; i < RetryPolicy.MaxAttempts; i++)
        {
            passes.Add(await RelayAsync());
        }

        var next = await RelayAsync();
        _publisher.Refused = null;
        var redriven = await RedriveAsync(DeadLetterClass.Exhausted);

        Assert.Equal([false, false, false, false, true], passes.Select(pass => pass.IsRowMoved));
        Assert.Equal((1, null), (next.Sent, next.Failure));
        Assert.Equal((1, 0), Counts(redriven));
        Assert.Equal(refused, _publisher.EventIds[^1]);
    }

    /// <summary>A server can end sessions that are idle in a transaction. The relay needs more time than that.</summary>
    [Fact]
    public async Task SlowPublish_OutlivesTheIdleLimitOfTheServer()
    {
        await HandleAsync(Events.Placed());
        _publisher.During = token => Task.Delay(TimeSpan.FromMilliseconds(600), token);
        await using var db = WorkerFixture.CreateContext(
            _database + ";Options=-c idle_in_transaction_session_timeout=200");

        var result = await new OutboxRelay(db, _publisher, _time).PublishPendingAsync(Token);

        Assert.Equal((1, null), (result.Sent, result.Failure));
        Assert.Equal(0, (await RelayAsync()).Sent); // The mark is committed.
    }

    /// <summary>The limit of the batch ends the pass and not the commit, so no event is sent twice.</summary>
    [Fact]
    public async Task SlowBroker_GetsEachEventOnce()
    {
        for (int i = 0; i < 4; i++)
        {
            await HandleAsync(Events.Placed());
        }

        _publisher.During = _ =>
        {
            _time.Advance(OutboxRelay.BatchLimit / 2);
            return Task.CompletedTask;
        };

        var first = await RelayAsync();
        var second = await RelayAsync();
        var third = await RelayAsync();

        Assert.Equal((2, 2, 0), (first.Sent, second.Sent, third.Sent));
        Assert.Equal(4, _publisher.MessageIds.Count);
        Assert.Equal(4, _publisher.MessageIds.Distinct().Count());
    }

    [Fact]
    public async Task HangingPublish_KeepsTheMarksOfTheEarlierOnes()
    {
        await HandleAsync(Events.Placed());
        await HandleAsync(Events.Placed());
        _publisher.During = async token =>
        {
            if (_publisher.MessageIds.Count == 1)
            {
                _time.Advance(OutboxRelay.PublishTimeout);
                await Task.Delay(Timeout.Infinite, token);
            }
        };

        var broken = await RelayAsync();
        _publisher.During = _ => Task.CompletedTask;
        var repaired = await RelayAsync();

        Assert.Equal(1, broken.Sent);
        Assert.IsAssignableFrom<OperationCanceledException>(broken.Failure);
        Assert.Equal(1, repaired.Sent);
        Assert.Equal(2, _publisher.MessageIds.Distinct().Count());
        Assert.Equal(2, _publisher.MessageIds.Count);
    }

    [Fact]
    public async Task UnreachableBroker_CountsNoRefusal()
    {
        await HandleAsync(Events.Placed());
        _publisher.FailAt = 1;
        for (int i = 0; i < 10; i++)
        {
            await RelayAsync();
        }

        await using var db = WorkerFixture.CreateContext(_database);
        Assert.Equal(0, (await db.OutboxMessages.SingleAsync(Token)).Refusals);
        Assert.False(await db.DeadLetters.AnyAsync(Token));
    }

    [Fact]
    public async Task TwoConsumersInOneDatabase_BothApplyTheEvent()
    {
        var placed = Events.Placed();
        var other = new ConsumerName("billing-worker");
        await using var db = WorkerFixture.CreateContext(_database);
        Assert.True(await HandleAsync(placed));

        int attempt = await new DeliveryStore(db, _ping!, other, _time).BeginAttemptAsync(placed, Token);
        await db.Shipments.ExecuteDeleteAsync(Token); // The other consumer has its own table in a real service.
        var shipment = await new ShipmentRequester(new ShipmentStore(db, other, _time), _time).HandleAsync(placed, Token);

        Assert.Equal(1, attempt);
        Assert.NotNull(shipment);
        Assert.Equal(0, await BeginAttemptAsync(placed));
    }

    [Fact]
    public async Task SecondRelay_DoesNothing_WhileTheFirstRuns()
    {
        await HandleAsync(Events.Placed());
        var entered = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        var release = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        _publisher.During = _ =>
        {
            _publisher.During = _ => Task.CompletedTask; // Only the first relay waits.
            entered.SetResult();
            return release.Task;
        };

        var first = RelayAsync();
        await entered.Task.WaitAsync(Token);
        var second = await RelayAsync();
        release.SetResult();

        Assert.Equal(0, second.Sent);
        Assert.Equal(1, (await first).Sent);
        Assert.Single(_publisher.MessageIds);
    }

    [Fact]
    public async Task DeadLetter_IsStoredOnce_AndRedriven()
    {
        byte[] body = Events.Placed().ToJson();
        await AddDeadLetterAsync(DeadLetterClass.Exhausted, body);
        await AddDeadLetterAsync(DeadLetterClass.Exhausted, body);
        await AddDeadLetterAsync(DeadLetterClass.Invalid, "broken"u8.ToArray());

        var exhausted = await RedriveAsync(DeadLetterClass.Exhausted);
        var again = await RedriveAsync(DeadLetterClass.Exhausted);
        var invalid = await RedriveAsync(DeadLetterClass.Invalid);

        Assert.Equal([(1, 0), (0, 0), (0, 1)], [Counts(exhausted), Counts(again), Counts(invalid)]);
        Assert.Equal((1, 1, 1), await CountAsync());
    }

    /// <summary>
    /// The second letter fails, and an operator runs the command again at once. The
    /// broker has the second event twice, because only the mark failed. The inbox of
    /// the consumer drops one, and no event is lost.
    /// </summary>
    [Fact]
    public async Task FailedRedrive_PublishesEachRefusedEvent_OldestFirst()
    {
        var (placed, _) = await RedriveWithOneFailureAsync(DeadLetterRecord.Outbox);

        Assert.Equal([placed[0].Id, placed[1].Id, placed[2].Id, placed[1].Id], _publisher.EventIds);
        Assert.Equal(4, _publisher.MessageIds.Except(placed.Select(item => item.Id)).Count());
    }

    [Fact]
    public async Task FailedRedrive_AppliesEachReceivedEventOnce()
    {
        var (_, afterFailure) = await RedriveWithOneFailureAsync(_consumer.Value);

        Assert.Equal((2, 2, 2), afterFailure); // The effect of the second letter went back with its mark.
        Assert.Equal((3, 3, 3), await CountAsync());
    }

    [Fact]
    public async Task RefusedLetter_Stays_AndTheLaterOnesArePublished()
    {
        var placed = await AddThreeLettersAsync(DeadLetterRecord.Outbox);
        _publisher.Refused = placed[0].Id;

        var refused = await RedriveAsync(DeadLetterClass.Exhausted);
        _publisher.Refused = null;
        var repaired = await RedriveAsync(DeadLetterClass.Exhausted);

        string fingerprint = Convert.ToHexStringLower(SHA256.HashData(placed[0].ToJson()));
        Assert.Equal((2, false), (refused.Applied, refused.IsStopped));
        Assert.Equal([$"outbox {fingerprint}"], refused.Remaining);
        Assert.Equal((1, 0), Counts(repaired));
        Assert.Equal([placed[1].Id, placed[2].Id, placed[0].Id], _publisher.EventIds);
    }

    [Fact]
    public async Task SilentBroker_StopsTheRedriveAtOnce()
    {
        await AddThreeLettersAsync(DeadLetterRecord.Outbox);
        _publisher.IsDown = true;
        int tries = 0;
        _publisher.During = _ =>
        {
            tries++;
            return Task.CompletedTask;
        };

        var result = await RedriveAsync(DeadLetterClass.Exhausted);

        Assert.Equal((0, 3, true, 1), (result.Applied, result.Remaining.Count, result.IsStopped, tries));
    }

    [Fact]
    public async Task Attempts_AreCountedForEachEvent_UntilItIsProcessed()
    {
        var placed = Events.Placed();

        int first = await BeginAttemptAsync(placed);
        int second = await BeginAttemptAsync(placed);
        await TakeBackAttemptAsync(placed);
        int afterOutage = await BeginAttemptAsync(placed);
        int other = await BeginAttemptAsync(Events.Placed());
        Assert.True(await HandleAsync(placed));
        int processed = await BeginAttemptAsync(placed);

        Assert.Equal([1, 2, 2, 1, 0], [first, second, afterOutage, other, processed]);
    }

    /// <summary>The handler and the relay use the whole pool. That is load, and not an outage.</summary>
    [Fact]
    public async Task Ping_IgnoresAFullPool_AndReportsAnOutage()
    {
        string single = new NpgsqlConnectionStringBuilder(_database) { MaxPoolSize = 1 }.ConnectionString;
        await using var busy = WorkerFixture.CreateContext(single);
        await busy.Database.OpenConnectionAsync(Token);
        await using var ping = WorkerFixture.CreatePing(single);
        await using var down = WorkerFixture.CreatePing("Host=127.0.0.1;Port=1;Database=worker");

        Assert.True(await ping.AnswersAsync(Token));
        Assert.False(await down.AnswersAsync(Token));
    }

    [Fact]
    public async Task Retention_KeepsWaitingAndRecentRows()
    {
        await HandleAsync(Events.Placed());
        await RelayAsync();
        _time.Advance(TimeSpan.FromDays(31));
        await HandleAsync(Events.Placed());
        await using var services = new ServiceCollection()
            .AddScoped(_ => WorkerFixture.CreateContext(_database)).BuildServiceProvider();
        using var retention = new RetentionService(
            services.GetRequiredService<IServiceScopeFactory>(),
            _time,
            Options.Create(new RetentionOptions()),
            NullLogger<RetentionService>.Instance);

        await retention.DeleteExpiredAsync(Token);

        Assert.Equal((2, 1, 1), await CountAsync());
    }

    [Fact]
    public async Task Names_AreSnakeCase()
    {
        await using var db = WorkerFixture.CreateContext(_database);

        string[] names = await db.Database.SqlQuery<string>($"""
            SELECT table_name || '.' || column_name AS "Value" FROM information_schema.columns
            WHERE table_schema = 'public' AND table_name <> '__EFMigrationsHistory'
            """).ToArrayAsync(Token);

        Assert.NotEmpty(names);
        Assert.All(names, name => Assert.Matches(SnakeCase(), name));
    }

    [GeneratedRegex("^[a-z0-9_]+[.][a-z0-9_]+$")]
    private static partial Regex SnakeCase();

    private async Task<bool> HandleAsync(CloudEvent placed, IInterceptor? interceptor = null)
    {
        await using var db = WorkerFixture.CreateContext(_database, interceptor is null ? [] : [interceptor]);
        return await new ShipmentRequester(new ShipmentStore(db, _consumer, _time), _time).HandleAsync(placed, Token) is not null;
    }

    private async Task<string> FirstWaitingAsync()
    {
        await using var db = WorkerFixture.CreateContext(_database);
        return await db.OutboxMessages.OrderBy(m => m.Sequence).Select(m => m.EventId).FirstAsync(Token);
    }

    private async Task<RelayResult> RelayAsync()
    {
        await using var db = WorkerFixture.CreateContext(_database);
        return await new OutboxRelay(db, _publisher, _time).PublishPendingAsync(Token);
    }

    /// <summary>The mark of the second letter fails in the first run.</summary>
    private async Task<(CloudEvent[] Placed, (int, int, int) AfterFailure)> RedriveWithOneFailureAsync(string queue)
    {
        var placed = await AddThreeLettersAsync(queue);
        await using var owner = fixture.CreateOwnerContext(_database);
        await owner.Database.ExecuteSqlAsync(
            $"ALTER TABLE dead_letters ADD CONSTRAINT broken CHECK (redriven_at IS NULL OR reason <> 'letter 2')", Token);
        var first = await RedriveAsync(DeadLetterClass.Exhausted);
        var afterFailure = await CountAsync();
        await owner.Database.ExecuteSqlAsync($"ALTER TABLE dead_letters DROP CONSTRAINT broken", Token);
        var second = await RedriveAsync(DeadLetterClass.Exhausted);
        var third = await RedriveAsync(DeadLetterClass.Exhausted);

        Assert.Equal([(2, 1), (1, 0), (0, 0)], [Counts(first), Counts(second), Counts(third)]);
        return (placed, afterFailure);
    }

    private async Task<CloudEvent[]> AddThreeLettersAsync(string queue)
    {
        CloudEvent[] placed = [Events.Placed("order-1"), Events.Placed("order-2"), Events.Placed("order-3")];
        await using var db = WorkerFixture.CreateContext(_database);
        foreach (var (index, item) in placed.Index())
        {
            var letter = new DeadLetter(DeadLetterClass.Exhausted, $"letter {index + 1}", 5, item.ToJson());
            await db.AddDeadLetterAsync(queue, letter, _time.GetUtcNow(), Token);
            _time.Advance(TimeSpan.FromSeconds(1));
        }

        return placed;
    }

    private static (int Applied, int Remaining) Counts(RedriveResult result)
        => (result.Applied, result.Remaining.Count);

    private async Task AddDeadLetterAsync(DeadLetterClass deadLetterClass, byte[] body)
    {
        await using var db = WorkerFixture.CreateContext(_database);
        await new DeliveryStore(db, _ping!, _consumer, _time).AddDeadLetterAsync(new DeadLetter(deadLetterClass, "reason", 5, body), Token);
    }

    private async Task<int> BeginAttemptAsync(CloudEvent placed)
    {
        await using var db = WorkerFixture.CreateContext(_database);
        return await new DeliveryStore(db, _ping!, _consumer, _time).BeginAttemptAsync(placed, Token);
    }

    private async Task TakeBackAttemptAsync(CloudEvent placed)
    {
        await using var db = WorkerFixture.CreateContext(_database);
        await new DeliveryStore(db, _ping!, _consumer, _time).TakeBackAttemptAsync(placed, Token);
    }

    private async Task<RedriveResult> RedriveAsync(DeadLetterClass deadLetterClass)
    {
        await using var db = WorkerFixture.CreateContext(_database);
        var requester = new ShipmentRequester(new ShipmentStore(db, _consumer, _time), _time);
        return await new DeadLetterRedriver(
            db, _ping!, _publisher, _consumer, requester, _time, NullLogger<DeadLetterRedriver>.Instance).RedriveAsync(deadLetterClass, Token);
    }

    private async Task<(int Shipments, int Inbox, int Outbox)> CountAsync()
    {
        await using var db = WorkerFixture.CreateContext(_database);
        return (
            await db.Shipments.CountAsync(Token),
            await db.InboxMessages.CountAsync(Token),
            await db.OutboxMessages.CountAsync(Token));
    }

    private sealed class RecordingPublisher : IEventPublisher
    {
        public List<string> MessageIds { get; } = [];

        public List<string> EventIds { get; } = [];

        public int? FailAt { get; set; }

        public bool IsDown { get; set; }

        /// <summary>The ID of the event that a working broker does not take.</summary>
        public string? Refused { get; set; }

        public Func<CancellationToken, Task> During { get; set; } = _ => Task.CompletedTask;

        public Task<bool> IsReachableAsync(CancellationToken cancellationToken) => Task.FromResult(!IsDown);

        public async Task PublishAsync(
            string messageId, string eventType, ReadOnlyMemory<byte> body, CancellationToken cancellationToken)
        {
            await During(cancellationToken);
            string eventId = CloudEvent.Parse(body.Span).Id;
            if (eventId == Refused)
            {
                throw new EventRefusedException("too large");
            }

            if (IsDown || MessageIds.Count + 1 == FailAt)
            {
                throw new InvalidOperationException("The broker does not answer.");
            }

            MessageIds.Add(messageId);
            EventIds.Add(eventId);
        }
    }

    /// <summary>Loses the connection at the first commit, before or after PostgreSQL commits.</summary>
    private sealed class CommitFailure(bool afterCommit) : DbTransactionInterceptor
    {
        private bool _done;

        public override async ValueTask<InterceptionResult> TransactionCommittingAsync(
            DbTransaction transaction,
            TransactionEventData eventData,
            InterceptionResult result,
            CancellationToken cancellationToken = default)
        {
            ArgumentNullException.ThrowIfNull(transaction);
            if (_done)
            {
                return result;
            }

            _done = true;
            await (afterCommit
                ? transaction.CommitAsync(cancellationToken)
                : transaction.RollbackAsync(cancellationToken));
            throw new NpgsqlException("connection lost during commit", new IOException("connection reset"));
        }
    }
}
