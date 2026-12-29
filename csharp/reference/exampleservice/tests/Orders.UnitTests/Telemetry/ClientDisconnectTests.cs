using Orders.UnitTests.Fakes;
using Orders.UnitTests.Transport;

using Xunit;

namespace Orders.UnitTests.Telemetry;

/// <summary>A client that disconnects gets no response, and the access record says so (platform/http-contract.md, Errors).</summary>
public sealed class ClientDisconnectTests
{
    [Fact]
    public async Task AccessRecord_Has499AndNoErrorIsLogged()
    {
        var token = TestContext.Current.CancellationToken;
        using var factory = new OrdersApiFactory();
        var entered = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        factory.Repository.BeforeEach = async aborted =>
        {
            entered.SetResult();
            await Task.Delay(Timeout.Infinite, aborted);
        };
        using var client = factory.CreateClient();
        using var disconnect = CancellationTokenSource.CreateLinkedTokenSource(token);

        var request = client.GetAsync(new Uri($"/orders/{Guid.CreateVersion7()}", UriKind.Relative), disconnect.Token);
        await entered.Task.WaitAsync(token);
        await disconnect.CancelAsync();
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => request);

        var record = await WaitForAccessRecordAsync(factory.Logs, token);
        Assert.Equal(("499", "client_closed_request"), (record.Field("http_status"), record.Field("code")));
        Assert.DoesNotContain(factory.Logs.Snapshot(), entry => entry.Exception is not null);
    }

    /// <summary>The server ends the request on its own thread, after the client is gone.</summary>
    private static async Task<CapturedLogRecord> WaitForAccessRecordAsync(
        CapturingLoggerProvider logs, CancellationToken token)
    {
        while (logs.AccessRecords() is [])
        {
            await Task.Delay(TimeSpan.FromMilliseconds(5), token);
        }

        return logs.AccessRecords()[0];
    }
}
