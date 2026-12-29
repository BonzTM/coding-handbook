# Recipe: Add Metric

Use this when the standard request, pool and runtime metrics do not answer a question. Rules: [observability.md](../operations/observability.md). Example: `widgets.widget.created` in [server.go](../reference/exampleservice/internal/api/http/server.go).

## Files To Touch

- the package that knows the event
- its constructor, which takes a `metric.MeterProvider`
- the dashboard or the alert that uses it

## Steps

1. Write down the question and who asks it. If nobody acts on the answer, stop.
2. Choose the instrument:

   | Question | Instrument |
   |---|---|
   | how many | `Int64Counter` |
   | how long, how large | `Float64Histogram` |
   | how much now | `Int64ObservableGauge` with a callback |

3. Name it `<domain>.<noun>.<measure>`, and set a UCUM unit: `s`, `By`, `{order}`.
4. Create it once in the constructor, and return its error.
5. Record it with the context of the request, so it can link to the trace.
6. Add an attribute only when it has a small and known set of values.

## Invariants

- No identifier, address, path or error text in an attribute.
- A callback reads something cheap. The collector calls it at each export.
- The counter counts after the event is durable, not before.

## Proof

- A test with `sdkmetric.NewManualReader` runs the behavior and finds the value.
- With a collector, the metric arrives with the expected name and unit.
