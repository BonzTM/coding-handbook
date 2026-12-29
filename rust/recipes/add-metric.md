# Recipe: Add Metric

Use this when an operator needs a number that no existing metric gives. The [platform](../../platform/operations.md#metrics) owns the naming rules.

## Files To Touch

- `crates/service/src/metrics.rs`
- the code where the event happens
- a test that reads the exported values
- the dashboard or alert that uses it

## Steps

1. Write the question it answers. If no dashboard or alert needs the answer, stop.
2. Look for a name in the [semantic conventions](https://opentelemetry.io/docs/specs/semconv/). Otherwise use `<domain>.<noun>.<measure>` with a UCUM unit.
3. Choose the instrument: a counter for events, a histogram for durations and sizes, an observable instrument for a level that you can read at any time.
4. Create it in `Metrics::new`, and add a method that records it. Take `&'static str` or an enum for each attribute, so an unbounded value does not fit.
5. For a histogram, set the boundaries in seconds and add the threshold of the objective.
6. Record the failure path too. If the code can be cancelled, record in `Drop`.

## Invariants

- Attribute values come from a fixed, small set.
- Nothing uses the global meter.
- A published name and its attributes do not change without notice. Dashboards depend on them.

## Proof

- A test triggers the event and compares the exact series. See `metrics_name_routes_and_never_paths_or_probes` in [`widgets.rs`](../reference/exampleservice/crates/service/tests/it/widgets.rs).
- Multiply the number of values of each attribute. The product stays small.
- `make verify`
