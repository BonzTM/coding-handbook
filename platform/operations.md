# Operations Contract

Runtime behavior that a platform team sees in the same way for every service.

## Default Approach

### Logs

Write one JSON object per line to standard output.

| Field | Rule |
|---|---|
| `timestamp` | RFC 3339 UTC with `Z` |
| `level` | `debug`, `info`, `warn` or `error` |
| `message` | fixed text. Put values in fields. |
| `service`, `version`, `environment` | on every record |
| `request_id` | on every record for a request |
| `http_method`, `http_route`, `http_status`, `duration_ms` | on the access record |
| `error_type`, `error_message`, `error_stack` | on an error record |
| `event_id`, `event_type`, `event_subject` | on every record about one event, for example a retry or a dead letter. Never use them in a metric |
| `stream` | `audit` on [audit records](security.md#audit). Absent on others. |
| `trace_id`, `span_id` | when a span is active. The [OpenTelemetry specification](https://opentelemetry.io/docs/specs/otel/compatibility/logging_trace_context/) defines these names. |

- Field names use `snake_case`.
- Carry `request_id` and the trace with the request, in a context or a child logger. Never keep them in a global or module variable, because two requests at once exchange them.
- The web server and framework use the same format. Plain-text lines are a defect.
- The access log records method, route template, status, duration and request ID. It never records a query string, body or token.
- Log an error once, at the boundary that handles it.
- The text of a driver, parser or validation error can quote data, for example the value that the database refused. For these errors, `error_message` holds the type and code, such as the SQLSTATE and the constraint name, not the text. Text that the service itself writes is safe when it names no value.

### Metrics

- Use the OpenTelemetry API and [semantic conventions](https://opentelemetry.io/docs/specs/semconv/). HTTP servers emit `http.server.request.duration` in seconds with `http.request.method`, `http.route` and `http.response.status_code`.
- Export with OTLP to a collector. The collector forwards to the metrics store. An application does not expose `/metrics`.
- A gRPC server emits `rpc.server.call.duration` with `rpc.method` and `rpc.status_code`. Before semantic conventions 1.45, the attribute was `rpc.response.status_code`. If a pinned library still emits the old name, keep it and note it next to the dashboard. gRPC answers HTTP 200 for almost every failure, so an HTTP metric does not show its errors.
- Count every request, including 401, 404, 429 and 500. Do not count probes.
- Database pools use `db.client.connection.*` from the same conventions.
- Name a custom metric `<domain>.<noun>.<measure>`, with a UCUM unit.
- Never use an identifier, email address or raw path as an attribute.
- Set histogram boundaries for every duration in seconds. The SDK defaults suit milliseconds and put almost every request into one bucket. Start with the boundaries that the semantic conventions give for HTTP. Add the threshold of each latency objective as a boundary, or the objective cannot be measured.
- A metric name and its attributes are a contract with dashboards and alerts. To rename one, publish both for one release.
- An event consumer emits processed messages by outcome, processing duration, retries, dead letters, duplicates, failed acknowledgements, and the age of the oldest waiting message. A redelivery loop shows only in the last three. An outbound client emits calls, duration and retries for each dependency.

### Traces

- Use OpenTelemetry with W3C propagation over HTTP, gRPC and events.
- A span follows the log rules: no query string, body or token. Several instrumentations record `url.query`, so remove it. Record `error.type` on a failed span, not the exception text. The usual "record exception" call writes the text.
- The default sampler is `parentbased_traceidratio`. Set the ratio for each environment.
- A collector outage must not delay a request or block shutdown past its budget.

### Configuration Names

| Purpose | Name |
|---|---|
| environment | `APP_ENV`: any lowercase name. The default is `production`. Only `development` and `test` relax a security rule. |
| listener | `HTTP_HOST`, `HTTP_PORT`, `GRPC_PORT` |
| database | `DATABASE_URL`: the connection of this process. The migration job uses the same name with the address of the migration user |
| log level | `LOG_LEVEL` |
| authentication | `AUTH_ENABLED`, `AUTH_ISSUER`, `AUTH_AUDIENCE`. `AUTH_JWKS_URL` is optional and replaces discovery from the issuer. |
| telemetry | the [standard `OTEL_*` variables](https://opentelemetry.io/docs/specs/otel/configuration/sdk-environment-variables/), including `OTEL_SERVICE_NAME` and `OTEL_EXPORTER_OTLP_ENDPOINT` |

- C# keeps the names of the .NET configuration system, for example `ASPNETCORE_ENVIRONMENT`, `ConnectionStrings__Default` and `Auth__Authority`. The meaning is the same.
- Node.js also needs `NODE_ENV=production` outside development, because libraries read it.
- If `OTEL_EXPORTER_OTLP_ENDPOINT` is not set, export nothing. Do not use the localhost default of the SDK.
- A duration name or value states its unit.
- An invalid or missing required value stops the start with a clear message.

### Ports

HTTP uses 8080. gRPC uses 9090. A container binds to `0.0.0.0`, and the manifest sets this explicitly.

### Probes

- `/livez` shows that the process can answer. It checks no dependency, and it stays 200 during the drain. Otherwise the platform kills the process before its work is finished.
- `/readyz` returns 503 during startup, during drain, and while a dependency that every request needs is unavailable. Bound the check to one second and cache it briefly.
- The database check has a connection of its own, outside the pool of the requests. A check that waits for that pool makes a busy replica fail, and under load all replicas fail together. A check that skips a full pool hides a database that is down.
- The check asks the dependency itself. It does not wait until a request or a message finds the outage. A worker is also not ready while it cannot receive.
- The status code is the contract. The body is not.
- Probes skip authentication, rate limits, the access log and request metrics.

### gRPC

- The gRPC health service gives the same answer as `/readyz`, also before the signing keys are loaded and during the drain. Clients that balance the load use it.
- Limit the calls in progress and the connections. Refuse a call over the limit with `RESOURCE_EXHAUSTED`.
- A call that exceeds the limit of the server ends with `DEADLINE_EXCEEDED`, not `CANCELLED`. The shorter of the client deadline and the server limit applies.

### Deadlines

| Budget | Default |
|---|---|
| inbound request | 10 s |
| idle keep-alive connection | 120 s. It must be longer than the idle timeout of the proxy in front: 60 s for AWS ALB and nginx, 90 s for Traefik. A shorter one closes a connection that the proxy is about to use, and the client gets a 502. |
| one outbound attempt | 3 s |
| outbound attempts in total | 3, only for idempotent calls, inside the inbound deadline. Follow `Retry-After` only when the wait fits |
| drain delay: `/readyz` returns 503 and the listener still accepts | 5 s |
| in-flight work after the listener closes | 15 s |
| resource close and telemetry flush | 5 s |
| platform termination grace | 30 s |

Stop in this order:

1. Return 503 from `/readyz`. Continue to accept and serve requests for the drain delay.
2. Stop accepting requests, messages and scheduled work.
3. Let accepted work finish. **Do not cancel it yet.**
4. Cancel what remains when the in-flight budget ends.
5. Close workers, clients and pools. Flush telemetry last.

### Kubernetes

- Set requests and limits, startup, readiness and liveness probes, a PodDisruptionBudget, topology spread and a NetworkPolicy.
- Run as non-root with a read-only root filesystem, no added capabilities and `RuntimeDefault` seccomp. Set `automountServiceAccountToken: false`.
- Apply the same security context to migration Jobs.
- Omit `replicas` when a HorizontalPodAutoscaler owns the count.
- Reference images by digest.
- Give each release its own migration Job name. A Job template is immutable, so a fixed name fails on the second release. Wait for the Job before you roll out.

### Data

- Tables and columns use `snake_case`. Table names are plural.
- The connection to the database uses TLS and verifies the server (`sslmode=verify-full`, with `sslrootcert` for a private authority) outside development. Several drivers fall back to plaintext without an error, so the service refuses to start with a weaker mode.
- The migration user owns the schema. The application user cannot change it. Run `ALTER DEFAULT PRIVILEGES` once as the migration user, or the application gets "permission denied" on each new table. Use two users in the integration tests too.
- The previous application version must run against the new schema. The migration runs before the new code, and old instances still serve during the rollout.
- Spread a breaking schema change over four releases:

  | Release | Schema change, runs first | Code |
  |---|---|---|
  | 1 expand | add the new shape, nullable or with a default | write both, read the old |
  | 2 switch | copy the old rows in batches; repeatable | write both, read the new |
  | 3 stop | none | use only the new |
  | 4 contract | drop the old shape | no change |

  A drop in release 3 breaks the instances of release 2 that still write the old shape. After release 4, recovery is a restore, not a down migration.
- Test a restore on a schedule. An untested backup does not count.

### Release Evidence

1. Run the full gate on the release commit.
2. Build the image once. Promote the same digest to every environment.
3. Generate an SBOM and SLSA provenance. Attach both to the digest.
4. Scan the image. Block on a fixable high or critical finding.
5. Pin every CI action to a full commit SHA with a version comment.
6. Give each job the least permission, a timeout and a concurrency group.

## Common Mistakes And Forbidden Patterns

- A listener that closes when readiness changes.
- A shutdown that cancels accepted work first.
- Phase budgets that add up to more than the platform grace.
- A web server that writes its own plain-text access log.
- A log or span that holds the text of a database error.
- A metric that misses rejected requests.

## Verification And Proof

- Compare a real log line with [the log fixture](fixtures/README.md).
- Send SIGTERM during a slow request. Confirm that `/readyz` returns 503, a new request in the drain delay succeeds, and the slow request completes.
- Use all connections of the pool. Confirm that `/readyz` stays 200. Then stop the database under the same load. Confirm 503.
- Stop the database. Confirm that `/readyz` returns 503 and `/livez` returns 200.
- Cause a database error with a marked value, for example an invalid date. Confirm that the value is in no log and no span.
- Stop the collector. Confirm that requests and shutdown stay inside their budgets.
