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

- Turn off Fastify's request logging. Write one access record when the response closes.
- Log the fields from `errorFields(error)`. Do not log the error object, because a library can attach a request or a secret to it.
- Give audit records their own logger with a fixed level. See [audit](security.md#audit).

### Shutdown

Flush telemetry last. Give the flush two seconds, then continue. A collector outage must not turn a clean stop into a failure.

### Probes

Use [readiness.ts](../reference/exampleservice/src/lib/lifecycle/readiness.ts). It bounds the check, caches it, and returns false during drain.

## Common Mistakes And Forbidden Patterns

- A static import of the application above the SDK start.
- A `/metrics` route or hand-written metric text.
- An identifier, raw path or error message as a metric attribute.
- A histogram in seconds with the default boundaries.
- A log line that Fastify or a library writes as plain text.
- A liveness probe that checks a dependency.

## Verification And Proof

- Compare a real access record with [the fixture](../../platform/fixtures/README.md).
- Run the built artifact against a local OTLP receiver. Confirm a trace, the request metric and its route.
- Stop the collector. Confirm that requests and shutdown stay inside their budgets.
- Set `LOG_LEVEL=error`. Confirm that audit records still appear.

Related: [errors and logging](../foundations/errors-and-logging.md) and [operability](operability.md).
