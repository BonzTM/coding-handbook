using System.Data.Common;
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
    private string _database = string.Empty;

    private static CancellationToken Token => TestContext.Current.CancellationToken;

    public async ValueTask InitializeAsync() => _database = await fixture.CreateDatabaseAsync(Token);

    public ValueTask DisposeAsync() => ValueTask.CompletedTask;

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
            _publisher.EventIds);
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
        Assert.Equal(3, _publisher.EventIds.Distinct().Count());
        Assert.Equal(3, _publisher.EventIds.Count);
    }

    [Fact]
    public async Task SecondRelay_DoesNothing_WhileTheFirstRuns()
    {
        await HandleAsync(Events.Placed());
        var entered = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        var release = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        _publisher.During = () =>
        {
            _publisher.During = () => Task.CompletedTask; // Only the first relay waits.
            entered.SetResult();
            return release.Task;
        };

        var first = RelayAsync();
        await entered.Task.WaitAsync(Token);
        var second = await RelayAsync();
        release.SetResult();

        Assert.Equal(0, second.Sent);
        Assert.Equal(1, (await first).Sent);
        Assert.Single(_publisher.EventIds);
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

        Assert.Equal((1, 0), exhausted);
        Assert.Equal((0, 0), again);
        Assert.Equal((0, 1), invalid);
        Assert.Equal((1, 1, 1), await CountAsync());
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

    [Fact]
    public async Task Store_ReportsAnOutage()
    {
        await using var up = WorkerFixture.CreateContext(_database);
        await using var down = WorkerFixture.CreateContext("Host=127.0.0.1;Port=1;Database=worker");

        Assert.True(await new DeliveryStore(up, _time).IsAvailableAsync(Token));
        Assert.False(await new DeliveryStore(down, _time).IsAvailableAsync(Token));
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
        return await new ShipmentRequester(new ShipmentStore(db, _time), _time).HandleAsync(placed, Token) is not null;
    }

    private async Task<RelayResult> RelayAsync()
    {
        await using var db = WorkerFixture.CreateContext(_database);
        return await new OutboxRelay(db, _publisher, _time).PublishPendingAsync(Token);
    }

    private async Task AddDeadLetterAsync(DeadLetterClass deadLetterClass, byte[] body)
    {
        await using var db = WorkerFixture.CreateContext(_database);
        await new DeliveryStore(db, _time).AddDeadLetterAsync(new DeadLetter(deadLetterClass, "reason", 5, body), Token);
    }

    private async Task<int> BeginAttemptAsync(CloudEvent placed)
    {
        await using var db = WorkerFixture.CreateContext(_database);
        return await new DeliveryStore(db, _time).BeginAttemptAsync(placed, Token);
    }

    private async Task TakeBackAttemptAsync(CloudEvent placed)
    {
        await using var db = WorkerFixture.CreateContext(_database);
        await new DeliveryStore(db, _time).TakeBackAttemptAsync(placed, Token);
    }

    private async Task<(int Applied, int Failed)> RedriveAsync(DeadLetterClass deadLetterClass)
    {
        await using var db = WorkerFixture.CreateContext(_database);
        var requester = new ShipmentRequester(new ShipmentStore(db, _time), _time);
        return await new DeadLetterRedriver(db, requester, _time).RedriveAsync(deadLetterClass, Token);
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
        public List<string> EventIds { get; } = [];

        public int? FailAt { get; set; }

        public Func<Task> During { get; set; } = () => Task.CompletedTask;

        public async Task PublishAsync(
            string eventId, string eventType, ReadOnlyMemory<byte> body, CancellationToken cancellationToken)
        {
            await During();
            if (EventIds.Count + 1 == FailAt)
            {
                throw new InvalidOperationException("The broker does not answer.");
            }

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
