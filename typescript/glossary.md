# Glossary

One meaning for each word in this handbook.

| Term | Meaning | Owner |
|---|---|---|
| AbortSignal | the cancellation contract of I/O, long work, React requests and the shutdown | [async and cancellation](foundations/async-and-cancellation.md) |
| adapter | a module that translates a framework or a format into domain values and ports | [module design](foundations/module-design.md) |
| ADR | a record of one decision, its alternatives and its consequences. It never changes. | [architecture decision records](../platform/process/decision-records.md) |
| boundary parsing | the step from untrusted `unknown` input to a validated typed value | [serialization](foundations/serialization.md) |
| composition root | `src/index.ts`, the only module that knows every concrete adapter | [module design](foundations/module-design.md) |
| contract | HTTP, event, storage, configuration, browser or package behavior that other code relies on | [contracts and compatibility](foundations/contracts-and-compatibility.md) |
| core | `src/core/`: domain values, decisions, use cases and ports, without a framework or an adapter | [module design](foundations/module-design.md) |
| DTO | the value of one boundary. It is parsed and mapped, and is not the domain model. | [serialization](foundations/serialization.md) |
| envelope | the CloudEvents attributes around the `data` of an event | [event contract](../platform/events.md#envelope) |
| error budget | the part of requests that may fail in the window of an SLO | [operability](../platform/process/operability.md) |
| expand, migrate, contract | a schema change in four releases that the previous version survives | [operations contract](../platform/operations.md#data) |
| gate | `npm run verify` | [CI and release](operations/ci-and-release.md) |
| idempotency | a repeated request or message has no second durable effect | [HTTP contract](../platform/http-contract.md#idempotent-writes) |
| inbox | the consumer's record of handled events, by consumer, `source` and `id`. It commits with the effect. | [event contract](../platform/events.md#consume) |
| NodeNext | the TypeScript mode that follows the ESM rules of Node.js, also the `.js` extension | [project setup](foundations/project-setup.md) |
| outbox | a row that commits with the change and that a relay publishes later | [event contract](../platform/events.md#publish) |
| port | a narrow interface that its consumer defines and an adapter implements | [shared constructs](foundations/shared-constructs.md) |
| problem details | the RFC 9457 error body | [HTTP contract](../platform/http-contract.md#errors) |
| readiness, liveness | readiness: the process can accept work. Liveness: the process does not need a restart. | [operations contract](../platform/operations.md#probes) |
| server state | remote data that TanStack Query fetches, caches and invalidates | [frontend data and state](services/frontend-data-and-state.md) |
| thin entry point | `src/main.ts`: configuration, telemetry, signals and exit code, without a business rule | [project setup](foundations/project-setup.md) |
| trust boundary | the point where outside data enters the code and must be bounded and parsed | [security](operations/security.md) |
