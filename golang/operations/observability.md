# Observability

How a Go process emits logs, metrics, traces and readiness. The field names, metric names and probe rules are in the [operations contract](../../platform/operations.md).

## Default Approach

| Signal | Library | Destination |
|---|---|---|
| logs | `log/slog` with a JSON handler | standard output |
| metrics | OpenTelemetry API and SDK | OTLP to a collector |
| traces | OpenTelemetry API and SDK | OTLP to a collector |
| readiness | `internal/telemetry` | `/readyz` |

[internal/telemetry](../reference/exampleservice/internal/telemetry/) is complete. Copy it.

### Logs

- Create one logger in `main` and pass it to constructors. Do not use the default logger in a package.
- Use `LogAttrs` with a constant message. Put values in attributes.
- The handler adds `request_id`, `trace_id`, `span_id` and the fields of `telemetry.WithFields` from the context, so every call must pass the context.
- Log an error once, where it is handled. Return it everywhere else.
- A second logger writes audit records. The log level does not affect it.

### Metrics And Traces

- `otelhttp` and `otelgrpc` create the server metrics and spans. Do not write your own request counter.
- Instrument outside authentication and recovery. A 401 and a panic must count.
- The route label is the pattern, not the path. `otelhttp.WithRouteTracking` and `otelhttp.RouteMiddleware` set it.
- Give each histogram in seconds explicit boundaries. See [add-metric.md](../recipes/add-metric.md). `otelhttp` and `otelgrpc` do it for the server metrics.
- A consumer has more metrics than a server. See the [table](../services/eventing-and-messaging.md#metrics).
- `telemetry.WithoutData` wraps the exporter. It removes the query string, the SQL text, the text of each recorded error and the status description from every span, because instrumentation libraries such as `otelhttp` and `otelpgx` write them by themselves. Set `error.type` on your own spans. The log record with the same trace ID has the [safe text](../foundations/errors-and-logging.md#keep-the-text-of-libraries-out).
- Record pool statistics. See [db/metrics.go](../reference/exampleservice/internal/db/metrics.go).
- Create a span for a unit of work that can be slow: a call to another system or the processing of a message. Do not create one for a helper.
- Without `OTEL_EXPORTER_OTLP_ENDPOINT`, the SDK exports nothing. Tests use a manual reader.
- Build the resource without a schema URL. A conflict between the schema of the SDK and yours stops the start.

### Readiness

- `/readyz` checks only what every request needs: usually the database and the signing keys. An optional dependency must degrade, not remove the instance.
- `db.OpenCheck` gives the check one connection of its own. With the pool of the requests, a busy instance is not ready, and under load all instances leave the load balancer together. A check that skips a full pool hides a database that is down.
- A worker is ready only while it can receive: the database answers, the broker has the consumer, and consumption does not pause. The state of the connection is not sufficient, because the NATS client notices a silent broker only after minutes.
- Bound the check to one second and cache it, so probes cannot load the database.

## Common Mistakes And Forbidden Patterns

- An attribute with an unbounded set of values, such as a user, a request ID or a raw path.
- The same error in the log of each layer.
- `span.RecordError`. It writes the text of the error into the span.
- A `/metrics` endpoint in the application.
- A telemetry flush without a time limit. The exporter retries against an unreachable collector.

## Verification And Proof

- A test compares a real access record with the [log fixture](../../platform/fixtures/README.md).
- A test sends a 401, a 404 and a panic, and finds each one in the access log and in the request metric.
- Stop the database. `/readyz` must return 503.
- Start with an unreachable collector and stop the process. It must end within its budget.
