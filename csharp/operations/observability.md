# Observability

Logs, metrics, traces and health for C# services. The field names, metric names and probe rules belong to the [operations contract](../../platform/operations.md). The `Telemetry/` folder of each [reference](../reference/exampleservice/README.md) is the compiled version of every rule here.

## Default Approach

| Signal | Written with | Goes to |
|---|---|---|
| logs | `ILogger<T>` with `[LoggerMessage]` | JSON on standard output, and OTLP |
| metrics | `Meter` from `IMeterFactory` | OTLP |
| traces | `ActivitySource` | OTLP |
| health | `HealthChecks` | `/livez`, `/readyz` |

### Wiring

`AddServiceTelemetry()` holds all of it. `Program.cs` calls it once. No other class configures an exporter.

- Export only when `OTEL_EXPORTER_OTLP_ENDPOINT` is set. The SDK would otherwise send to localhost, and every shutdown would wait for it.
- Set the exporter timeout, so that three signals flush inside the [shutdown budget](../../platform/operations.md#deadlines).
- Register each `ActivitySource` and `Meter` by name. An unregistered one exports nothing, without a warning.

### Logging

```csharp
[LoggerMessage(Level = LogLevel.Information, Message = "event handled")]
private partial void LogHandled(string eventId, string eventType, int attempt);
```

- Write a fixed message, and pass each value as a parameter. The formatter writes it as a snake_case field.
- `PlatformLogFormatter` writes the platform format for the framework too. Remove the other providers with `ClearProviders()`.
- The middleware puts `request_id` into a logging scope. The formatter reads only that scope value. Other framework scopes hold the raw path.
- Turn off the info logs of ASP.NET Core and EF Core. `AccessLogMiddleware` writes the access record.
- Read [errors-and-logging.md](../foundations/errors-and-logging.md) for the "log once" rule.

### Metrics

- ASP.NET Core emits `http.server.request.duration` with the route and the status. Do not count requests again.
- Add a counter or a histogram for a business event. Follow [add-metric.md](../recipes/add-metric.md).
- Create instruments through `IMeterFactory`. A static meter mixes the values of parallel tests.
- A gauge callback must not wait. Measure in a background service, and let the callback return the last value.
- Add the meter `Npgsql`, which shows the state of the connection pool.

The Prometheus exporter for ASP.NET Core has only prerelease versions ([NuGet](https://www.nuget.org/packages/OpenTelemetry.Exporter.Prometheus.AspNetCore)). Use the collector to feed Prometheus.

### Tracing

- The ASP.NET Core and HttpClient instrumentations cover the edges. Add a span only for work that explains a delay or a failure.
- Continue the trace of an event from its `traceparent`.
- The standard `OTEL_TRACES_SAMPLER` variables set the ratio.

### Health Endpoints

Follow [http-services.md](../services/http-services.md#health-endpoints). A worker has the same two endpoints.

## Common Mistakes And Forbidden Patterns

- A value in the message text, or string interpolation in a log call.
- An identifier, an email address or a raw path as a metric attribute.
- A second access log.
- The same failure logged in two layers.
- An exception that is mapped to a 5xx without a log record.

## Verification And Proof

- Compare a line of the formatter with the [log fixture](../../platform/fixtures/README.md).
- Assert on the fields of captured records, not on their text.
- Assert on metrics with `MetricCollector<T>` and the `IMeterFactory` of the test.
- Start the container without a collector. It starts and stops without a delay.
- Every line of `docker logs` is a JSON object.
- Run `pwsh ./verify.ps1`.
