# Recipe: Add Metric

Use this when an operator needs a number that no existing metric gives.

## Files To Touch

- `crates/service/src/metrics.rs`
- the code where the event happens
- a test that reads the encoded output
- the dashboard or alert that uses it

## Steps

1. Write the question it answers. If no dashboard or alert needs the answer, stop.
2. Choose the type: `Counter` for events, `Histogram` for durations and sizes, a `Collector` for a current level.
3. Name it `<area>_<what>`. Pass the unit to `register_with_unit`. Leave out `_total`; the encoder adds it.
4. Define the labels as a struct with `EncodeLabelSet`. Use `&'static str` or an enum, so an unbounded value does not fit.
5. Register it in the constructor of `Metrics` and add a method that records it.
6. For a histogram, place bucket limits around the objective.
7. Record the failure path too. If the code can be cancelled, record in `Drop`.

## Invariants

- Label values come from a fixed, small set.
- The registry belongs to `Metrics`. Nothing is global.
- A published name and its labels do not change without notice. Dashboards depend on them.

## Proof

- A test triggers the event and finds the exact series in `/metrics`. See `metrics_label_routes_not_paths` in [`widgets.rs`](../reference/exampleservice/crates/service/tests/it/widgets.rs).
- Multiply the number of values of each label. The product stays small.
- `make verify`
