# Framework Selection

The default library for each concern, and the bar for a new one.

## Default Approach

Start with the standard library. Before you add a dependency, answer these in the pull request:

1. What does the standard library or the current stack not do well enough?
2. When was the last release, who maintains it, and does it have open advisories?
3. Which license does it have, and which modules does it add?
4. How do you remove it later?
5. Does it use global state, reflection or its own context type? Such a library reaches into code that does not call it.

Everything that is not the default needs an [ADR](../../platform/process/decision-records.md). For an escalation of the table, one paragraph is enough: which condition is true, and which code may use the library.

## Defaults

| Concern | Default | Escalation | Avoid |
|---|---|---|---|
| HTTP routing | `net/http` with `ServeMux` | `chi` for many nested route groups | a framework with its own context type |
| HTTP contract | hand-written OpenAPI with `kin-openapi` tests, [ADR 0003](0003-openapi-document-with-contract-tests.md) | `oapi-codegen` | a contract from comments |
| gRPC | `grpc-go`, `buf` | `connectrpc.com/connect` for browsers | |
| JSON | `encoding/json/v2`, [ADR 0004](0004-strict-json-v2.md) | | |
| validation | code in the use case | | struct tags with rules of the domain |
| tokens | `golang-jwt/jwt/v5`, `MicahParks/keyfunc/v3` | | own cryptography |
| service tokens | `golang.org/x/oauth2/clientcredentials` | | a static token |
| CORS | none | `rs/cors` with an allowlist | a wildcard with credentials |
| CSRF | `http.CrossOriginProtection` | | |
| HTML | `html/template` | `templ` for many components | `text/template` |
| sessions | `alexedwards/scs/v2` with PostgreSQL | | tokens in browser storage |
| CLI | `flag` | `cobra` | `viper` |
| settings | code in `internal/config` | | a global configuration object |
| logs | `log/slog` | | another logger |
| metrics, traces | OpenTelemetry SDK with OTLP | | a client of one vendor |
| database | `database/sql`, `pgx`, `sqlc` | `pgx` pool for `COPY` or `LISTEN` | an ORM |
| migrations | `goose` | | changes by hand |
| embedded database, for a CLI | `modernc.org/sqlite`, without cgo | | `mattn/go-sqlite3`, which needs cgo |
| broker | NATS JetStream with `nats.go` | the broker of the platform | a framework that hides the acknowledgement |
| identifiers | `uuid` of the standard library | | sequential public numbers |
| money | integer in the minor unit | `shopspring/decimal` for rates | `float64` |
| retries | the function in [add-external-client.md](../recipes/add-external-client.md) | | a loop without jitter |
| circuit breaker | none | `sony/gobreaker/v2` | |
| rate limit | the gateway | `golang.org/x/time/rate` | |
| schedule | `runtime.Every`, or a Kubernetes CronJob, see [add-scheduled-job.md](../recipes/add-scheduled-job.md) | | a cron library in each instance |
| cache | none | `golang-lru/v2/expirable`, `singleflight` | a map without a limit |
| tests | `testing`, `testing/synctest` | `go-cmp`, `testify/require` | an assertion language, mock generators |
| benchmarks | `testing.B`, `benchstat` | | one run |
| linkage | without cgo | | cgo without an ADR |

### A Framework That Somebody Orders

Use it, and write an ADR that says so. Keep it inside `internal/api/http`. `internal/core` stays free of it. The contracts, the settings, the logs and the gate do not change. A framework on `fasthttp`, such as Fiber, does not work with `net/http` middleware or `httptest`. Say that before the work starts.

## Common Mistakes And Forbidden Patterns

- A dependency for one small function.
- A library because it was good in another language.
- A dependency that nobody maintains.
- A library that depends on cgo when a pure Go one exists.

## Verification And Proof

- The pull request answers the five questions.
- The diff of `go.mod` has only the expected modules.
- `make vuln` passes.
