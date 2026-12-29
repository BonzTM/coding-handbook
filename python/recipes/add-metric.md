# Recipe: Add Metric

Use this for a signal that a dashboard, an alert or an SLO needs. HTTP server and client durations exist already.

## Files To Touch

- the adapter or worker that sees the outcome
- a unit test, and the dashboard or alert that reads the metric

## Steps

1. Name it `<domain>.<noun>.<measure>` and give it a UCUM unit. See [platform metrics](../../platform/operations.md#metrics).
2. Choose a counter for events, a histogram for durations and sizes, and an observable gauge for a current value.
3. Pass the `MeterProvider` to the constructor and create the instrument there.
4. Use attributes with a small fixed set of values. Multiply them by each other and by the replicas, and review the total.
5. A duration in seconds gets its boundaries from `DURATION_BOUNDARIES_SECONDS`. Add the threshold of the objective there. Give another histogram its own boundaries.
6. Count success and failure in one instrument, with an `outcome` attribute.
7. If an alert needs a zero, add 0 for each attribute set at start. Otherwise the series does not exist before the first event.

## Invariants To Preserve

- No identifier, tenant, raw path or error text is an attribute.
- A metric name and its attributes are a contract. To rename one, publish both for one release.
- `core` does not import OpenTelemetry.

## Proof

```bash
uv run pytest tests/unit/telemetry tests/unit/workers
```

Assert the name, the value and the attributes with `InMemoryMetricReader`.
