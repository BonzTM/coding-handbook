using System.Diagnostics.Metrics;

namespace Orders.Grpc.Api.Telemetry;

/// <summary>
/// The business events, and the duration of each RPC (platform/operations.md,
/// Metrics). gRPC answers HTTP 200 for almost every failure, so the request
/// metric of ASP.NET Core shows no gRPC error. The meter comes from
/// IMeterFactory, so parallel tests do not share it.
/// </summary>
internal sealed class OrdersGrpcMetrics
{
    public const string MeterName = "Orders.Grpc.Api";

    /// <summary>The boundaries of the semantic conventions. The defaults of the SDK suit milliseconds.</summary>
    private static readonly InstrumentAdvice<double> _seconds = new()
    {
        HistogramBucketBoundaries = [0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1, 2.5, 5, 7.5, 10],
    };

    private readonly Histogram<double> _duration;
    private readonly Counter<long> _ordersCreated;
    private readonly Counter<long> _ordersStreamed;

    public OrdersGrpcMetrics(IMeterFactory meterFactory)
    {
        ArgumentNullException.ThrowIfNull(meterFactory);
        // The factory owns the Meter it hands out: it caches instances and
        // disposes them with the container, so disposing here would break
        // other holders of the same cached Meter.
#pragma warning disable CA2000 // Dispose objects before losing scope
        var meter = meterFactory.Create(MeterName);
#pragma warning restore CA2000
        _duration = meter.CreateHistogram(
            "rpc.server.call.duration", "s", "Duration of incoming RPCs.", tags: null, _seconds);
        _ordersCreated = meter.CreateCounter<long>(
            "orders.order.created", unit: "{order}", description: "Orders successfully created.");
        _ordersStreamed = meter.CreateCounter<long>(
            "orders.order.streamed", unit: "{order}", description: "Orders written to StreamOrders responses.");
    }

    /// <param name="method">For example <c>orders.v1.OrdersService/ListOrders</c>.</param>
    /// <param name="status">The name in the convention, for example <c>DEADLINE_EXCEEDED</c>.</param>
    /// <param name="duration">The time until the last trailer.</param>
    public void CallCompleted(string method, string status, TimeSpan duration)
        => _duration.Record(
            duration.TotalSeconds,
            new("rpc.system.name", "grpc"),
            new("rpc.method", method),
            new("rpc.status_code", status));

    public void OrderCreated() => _ordersCreated.Add(1);

    public void OrderStreamed() => _ordersStreamed.Add(1);
}
