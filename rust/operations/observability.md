# Observability

How a Rust service produces logs, metrics, traces, and probes. The [operations contract](../../platform/operations.md) owns the field names, metric names, and probe rules.

## Default Approach

| Signal | Tool | Output |
|---|---|---|
| logs and audit | `tracing` with [`telemetry/json.rs`](../reference/exampleservice/crates/service/src/telemetry/json.rs) | flat JSON lines on standard output |
| metrics | the OpenTelemetry API | OTLP over HTTP, when an endpoint is set |
| traces | `tracing-opentelemetry` | the same |
| probes | `axum` routes | `/livez`, `/readyz` |

### Logs

- The formatter of `tracing-subscriber` nests the fields of a span and writes the level in upper case. The layer in `json.rs` writes the shape of the platform.
- A field with a dot, such as `http.route`, belongs to the trace. The layer leaves it out of the log. The log has its own names, such as `http_route`.
- Log the lifecycle too: listening, stop requested, draining.
- Set the level with `LOG_LEVEL`. It also accepts directives for one module: `info,exampleservice::db=debug`.
- Spans and audit records pass the level filter. Otherwise `LOG_LEVEL=error` would drop evidence, and the request id with it.
- Rules for fields and errors are in [errors-and-logging.md](../foundations/errors-and-logging.md#structured-logging).

### Metrics

Create the instruments once in `Metrics::new(&meter)` and pass the value to the code that records. Do not use the global meter.

- Every attribute value comes from a fixed set. Route templates are safe. Paths, ids, tenants, and error text are not.
- Clients can send any HTTP method and call any gRPC path. Map unknown values to one: `_OTHER` for a method, `unknown` for a call.
- Set the boundaries of each histogram in seconds. The SDK defaults suit milliseconds.
- Read a level when it is exported, with an observable instrument. A gauge that code increments and decrements drifts after an early return.
- Use a no-op meter without a collector. The SDK logs an error for each observable instrument that no reader collects.
- Report the time of the last success of a background job, its duration, and its failures. An alert on failures does not see a job that never runs, and only the duration shows that it becomes slower.

### Requests That Never Finish

A client that disconnects drops the request future. Code after `.await` does not run, so the request disappears from logs and metrics. Write the record in `Drop`, as [`observe.rs`](../reference/exampleservice/crates/service/src/http/observe.rs) does. Such a request appears with status 499.

### Traces

- `OTEL_EXPORTER_OTLP_ENDPOINT` is a [base URL](https://opentelemetry.io/docs/specs/otel/protocol/exporter/). Append `v1/traces` or `v1/metrics` to its path. `with_endpoint` does not do it, and `Url::join` drops the last path segment.
- Enable two features of `opentelemetry-otlp`: `reqwest-rustls` for `https` collectors, and `internal-logs`, which reports failed exports in the log.
- Continue the trace of the caller from `traceparent`. Send one with every outbound call and message.
- Create a span for each request, message, and outside call, not for each function. Name it with a template: `GET /widgets/{id}`.
- Export spans only. An event in a trace can hold more than the trace store may see.
- Do not use `#[instrument(err)]`. It writes the text of the error. Record `error.type`.
- Flush at the end, on a plain thread with a time limit. The runtime waits for `spawn_blocking` when it stops, so a silent collector would delay every exit.
- Keep the `opentelemetry` crates on one version and `tracing-opentelemetry` on the release that matches. A mismatch compiles two copies and exports nothing.

### Probes

`/livez` checks nothing, or a database outage would restart every replica. `/readyz` returns 503 while the process drains, while no signing key is loaded, and while storage does not answer.

- The check of storage has a limit of one second, and its answer is used for one second.
- The check has a connection of its own ([`PgStore`](../reference/exampleservice/crates/service/src/db/widgets.rs)). A full pool then does not make a busy replica fail, and does not hide a database that is down. Failed attempts to connect also fill the pool.
- The check asks the dependency itself. A worker without traffic would otherwise stay ready during an outage.
- A worker and a gRPC server serve the probes from a separate task until the last work is finished.
- A background task has no endpoint. If it ends, the process must exit. See [supervision](../foundations/async-and-cancellation.md#supervision).

### Debugging A Live Process

- Look at the pool wait, the open connections, and the blocked runtime workers first.
- Raise the log level for one module and restart.
- `tokio-console` shows stuck tasks in a development build. It needs `--cfg tokio_unstable`.
- Take a CPU profile with `perf` or `samply`. See [performance.md](../quality/performance.md).

## Common Mistakes And Forbidden Patterns

- An average instead of a histogram.
- `#[instrument]` without `skip_all`.
- A new error log for a condition nobody will act on.
- A readiness check that calls a third party.
- A metric that no dashboard or alert uses.

## Verification And Proof

- [`process.rs`](../reference/exampleservice/crates/service/tests/it/process.rs) compares a real access record with the platform fixture, finds the trace id of the caller in it, and stops the process while the collector is silent.
- Metric tests read an in-memory exporter. See [`meters.rs`](../reference/exampleservice/crates/service/tests/it/meters.rs).
- `a_full_pool_does_not_hide_an_outage` and `a_full_pool_is_still_ready` prove both sides of the readiness check. The worker has `an_idle_worker_is_not_ready_without_its_dependencies`.

Add a metric with [add-metric.md](../recipes/add-metric.md).
