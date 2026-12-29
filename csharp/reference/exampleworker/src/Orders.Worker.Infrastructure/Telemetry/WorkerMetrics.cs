using System.Diagnostics;
using System.Diagnostics.Metrics;

using Orders.Worker.Core.Events;

namespace Orders.Worker.Infrastructure.Telemetry;

/// <summary>
/// The signals of a consumer: how fast it works, how much waits, and how much
/// needs an operator (csharp/services/eventing-and-messaging.md, Observability).
/// </summary>
internal sealed class WorkerMetrics
{
    private readonly Histogram<double> _duration;

    private QueueSnapshot _queues = new(0, 0, TimeSpan.Zero, 0);

    public WorkerMetrics(IMeterFactory meterFactory)
    {
        ArgumentNullException.ThrowIfNull(meterFactory);
#pragma warning disable CA2000 // The factory owns the meter and disposes it.
        var meter = meterFactory.Create(WorkerTelemetry.Name);
#pragma warning restore CA2000
        _duration = meter.CreateHistogram<double>(
            "messaging.process.duration", "s", "Time to handle and settle one message.");
        meter.CreateObservableGauge(
            "orders.event.pending", () => _queues.Pending, "{message}", "Messages that wait for this consumer.");
        meter.CreateObservableGauge(
            "orders.outbox.pending", () => _queues.Outbox, "{message}", "Outbox rows that the relay has not sent.");
        meter.CreateObservableGauge(
            "orders.outbox.age", () => _queues.OldestOutboxAge.TotalSeconds, "s", "Age of the oldest waiting outbox row.");
        meter.CreateObservableGauge(
            "orders.dead_letter.pending", () => _queues.DeadLetters, "{message}", "Dead letters that need an operator.");
    }

    public void MessageHandled(string outcome, TimeSpan duration)
        => _duration.Record(duration.TotalSeconds, new KeyValuePair<string, object?>("outcome", outcome));

    public void QueuesObserved(QueueSnapshot snapshot) => Volatile.Write(ref _queues, snapshot);
}

/// <summary>What waits at one moment.</summary>
internal sealed record QueueSnapshot(long Pending, long Outbox, TimeSpan OldestOutboxAge, long DeadLetters);

/// <summary>The one name of the meter and of the trace source. The host registers it.</summary>
public static class WorkerTelemetry
{
    public const string Name = "Orders.Worker";

    private static readonly ActivitySource _source = new(Name);

    /// <summary>Continues the trace of the producer.</summary>
    internal static Activity? StartProcess(CloudEvent received)
    {
        ActivityContext.TryParse(received.TraceParent, traceState: null, isRemote: true, out var parent);
        return _source.StartActivity($"process {received.Type}", ActivityKind.Consumer, parent);
    }
}
