# Observability

Logs, metrics, traces and probes in a Python service.

## Default Approach

[Platform operations](../../platform/operations.md) owns field names, metric names, export and probe behavior. `src/<app>/telemetry/` implements them.

### Logs

[Errors and logging](../foundations/errors-and-logging.md) has the rules. The formatter takes `trace_id` and `span_id` from the active span, so a log line links to its trace.

### Correlation

- `EnvelopeMiddleware` checks the request ID, stores it in the `request_id` context variable and resets it at the end. A `ContextVar` belongs to one task and its children, so [two requests at once](../../platform/operations.md#logs) keep their own ID. A plain module variable does not do that.
- The `source` context variable holds the client address, or the service that sent an event. The audit sink reads it.
- These variables serve the log sinks only. Do not carry a principal, a session or a dependency in them, except where a framework gives no other way, as in a gRPC interceptor.
- A worker starts its own span. It takes the trace of an event from the message.
- Send the request ID to another service of the suite in `X-Request-Id`. `traceparent` goes out through the client instrumentation.

### Providers

`telemetry/otel.py` creates one `TracerProvider` and one `MeterProvider` and passes them explicitly. It sets no global provider, so tests stay isolated.

- The SDK reads the `OTEL_*` variables. Set `OTEL_TRACES_SAMPLER` and its argument in the manifest.
- Create the OTLP exporters only when `OTEL_EXPORTER_OTLP_ENDPOINT` is set.
- Use the HTTP exporter. The gRPC exporter adds a large compiled package.
- Create the providers with `shutdown_on_exit=False`. Their exit hooks flush without a limit.

### Instrumentation

| Boundary | Source |
|---|---|
| HTTP server | FastAPI itself, through `FastAPI(telemetry=...)`. Do not add `opentelemetry-instrumentation-fastapi`. |
| HTTP client | `HTTPX2ClientInstrumentor` |
| SQL | `SQLAlchemyInstrumentor` on `engine.sync_engine` |
| worker | the counter in `workers/polling.py` |

WARNING: The contributed instrumentations still emit old metric names by default. `Telemetry` sets `OTEL_SEMCONV_STABILITY_OPT_IN` to the stable names. Assert the name in a test, because a missing setting is silent.

Add a manual span only for a use case or a phase that no library span explains. Do not wrap a helper or repeat a client span.

FastAPI records the query string in `url.query`, and the client instrumentation in `url.full`. The instrumentations also record exception text. `Telemetry` [removes both](../../platform/operations.md#traces) before export, and sets `error.type` to the SQLSTATE on a failed SQL span. `SQLAlchemyInstrumentor` accepts one engine for each process and ignores a second call. SQL spans contain the statement text without values. Do not record headers or bodies.

### Sampling

- The default sampler follows the decision of the caller. At a public edge, let the gateway or collector decide, so that a client cannot force full sampling. Write the sampling rate in the runbook.
- Sampling drops failed requests too. Metrics and logs must show every error.
- Never let behavior depend on a sampled span. Tail sampling needs a collector pipeline and an ADR.

### Metrics

FastAPI measures every request, including 401, 404 and 500. A request that middleware rejects has no `http.route`. [Add metric](../recipes/add-metric.md) covers custom instruments.

`Telemetry` sets one list of [histogram boundaries](../../platform/operations.md#metrics) for every instrument with the unit `s`, also for those of libraries. Add the threshold of each latency objective to `DURATION_BOUNDARIES_SECONDS`.

`DependencyMetrics` measures a logical outbound call: duration with the wait and all retries, outcome, and the number of retries. `http.client.request.duration` measures each attempt.

SQLAlchemy reports the pool as `db.client.connection.count`. The worker counts passes as `success`, `failure` or `outage`. For a service under load, also watch event-loop lag, the number of tasks, memory and restarts. Constant lag means a blocking call or saturation. A growing number of tasks means lost ownership or missing backpressure. Watch memory in a soak test, and do not hide growth with restarts. Add data about garbage collection only when latency or CPU points to it. [Operability](../../platform/process/operability.md) turns the signals into objectives and alerts.

### Probes

- `/livez` fails only when an owned task died. It calls no dependency.
- `/readyz` combines the lifecycle with checks of the database and the signing keys. `Readiness` bounds and caches them. The database check [has its own connection](../../platform/operations.md#probes), `probe_engine`. A full pool stays ready, and a dead database does not.
- The body says nothing about the cause. The log record does.
- A dependency that only one route needs, such as the catalog, does not change readiness.

### Shutdown

`Telemetry.shutdown()` flushes in a daemon thread with a limit. An executor thread would hold the interpreter until a dead collector times out.

## Common Mistakes And Forbidden Patterns

- A `/metrics` endpoint or `prometheus-client`.
- An identifier, tenant, raw path or error text as an attribute.
- A second logging setup in a library or in uvicorn.
- `ALWAYS_OFF` or a sampler that is fixed in code.
- Readiness that stays green during a drain or an outage.

## Verification And Proof

```bash
uv run pytest tests/unit/telemetry
```

The tests compare an access record with the platform fixture, keep the IDs of concurrent requests apart, search a failed statement for its values, assert the metric names and attributes, join an incoming trace, check the histogram boundaries, and stop with a collector that never answers.

Related: [operability](../../platform/process/operability.md), [platform operations](../../platform/operations.md).
