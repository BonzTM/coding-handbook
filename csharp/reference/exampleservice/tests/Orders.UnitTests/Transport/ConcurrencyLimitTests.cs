using System.Net;

using Microsoft.AspNetCore.Server.Kestrel.Core;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Options;

using Xunit;

namespace Orders.UnitTests.Transport;

/// <summary>An overloaded instance refuses new work and finishes what it has.</summary>
public sealed class ConcurrencyLimitTests : IDisposable
{
    private readonly OneRequestFactory _factory = new();
    private readonly HttpClient _client;

    public ConcurrencyLimitTests()
    {
        _client = _factory.CreateClient();
    }

    [Fact]
    public async Task RequestOverTheLimit_IsRefusedAtOnce()
    {
        var entered = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        var release = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        _factory.Repository.BeforeEach = _ =>
        {
            entered.TrySetResult();
            return release.Task;
        };
        var first = _client.PostOrderAsync(OrdersClient.OrderBody());
        await entered.Task.WaitAsync(TestContext.Current.CancellationToken);

        using var refused = await _client.SendAsync(HttpMethod.Get, "/orders");
        using var probe = await _client.SendAsync(HttpMethod.Get, "/livez");
        release.SetResult();
        using var finished = await first;
        using var next = await _client.SendAsync(HttpMethod.Get, "/orders");

        Assert.Equal(HttpStatusCode.ServiceUnavailable, refused.StatusCode);
        Assert.Equal("overloaded", (await refused.ReadJsonAsync()).GetProperty("code").GetString());
        Assert.Equal(TimeSpan.FromSeconds(1), refused.Headers.RetryAfter?.Delta);
        Assert.Equal(
            [HttpStatusCode.OK, HttpStatusCode.Created, HttpStatusCode.OK],
            [probe.StatusCode, finished.StatusCode, next.StatusCode]);
    }

    /// <summary>The proxy in front must be the side that closes an idle connection.</summary>
    [Fact]
    public void KeepAlive_IsTheValueOfThePlatform()
    {
        var limits = _factory.Services.GetRequiredService<IOptions<KestrelServerOptions>>().Value.Limits;

        Assert.Equal(TimeSpan.FromSeconds(120), limits.KeepAliveTimeout);
    }

    public void Dispose()
    {
        _client.Dispose();
        _factory.Dispose();
    }

    private sealed class OneRequestFactory : OrdersApiFactory
    {
        protected override Dictionary<string, string?> Settings { get; } = new(StringComparer.Ordinal)
        {
            ["Server:MaxConcurrentRequests"] = "1",
        };
    }
}
