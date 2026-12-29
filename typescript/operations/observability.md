# Observability

How to emit logs, traces and metrics that meet the [operations contract](../../platform/operations.md).

## Default Approach

The platform contract owns field names, metric names, the sampler, probes and export rules. This page owns the Node.js wiring.

### Start Telemetry First

OpenTelemetry patches a module when Node loads it. Start the SDK before the first import of Fastify or `pg`:

```ts
const telemetry = startTelemetry(identity, process.env);
const { buildApplication } = await import("./index.js");
```

The dynamic import guarantees the order. A static import would run first. This needs no loader flag, because Fastify and `pg` load their modules with `require`. A dependency that is ESM-only needs the [OpenTelemetry loader hook](https://github.com/open-telemetry/opentelemetry-js/blob/main/doc/esm-support.md).

- Use `NodeSDK`. It reads the standard `OTEL_*` variables. Do not copy them into the application configuration.
- Start nothing when `OTEL_EXPORTER_OTLP_ENDPOINT` is absent.
- Use the HTTP and `pg` instrumentations, and `@fastify/otel` for the route template. Exclude the probes.
- Create your own instruments through `@opentelemetry/api` after the SDK starts.
- Set `advice.explicitBucketBoundaries` on each histogram in seconds. The HTTP and `pg` instrumentations already do. To add the threshold of an objective to them, pass a view to `NodeSDK`.

### Logs

Use Pino and copy [logger.ts](../reference/exampleservice/src/telemetry/logger.ts). It renames Pino's fields to the shared names, adds the active trace, and maps `fatal` to `error`.

OpenTelemetry marks its JavaScript logs signal as [in development](https://opentelemetry.io/docs/languages/js/). Keep Pino on standard output.

- `request.log` carries `request_id`. Pass it down, or keep it in `AsyncLocalStorage`. The [operations contract](../../platform/operations.md#logs) says why a module variable is wrong.
- Turn off Fastify's request logging. Write one access record when the response closes.
- Log the fields from `errorFields(error)`. See [errors and logging](../foundations/errors-and-logging.md#logs).
- Give audit records their own logger with a fixed level. See [audit](security.md#audit).

### Spans And Metrics

- Make a span for each inbound request, message, scheduled job and outbound call. Set its status from the result, and end it on every path.
- Use a counter for events, a histogram for time or size, and an observable gauge for a backlog. Declare the unit.
- A metric attribute has a small, fixed set of values. Never use a path, SQL, a cache key, a principal, a tenant or an error text.
- A metric needs an owner and a question that it answers.
- A span contains no query string. The HTTP instrumentation records `url.query`, and `@fastify/otel` puts the query into `url.path`. Remove both as [sdk.ts](../reference/exampleservice/src/telemetry/sdk.ts) does. An instrumentation of outbound calls records `url.full`.
- A failed span has `error.type` and no error text. The HTTP, `pg` and Fastify instrumentations write the text into the span status or an exception event. Give each one the `dropErrorText` hook of [sdk.ts](../reference/exampleservice/src/telemetry/sdk.ts). The connect spans of `pg` have no hook, so turn them off.
- Core code gets a narrow telemetry interface only when the domain needs one.
- Decide how to keep the traces of errors when you sample. Telemetry has a classification and a retention like other data.

### Runtime Signals

Export the event-loop delay and the memory of the process. `RuntimeNodeInstrumentation` in [sdk.ts](../reference/exampleservice/src/telemetry/sdk.ts) does this. Constant delay means that synchronous work blocks every request. Show both on the dashboard. Do not page on them.

The OpenTelemetry name is `nodejs.eventloop.delay.p99`, in seconds. Its [convention](https://github.com/open-telemetry/semantic-conventions/blob/main/docs/runtime/nodejs-metrics.md) has the status Development, so the name can change.

### Shutdown

Flush telemetry last. Give the flush two seconds, then continue. A collector outage must not turn a clean stop into a failure.

### Probes

Use [readiness.ts](../reference/exampleservice/src/lib/lifecycle/readiness.ts) with [database-check.ts](../reference/exampleservice/src/db/database-check.ts). The check has a connection of its own. The [operations contract](../../platform/operations.md#probes) gives the reason. It bounds the check, caches it, and returns false during the start and the drain. An optional dependency does not make a service unready. The answer contains no configuration and no address.

## Common Mistakes And Forbidden Patterns

- A static import of the application above the SDK start.
- A `/metrics` route or hand-written metric text.
- An identifier, raw path or error message as a metric attribute.
- A histogram in seconds with the default boundaries.
- A log line that Fastify or a library writes as plain text.
- A liveness probe that checks a dependency.

## Verification And Proof

- Compare a real access record with [the fixture](../../platform/fixtures/README.md).
- Run the built artifact against a local OTLP receiver. Confirm a trace, the request metric and its route. Send a query string and cause a database error with a marked value. Confirm that no log and no span contains them.
- Test the trace context in and out, and a span for an error, a timeout and a cancellation.
- Test the probes during the start and the drain. Fill the pool, and confirm 200. Then stop the database under the same load, and confirm 503. [database-proxy.ts](../reference/exampleservice/src/testutil/database-proxy.ts) cuts the line in a test.
- Stop the collector. Confirm that requests and shutdown stay inside their budgets.
- Set `LOG_LEVEL=error`. Confirm that audit records still appear.

Related: [errors and logging](../foundations/errors-and-logging.md) and [operability](../../platform/process/operability.md).
