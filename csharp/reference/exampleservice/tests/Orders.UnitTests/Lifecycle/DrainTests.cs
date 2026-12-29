using System.Net;

using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;

using Orders.UnitTests.Transport;

using Xunit;

namespace Orders.UnitTests.Lifecycle;

/// <summary>
/// The stop order of platform/operations.md (Deadlines) on a real Kestrel
/// listener. The drain delay uses the fake clock, so the test does not wait.
/// </summary>
public sealed class DrainTests
{
    [Fact]
    public async Task Stop_DrainsBeforeItClosesTheListener()
    {
        using var factory = new DrainingFactory();
        factory.UseKestrel(0);
        using var client = factory.CreateClient();
        var created = await client.CreateAsync("ref-drain");
        string order = $"/orders/{created.GetProperty("id").GetString()}";
        using var before = await client.SendAsync(HttpMethod.Get, "/readyz");
        var entered = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        var release = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        factory.Repository.BeforeEach = _ =>
        {
            entered.SetResult();
            return release.Task;
        };
#pragma warning disable CA2025 // The test awaits the task before it disposes the client.
        var slow = client.SendAsync(HttpMethod.Get, order);
#pragma warning restore CA2025
        await entered.Task.WaitAsync(TestContext.Current.CancellationToken);
        factory.Repository.BeforeEach = _ => Task.CompletedTask;

        var stop = factory.Services.GetRequiredService<IHost>().StopAsync(TestContext.Current.CancellationToken);
        using var draining = await client.SendAsync(HttpMethod.Get, "/readyz");
        using var accepted = await client.SendAsync(HttpMethod.Get, order);
        factory.Time.Advance(DrainingFactory.DrainDelay);
        bool stoppedEarly = stop.IsCompleted || slow.IsCompleted;
        release.SetResult();
        using var completed = await slow;
        await stop;

        Assert.Equal(HttpStatusCode.OK, before.StatusCode);
        Assert.Equal(HttpStatusCode.ServiceUnavailable, draining.StatusCode);
        Assert.Equal(HttpStatusCode.OK, accepted.StatusCode);
        Assert.False(stoppedEarly);
        Assert.Equal(HttpStatusCode.OK, completed.StatusCode);
        await Assert.ThrowsAsync<HttpRequestException>(() => client.SendAsync(HttpMethod.Get, "/livez"));
    }

    private sealed class DrainingFactory : OrdersApiFactory
    {
        public static readonly TimeSpan DrainDelay = TimeSpan.FromSeconds(5);

        protected override Dictionary<string, string?> Settings { get; } = new(StringComparer.Ordinal)
        {
            ["Server:DrainDelay"] = DrainDelay.ToString(),
        };
    }
}
