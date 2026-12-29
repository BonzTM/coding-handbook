using System.Diagnostics.Metrics;

using Grpc.Core;

using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Diagnostics.Metrics.Testing;
using Microsoft.Extensions.Logging;

using Orders.Grpc.Api.Telemetry;
using Orders.Grpc.Api.V1;
using Orders.Grpc.UnitTests.Fakes;

using Xunit;

namespace Orders.Grpc.UnitTests.Transport;

/// <summary>
/// The exception-mapping interceptor's shielding and cancellation contracts,
/// driven deterministically through the real transport with a faulting store:
/// unexpected exceptions become a generic INTERNAL (logged once server-side,
/// never leaked), and a cancellation the client did NOT cause maps to
/// DEADLINE_EXCEEDED - the server-side ceiling's signature.
/// </summary>
public sealed class ExceptionShieldingTests
{
    [Fact]
    public async Task UnexpectedStoreException_IsShieldedAsGenericInternal_AndLoggedOnce()
    {
        using var factory = new OrdersGrpcFactory(
            new ThrowingOrderStore(() => new InvalidOperationException("secret internals")));
        using var channel = factory.CreateGrpcChannel();
        using var durations = new MetricCollector<double>(
            factory.Services.GetRequiredService<IMeterFactory>(), OrdersGrpcMetrics.MeterName, "rpc.server.call.duration");
        var client = new OrdersService.OrdersServiceClient(channel);

        var exception = await Assert.ThrowsAsync<RpcException>(async () =>
            await client.GetOrderAsync(
                new GetOrderRequest { Id = Guid.CreateVersion7().ToString("D") },
                cancellationToken: TestContext.Current.CancellationToken));

        // The HTTP status is 200, so only this metric shows the failure.
        await durations.WaitForMeasurementsAsync(1, TestContext.Current.CancellationToken);
        Assert.Equal("INTERNAL", durations.LastMeasurement?.Tags["rpc.status_code"]);
        Assert.Equal("orders.v1.OrdersService/GetOrder", durations.LastMeasurement?.Tags["rpc.method"]);
        Assert.Equal(StatusCode.Internal, exception.StatusCode);
        Assert.Equal("internal error", exception.Status.Detail);
        Assert.DoesNotContain("secret", exception.ToString(), StringComparison.OrdinalIgnoreCase);

        var logged = Assert.Single(factory.Logs.Snapshot(), record => record.Level == LogLevel.Error);
        Assert.IsType<InvalidOperationException>(logged.Exception);
    }

    [Fact]
    public async Task CancellationTheClientDidNotCause_MapsToDeadlineExceeded()
    {
        // The store throws OperationCanceledException while the CLIENT's call
        // token is not cancelled - exactly what the RpcDeadlineGuard ceiling
        // produces.
        using var factory = new OrdersGrpcFactory(
            new ThrowingOrderStore(() => new OperationCanceledException()));
        using var channel = factory.CreateGrpcChannel();
        var client = new OrdersService.OrdersServiceClient(channel);

        var exception = await Assert.ThrowsAsync<RpcException>(async () =>
            await client.GetOrderAsync(
                new GetOrderRequest { Id = Guid.CreateVersion7().ToString("D") },
                cancellationToken: TestContext.Current.CancellationToken));

        Assert.Equal(StatusCode.DeadlineExceeded, exception.StatusCode);
    }
}
