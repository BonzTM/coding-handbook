using System.Diagnostics;
using System.Security.Cryptography;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;
using Orders.Worker.Infrastructure.Data;

using Xunit;

namespace Orders.Worker.IntegrationTests;

/// <summary>
/// The real program with a real broker, because an operator or a Job sees only the
/// output and the exit code (platform/events.md, Retry And Dead Letters).
/// </summary>
[Collection(WorkerFixture.SharedStream)]
public sealed class RedriveCommandTests(WorkerFixture fixture)
{
    private static readonly TimeSpan _limit = TimeSpan.FromSeconds(60);

    private static CancellationToken Token => TestContext.Current.CancellationToken;

    /// <summary>The first letter is over the size limit of the server, so NATS refuses it.</summary>
    [Fact(Timeout = 60_000)]
    public async Task RefusedLetter_IsNamed_TheOthersArrive_AndTheExitCodeIsOne()
    {
        var token = TestContext.Current.CancellationToken; // It ends with the timeout of the test.
        string database = await fixture.CreateDatabaseAsync(token);
        await using var broker = fixture.CreateBroker($"test-{Guid.NewGuid():N}");
        await using var deliveries = broker.ReadAllAsync(token).GetAsyncEnumerator(token);
        var next = deliveries.MoveNextAsync().AsTask(); // It makes the stream and the consumer.
        while (!broker.IsReceiving)
        {
            await Task.Delay(TimeSpan.FromMilliseconds(20), token);
        }

        CloudEvent[] placed = [Events.Placed(new string('x', 2 * 1024 * 1024)), Events.Placed(), Events.Placed()];
        await AddLettersAsync(database, placed);

        var (exitCode, errors) = await RunAsync("exhausted", database, fixture.NatsServers);

        await next;
        List<string> arrived = [await TakeAsync(deliveries.Current)];
        while (arrived[^1] != placed[2].Id)
        {
            await deliveries.MoveNextAsync();
            arrived.Add(await TakeAsync(deliveries.Current));
        }

        Assert.Equal([placed[1].Id, placed[2].Id], arrived.TakeLast(2)); // Older events come from other tests.
        Assert.Equal(1, exitCode);
        Assert.Equal([$"not redriven: {Name(placed[0])}"], errors);
    }

    [Fact]
    public async Task SilentBroker_NamesEveryLetter_AndTheExitCodeIsOne()
    {
        string database = await fixture.CreateDatabaseAsync(Token);
        CloudEvent[] placed = [Events.Placed(), Events.Placed()];
        await AddLettersAsync(database, placed);

        var (exitCode, errors) = await RunAsync("exhausted", database, "nats://127.0.0.1:1");

        Assert.Equal(1, exitCode);
        Assert.Equal(
            [
                $"not redriven: {Name(placed[0])}",
                $"not redriven: {Name(placed[1])}",
                "stopped: the database or the broker does not answer",
            ],
            errors);
    }

    private static async Task<string> TakeAsync(Delivery delivery)
    {
        await delivery.AcknowledgeAsync(Token);
        return CloudEvent.Parse(delivery.Body.Span).Id;
    }

    private static string Name(CloudEvent item)
        => $"outbox {Convert.ToHexStringLower(SHA256.HashData(item.ToJson()))}";

    private static async Task AddLettersAsync(string database, CloudEvent[] events)
    {
        await using var db = WorkerFixture.CreateContext(database);
        var time = DateTimeOffset.UtcNow;
        foreach (var (index, item) in events.Index())
        {
            await db.AddDeadLetterAsync(
                DeadLetterRecord.Outbox,
                new DeadLetter(DeadLetterClass.Exhausted, "refused", 5, item.ToJson()),
                time.AddSeconds(index),
                Token);
        }
    }

    private static async Task<(int ExitCode, string[] Errors)> RunAsync(string letterClass, string database, string servers)
    {
        var start = new ProcessStartInfo("dotnet")
        {
            ArgumentList = { Path.Combine(AppContext.BaseDirectory, "Orders.Worker.dll"), "--redrive", letterClass },
            WorkingDirectory = AppContext.BaseDirectory,
            RedirectStandardError = true,
            RedirectStandardOutput = true,
            Environment =
            {
                ["ASPNETCORE_ENVIRONMENT"] = "Test",
                ["ConnectionStrings__Default"] = database,
                ["Broker__Servers"] = servers,
            },
        };
        using var limit = CancellationTokenSource.CreateLinkedTokenSource(Token);
        limit.CancelAfter(_limit);
        using var program = Process.Start(start)!;
        try
        {
            var output = program.StandardOutput.ReadToEndAsync(limit.Token);
            string errors = await program.StandardError.ReadToEndAsync(limit.Token);
            await output;
            await program.WaitForExitAsync(limit.Token);
            return (program.ExitCode, errors.Split('\n', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries));
        }
        finally
        {
            program.Kill(entireProcessTree: true); // It does nothing after the exit.
        }
    }
}
