# Observability

Logs, metrics, traces and health of a C# service. The field names, metric names and probe rules belong to the [operations contract](../../platform/operations.md). The `Telemetry/` folder of each [reference](../reference/exampleservice/README.md) is the compiled version of this page.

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
- Register each `ActivitySource` and `Meter` by name. An unregistered one exports nothing, without a warning. Keep the names in one constant.

### Logging

```csharp
[LoggerMessage(Level = LogLevel.Information, Message = "event handled")]
private partial void LogHandled(string eventId, string eventType, int attempt);
```

- Write a fixed message, and pass each value as a parameter. The formatter writes it as a snake_case field.
- `PlatformLogFormatter` writes the platform format for the framework too. Remove the other providers with `ClearProviders()`.
- The middleware puts `request_id` into a logging scope. The formatter reads only that scope value, because other framework scopes hold the raw path. It takes the trace from `Activity.Current`.
- An exception of a driver, a parser or a converter can quote data, for example the value that PostgreSQL refused. `ErrorText` writes the message only for the exceptions of the service and for a few types that name no value. For all others it writes the type, the SQLSTATE with the constraint, or the position in the JSON. The formatter, `LogSanitizer` for exported logs and `SpanSanitizer` for spans use it. Add a type to its list only when its text never contains data.
- Keep `EnableSensitiveDataLogging` and `Include Error Detail` off. The start fails with the second one outside Development and Test.
- EF Core logs each failed command as an error, also a duplicate that becomes a 409. `UseOrdersDatabase` lowers these events to `Debug`, because the boundary logs the failure.
- Turn off the info logs of ASP.NET Core and EF Core. `AccessLogMiddleware` writes the access record. A second access log is a duplicate.
- A worker logs each retry, failure and outage. Control the volume with the level of a category, never with sampling.
- [errors-and-logging.md](../foundations/errors-and-logging.md) has the "log once" rule.

### Metrics

- ASP.NET Core emits `http.server.request.duration` with the route and the status. It covers rate, errors and duration, so do not count requests again. A gRPC service needs [its own metric](../services/grpc-services.md#pipeline), because its errors have HTTP status 200.
- Add an instrument for a business event only. Follow [add-metric.md](../recipes/add-metric.md).
- Create instruments through `IMeterFactory`. A static meter mixes the values of parallel tests.
- Give a duration its boundaries with `InstrumentAdvice<double>` ([boundaries](../../platform/operations.md#metrics)). The instruments of ASP.NET Core have them already. Add the threshold of a latency objective with `AddView`.
- A gauge callback must not wait. Measure in a background service, and let the callback return the last value.
- For outbound calls, add the HttpClient instrumentation and the meter `Polly`, which counts attempts and circuit changes for each dependency. For the database, add the meter and the source `Npgsql`.

The Prometheus exporter for ASP.NET Core has only prerelease versions ([NuGet](https://www.nuget.org/packages/OpenTelemetry.Exporter.Prometheus.AspNetCore)). Let the collector feed Prometheus.

### Tracing

- The ASP.NET Core and HttpClient instrumentations cover the edges, also gRPC. Add a span only for work that explains a delay or a failure.
- `SpanSanitizer` deletes the query string from server and client spans. The instrumentations hide only the values, and a name can be data too. It also replaces the text that Npgsql adds to a failed span. Register it before the exporter.
- Continue the trace of an event from its `traceparent` ([eventing-and-messaging.md](../services/eventing-and-messaging.md#observability)).
- The standard `OTEL_TRACES_SAMPLER` variables set the ratio. Keep it parent-based, so that a trace is complete or absent. Development samples everything.

### Runtime Diagnosis

Use these tools after an alert. Do not build an alert on them.

| Tool | Shows |
|---|---|
| `dotnet-counters`, first | heap size, GC pause, thread-pool queue, exceptions and requests of the running process. A slow service with a growing thread-pool queue has blocked threads. |
| `dotnet-trace` | CPU and allocation samples without a restart. Read the file later. |
| `dotnet-dump`, or `dotnet-gcdump` for the heap only | leaks, deadlocks and stuck tasks |

The image has no shell. Attach a debug container that shares the process namespace and runs as the same user. The tools search for the socket in their own temporary folder, so point `TMPDIR` to the one of the service. The [runbook](../templates/runbook.md#runtime-deep-dive-tools) has the commands. Try them once before you need them.

### Health Endpoints

Follow [http-services.md](../services/http-services.md#health-endpoints). A worker has the same two endpoints.

## Common Mistakes And Forbidden Patterns

- A value in the message text, string interpolation in a log call, or `Console.WriteLine`.
- An identifier, an email address, a timestamp or a raw path as a metric attribute.
- The same failure logged in two layers.
- An exception that is mapped to a 5xx without a log record.
- A wrapper around OpenTelemetry that hides the standard API.
- `/livez` with a dependency, or `/readyz` that stays green without the database.

## Verification And Proof

- Compare a line of the formatter with the [log fixture](../../platform/fixtures/README.md).
- Assert on the fields of captured records, not on their text.
- Assert on metrics with `MetricCollector<T>` and the `IMeterFactory` of the test.
- Send a request with a query string. No attribute of its span contains it.
- Cause a database error with a marked value, and read what a collector receives. The value is in no log and no span. Copy [ExportedTelemetryTests](../reference/exampleservice/tests/Orders.IntegrationTests/ExportedTelemetryTests.cs).
- Start the container without a collector. It starts and stops without a delay. Every line of `docker logs` is a JSON object without a secret.
- With a local collector: the request metric has the route, and one trace covers the endpoint, the database and an outbound call.
- Stop the database. `/readyz` fails and `/livez` does not.
- Run `pwsh ./verify.ps1`.
