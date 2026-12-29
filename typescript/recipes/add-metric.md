# Recipe: Add Metric

Use this when an operator or a product question needs a number. Rules: [observability](../operations/observability.md#spans-and-metrics) and the [operations contract](../../platform/operations.md#metrics).

## Files To Touch

- `src/telemetry/instruments.ts` and its test
- the boundary that knows the result
- the dashboard, alert, objective and runbook that use it

## Steps

1. Check that an automatic HTTP or `pg` metric does not already answer the question.
2. Write down the question, the owner, the unit and the action that a value causes. Without an action, add no metric.
3. Choose a counter for events, a histogram for a distribution, or an observable gauge for a current value.
4. Look for a name in the OpenTelemetry semantic conventions first. Otherwise follow the [operations contract](../../platform/operations.md#metrics).
5. List every value of every attribute. An operation, a route template, a result or a status class is safe.
6. Set the boundaries of a histogram.
7. Record once, where the result is final: success, failure, cancellation or timeout. A retry is not a second operation.

```bash
npm test -- src/telemetry
npm run verify
```

## Invariants To Preserve

- The number of attribute combinations is finite.
- No attribute contains a path, an ID, a URL, SQL, a cache key, a tenant, a message, personal data or a secret.
- A telemetry failure never blocks the service.

## Proof

- A test with `InMemoryMetricExporter` asserts name, unit and attributes. See [consumer.test.ts](../reference/exampleworker/src/messaging/consumer.test.ts).
- A failure test counts one final result.
- The metric reaches a local OTLP receiver, and the shutdown flushes it in time.
- `npm run verify` is green.
