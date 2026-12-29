# Recipe: Add Metric

Use this for a business event or a level that no existing metric shows. The request, database and runtime metrics exist already ([observability.md](../operations/observability.md#metrics)).

## Files To Touch

- `src/Orders.Api/Telemetry/OrdersMetrics.cs`
- the class where the event happens
- `AddServiceTelemetry()`, for a new meter name only
- a test, and the dashboard or alert that uses the metric

## Steps

1. Choose the instrument:

   | Question | Instrument |
   |---|---|
   | How many happened? | `Counter<long>` |
   | How long or how large? | `Histogram<double>` |
   | How many exist now? | an observable gauge |

2. Name it `<domain>.<noun>.<measure>` with a separate unit, for example `orders.order.created` with `{order}` ([rules](../../platform/operations.md#metrics)).
3. Choose attributes whose values you can list now: an outcome, a class, a route. Everything else is a log field.
4. Create it in `OrdersMetrics` from the injected `IMeterFactory`, with one method for each event:

   ```csharp
   _ordersCreated = meter.CreateCounter<long>(
       "orders.order.created", unit: "{order}", description: "Orders successfully created.");
   ```

5. For a duration, pass `InstrumentAdvice<double>` with the [platform boundaries](../../platform/operations.md#metrics). The defaults of the SDK suit milliseconds, and almost every value in seconds would fall into the first bucket.
6. Call the method after the commit, outside a transaction that can run again.
7. Measure for a gauge in a background service. Its callback returns the last value and does not wait.

## Invariants To Preserve

- The name, the unit and the attributes are a contract. A rename breaks dashboards and alerts.
- No request ID, user, tenant, raw path or timestamp as an attribute.
- Success and failure are distinct.
- No static meter. Parallel tests would share it.

## Proof

```csharp
using var collector = new MetricCollector<long>(meters, OrdersMetrics.MeterName, "orders.order.created");
metrics.OrderCreated();
Assert.Equal(1, collector.LastMeasurement?.Value);
```

- A failure and a replay do not count as a success.
- With a local collector, the metric appears with its unit and its attributes.
- `pwsh ./verify.ps1`
