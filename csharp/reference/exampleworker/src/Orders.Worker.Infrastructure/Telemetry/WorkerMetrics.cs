using System.Diagnostics;
using System.Diagnostics.Metrics;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;
using Orders.Worker.Infrastructure.Messaging;

namespace Orders.Worker.Infrastructure.Telemetry;

/// <summary>
/// The signals of a consumer: how fast it works, how much waits, and how much
/// needs an operator (csharp/services/eventing-and-messaging.md, Observability).
/// </summary>
internal sealed class WorkerMetrics
{
    /// <summary>
    /// The boundaries of the semantic conventions. The defaults of the SDK suit
    /// milliseconds, and almost every value would be in one bucket.
    /// </summary>
    private static readonly InstrumentAdvice<double> _seconds = new()
    {
        HistogramBucketBoundaries = [0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1, 2.5, 5, 7.5, 10],
    };

    private readonly Histogram<double> _duration;
    private readonly Counter<long> _unsettled;

    private readonly TimeProvider _time;

    private Backlog _backlog = new(0, null);
    private TableSnapshot _tables = new(0, null, 0);

    public WorkerMetrics(IMeterFactory meterFactory, OutageState outage, TimeProvider time)
    {
        ArgumentNullException.ThrowIfNull(meterFactory);
        _time = time;
#pragma warning disable CA2000 // The factory owns the meter and disposes it.
        var meter = meterFactory.Create(WorkerTelemetry.Name);
#pragma warning restore CA2000
        _duration = meter.CreateHistogram<double>(
            "messaging.process.duration", "s", "Time to handle and settle one message.", tags: null, _seconds);
        _unsettled = meter.CreateCounter<long>(
            "orders.event.unsettled", "{message}", "Failed acknowledgements and returns. The broker delivers the message again.");
        meter.CreateObservableGauge(
            "orders.event.pending", () => _backlog.Messages, "{message}", "Messages that wait for this consumer.");
        meter.CreateObservableGauge(
            "orders.event.age", () => Age(_backlog.Oldest), "s", "Age of the oldest waiting message.");
        meter.CreateObservableGauge(
            "orders.outbox.pending", () => _tables.Outbox, "{message}", "Outbox rows that the relay has not sent.");
        meter.CreateObservableGauge(
            "orders.outbox.age", () => Age(_tables.OldestOutbox), "s", "Age of the oldest waiting outbox row.");
        meter.CreateObservableGauge(
            "orders.dead_letter.pending", () => _tables.DeadLetters, "{message}", "Dead letters that need an operator.");
        meter.CreateObservableGauge(
            "orders.store.outage", () => outage.IsActive ? 1 : 0, "1", "1 while the consumer waits for its store.");
    }

    public void MessageHandled(string outcome, TimeSpan duration)
        => _duration.Record(duration.TotalSeconds, new KeyValuePair<string, object?>("outcome", outcome));

    public void SettlementFailed() => _unsettled.Add(1);

    public void BacklogObserved(Backlog backlog) => Volatile.Write(ref _backlog, backlog);

    public void TablesObserved(TableSnapshot tables) => Volatile.Write(ref _tables, tables);

    /// <summary>Calculated at the time of the export, so it also rises while no measurement succeeds.</summary>
    private double Age(DateTimeOffset? since) => since is null ? 0 : (_time.GetUtcNow() - since.Value).TotalSeconds;
}

/// <summary>What waits in the tables.</summary>
internal sealed record TableSnapshot(long Outbox, DateTimeOffset? OldestOutbox, long DeadLetters);

/// <summary>The one name of the meter and of the trace source. The host registers it.</summary>
public static class WorkerTelemetry
{
    public const string Name = "Orders.Worker";
    public const string AuditCategory = "Orders.Worker.Audit";

    private static readonly ActivitySource _source = new(Name);

    /// <summary>Continues the trace of the producer.</summary>
    internal static Activity? StartProcess(CloudEvent received)
    {
        ActivityContext.TryParse(received.TraceParent, traceState: null, isRemote: true, out var parent);
        return _source.StartActivity($"process {received.Type}", ActivityKind.Consumer, parent);
    }
}
