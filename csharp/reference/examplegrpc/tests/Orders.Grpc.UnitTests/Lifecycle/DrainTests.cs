using System.Net;

using Grpc.Health.V1;

using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;

using Orders.Grpc.Api.V1;
using Orders.Grpc.UnitTests.Transport;

using Xunit;

namespace Orders.Grpc.UnitTests.Lifecycle;

/// <summary>During the drain delay both health endpoints fail, and calls still succeed (platform/operations.md, Deadlines).</summary>
public sealed class DrainTests
{
    [Fact]
    public async Task Stop_FailsReadiness_AndStillServes()
    {
        var token = TestContext.Current.CancellationToken;
        using var factory = new DrainingFactory();
        using var http = factory.CreateClient();
        using var channel = factory.CreateGrpcChannel();
        var health = new Health.HealthClient(channel);
        var orders = new OrdersService.OrdersServiceClient(channel);
        using var before = await http.GetAsync(new Uri("/readyz", UriKind.Relative), token);

        var stop = factory.Services.GetRequiredService<IHost>().StopAsync(token);
        using var during = await http.GetAsync(new Uri("/readyz", UriKind.Relative), token);
        var status = await health.CheckAsync(new HealthCheckRequest(), cancellationToken: token);
        await orders.ListOrdersAsync(new ListOrdersRequest(), cancellationToken: token);
        bool stoppedEarly = stop.IsCompleted;
        factory.Time.Advance(DrainingFactory.DrainDelay);
        await stop;

        Assert.Equal(HttpStatusCode.OK, before.StatusCode);
        Assert.Equal(HttpStatusCode.ServiceUnavailable, during.StatusCode);
        Assert.Equal(HealthCheckResponse.Types.ServingStatus.NotServing, status.Status);
        Assert.False(stoppedEarly);
    }

    private sealed class DrainingFactory : OrdersGrpcFactory
    {
        public static readonly TimeSpan DrainDelay = TimeSpan.FromSeconds(5);

        protected override Dictionary<string, string?> Settings { get; } = new(StringComparer.Ordinal)
        {
            ["Server:DrainDelay"] = DrainDelay.ToString(),
        };
    }
}
