# Observability

Logs, metrics, traces, and probes that let an operator answer "is it working?" and "why not?".

## Default Approach

| Signal | Tool | Output |
|---|---|---|
| logs | `tracing` with `tracing-subscriber` | JSON lines on standard output |
| audit | the same, with target `audit` | JSON lines on standard error |
| metrics | `prometheus-client` | `/metrics` |
| traces | `tracing-opentelemetry` with `opentelemetry-otlp` | OTLP over HTTP, when an endpoint is set |
| probes | `axum` routes | `/livez`, `/readyz` |

[`telemetry.rs`](../reference/exampleservice/crates/service/src/telemetry.rs) sets up the first two and the fourth in about 100 lines.

### Logs

- Write one line for each request, with route, status, duration, request id, and trace id.
- Write lifecycle events: listening, stop requested, draining.
- Set verbosity with `RUST_LOG`. The filter can target one module: `info,exampleservice::db=debug`.
- Levels and field rules are in [../foundations/errors-and-logging.md](../foundations/errors-and-logging.md#structured-logging).

### Metrics

Own the registry. Pass a `Metrics` value to the code that records. Do not use a global recorder.

| Shape | Metric |
|---|---|
| request | latency histogram by method, route, and status. Its count gives the request rate and errors. |
| consumer | duration by topic and outcome, failed acknowledgements, age of the oldest waiting message, dead letters, pause. See [../services/eventing-and-messaging.md](../services/eventing-and-messaging.md#metrics). |
| pool | open, idle, and maximum connections, read at scrape time |
| background job | last success time, duration, failures |

- Every label value comes from a fixed set. Route templates are safe. Paths, ids, tenants, and error text are not.
- Clients can send any HTTP method and call any gRPC path. Map unknown values to one label.
- Put the unit in the name and use base units: `_seconds`, `_bytes`. `prometheus-client` adds the unit and the `_total` suffix. Do not write `_total` yourself. A debug build panics if you do.
- Choose histogram buckets around your latency objective.
- Collect gauges when they are read, with a `Collector`. A gauge that you increment and decrement drifts after an early return.

### Requests That Never Finish

A client that disconnects drops the request future. Code after `.await` does not run, so the request disappears from logs and metrics. The references write the record in `Drop`. An abandoned HTTP request appears with status 499.

### Traces

- Export only when `OTEL_EXPORTER_OTLP_ENDPOINT` is set. The service runs without a collector.
- That variable is a [base URL](https://opentelemetry.io/docs/specs/otel/protocol/exporter/). Append `v1/traces` to its path. `with_endpoint` in code does not do it for you, and `Url::join` drops the last path segment.
- Enable two features of `opentelemetry-otlp`: `reqwest-rustls` for `https` collectors, and `internal-logs`, which reports failed exports in the log.
- Read the caller's `traceparent` header and continue its trace. Send one with every outbound call and message.
- Create spans for requests, messages, and outside calls. Do not create one for each function.
- Name spans with a template: `GET /widgets/{id}`.
- Sample at the start of a trace with a ratio, and follow the caller's decision.
- Flush at the end of shutdown. The exporter blocks its thread, so call it through `spawn_blocking`.
- Keep the `opentelemetry` crates on one version and `tracing-opentelemetry` on the release that matches. A mismatch compiles two copies and exports nothing.

### Probes

| Endpoint | Checks | Failure means |
|---|---|---|
| `/livez` | the process answers | restart it |
| `/readyz` | not draining, and storage answers | stop sending traffic |

- Never check a dependency in `/livez`. A database outage would restart every replica.
- Check in `/readyz` only what every request needs.
- Probe requests are not logged or measured.
- A background task has no endpoint. If it dies, the process must exit. See [../foundations/async-and-cancellation.md](../foundations/async-and-cancellation.md#supervision).

### Debugging A Live Process

- Raise the log level for one module and restart.
- Run `tokio-console` in a development build to see stuck tasks. It needs `--cfg tokio_unstable`.
- Take a CPU profile with `perf` or `samply`. See [../quality/performance.md](../quality/performance.md).

## Common Mistakes And Forbidden Patterns

- A metric label with a user id, a path, or an error message.
- An average instead of a histogram.
- `#[instrument]` without `skip_all`.
- A new error log for a condition nobody will act on.
- A readiness check that calls a third party.
- A metric that no dashboard or alert uses.

## Verification And Proof

- `curl localhost:8080/metrics` shows the new series with the expected labels.
- One request with a `traceparent` header shows the same trace id in the log.
- The process test checks log fields and the audit stream.
- Stopping the database turns `/readyz` to 503 and leaves `/livez` at 200.

## Where To Go Next

- Objectives and alerts: [operability.md](operability.md)
- Adding a metric: [../recipes/add-metric.md](../recipes/add-metric.md)
