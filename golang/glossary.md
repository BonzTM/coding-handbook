# Glossary

> Look up one term. You do not need to read the page.

| Term | Meaning | Rules |
|---|---|---|
| adapter | a package that connects the core to a transport, a database, a broker or another service | [package-design.md](foundations/package-design.md) |
| ADR | a record of one decision that is hard to reverse | [architecture-decision-records.md](../platform/process/decision-records.md) |
| attempt | one try to process a message. A timeout counts. | [eventing-and-messaging.md](services/eventing-and-messaging.md) |
| contract | a file in `api/` that other systems depend on | [contracts-and-compatibility.md](foundations/contracts-and-compatibility.md) |
| core | `internal/core`, the rules of the domain | [package-design.md](foundations/package-design.md) |
| dead letter | a message that the consumer gave up on and stored | [eventing-and-messaging.md](services/eventing-and-messaging.md) |
| drain | the time in which `/readyz` returns 503 and the process still serves | [context-and-concurrency.md](foundations/context-and-concurrency.md#shutdown) |
| error budget | the failures that an objective allows | [operability.md](../platform/process/operability.md) |
| expand, migrate, contract | the three releases of a change that would break the old version | [add-migration.md](recipes/add-migration.md) |
| gate | `make verify` | [ci-and-release.md](operations/ci-and-release.md) |
| inbox | the table of processed events. It makes a second delivery harmless. | [eventing-and-messaging.md](services/eventing-and-messaging.md) |
| outbox | the table of events that wait for their publish | [eventing-and-messaging.md](services/eventing-and-messaging.md) |
| principal | the authenticated caller with its tenant and roles | [identity-and-access.md](operations/identity-and-access.md) |
| probe | a file that breaks a rule on purpose, to prove that the check works | [linting.md](quality/linting.md) |
| reference | a complete project in `reference/` | [README.md](README.md) |
| relay | the task that publishes the outbox | [eventing-and-messaging.md](services/eventing-and-messaging.md) |
| settle | to acknowledge a message or to ask for a retry | [eventing-and-messaging.md](services/eventing-and-messaging.md) |
