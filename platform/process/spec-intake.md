# Spec Intake

The decisions about what to build, settled before the first line of code. Each open question has one default.

## Default Approach

### Resolve Each Question

1. Take the answer from the specification. An existing suite also answers: its ADRs, `contracts/`, `compose.yaml` and the broker or platform that it already runs.
2. If someone can answer, ask all open questions once, in one batch, before the build. Ask only where the answer changes the build. Always ask about tenancy and compliance, because a wrong guess there is expensive to undo.
3. If nobody can answer, take the default from the tables below. Record it and continue. An open question never stops the build.

An answer names a scheme, a product or a number. "TBD" and "probably" are not answers. Never invent an answer that comes from none of these three sources.

"Record" in the tables means:

- **ADR**: an [ADR](decision-records.md) in the `decisions/` directory of the project.
- **note**: a line under `Assumptions` in the project README and in the delivery summary, so that the requester can reject it early.

Put the tenancy and compliance assumptions first.

### Skip By Shape

Skip a question only when the shape of the project makes it meaningless.

| Shape | Skip |
|---|---|
| HTTP, web or gRPC service | data and tenancy when it stores nothing for its callers |
| worker | identity, except its credential for the broker |
| CLI | tenancy, objectives, and runtime except the registry. Identity, unless it calls a remote service |
| library | identity, tenancy, objectives, and runtime except the registry. Data, unless its API handles data |

### Scope And Contracts

| Question | Default | Record |
|---|---|---|
| Shape: HTTP API, server-rendered web app, React application, gRPC service, worker, CLI, library or a combination | the smallest shape that does the job, as [one deployable](../suite.md#split-a-service-only-for-a-reason) | note |
| Scope of the first version | the features that the request names. List all others as non-goals | note |
| Acceptance criteria | write them from the request. Each one is observable and testable. Include failure cases | note |
| Users, operators and separately deployed consumers | one group of users. No consumer outside the suite | note |
| Published contracts, with owner and compatibility period | the files in [suite.md](../suite.md#repository), owned by the provider. Remove an old version as [http-contract.md](../http-contract.md#versions-and-compatibility) says | note |
| Synchronous or asynchronous, for each boundary | synchronous. Use [events](../suite.md#calls-between-services) when the caller does not need the answer | note |
| Browser client | none, so no CORS. If there is one, use the [browser rules](../security.md#browsers) | note |
| User interface | define keyboard use, focus, and the loading, empty, error and success states of each screen. See [React applications](../../typescript/services/react-applications.md) | note |

### Identity And Tenancy

| Question | Default | Record |
|---|---|---|
| Authentication, issuer and audience | OIDC bearer tokens, as in [security.md](../security.md#user-and-service-tokens). None for a worker without an inbound API, a local CLI or a library | ADR |
| Authorization | [roles from the token](../security.md#claims-and-roles), plus a check of the resource owner where a role is not enough | same ADR |
| Audited actions | the [audit list](../security.md#audit). Add reads of regulated data when the compliance regime requires it | note |
| Tenancy | one tenant. Tokens, tables and queries still carry `tenant_id`, because [security.md](../security.md#claims-and-roles) requires it and a later change touches every table and query | ADR |
| Isolation of several tenants | a `tenant_id` column and a filter in every query. Use row-level security or a separate schema or database only for a reason in the ADR. Put the tenant into every cache key, event and idempotency key. Add a cross-tenant test and a test of a missing role to the acceptance criteria | same ADR |

### Data

| Question | Default | Record |
|---|---|---|
| Primary database | PostgreSQL. The framework page of the language names the access library: [Go](../../golang/decisions/framework-selection.md), [C#](../../csharp/decisions/framework-selection.md), [Python](../../python/decisions/framework-selection.md), [TypeScript](../../typescript/decisions/framework-selection.md) | note |
| Other stores: cache, search, objects | none | ADR for each |
| Class, purpose and owner of each field | the [classification rules](data-handling.md#classification) | note |
| Retention, deletion, export and legal basis | operational data for 90 days. Personal data until its purpose ends or the person asks, whichever is first. Then a hard delete | note |

### Integration

| Question | Default | Record |
|---|---|---|
| Broker, when a boundary is asynchronous | NATS JetStream behind an interface of the project, with an outbox and an inbox. See [events.md](../events.md#broker) | ADR |
| Delivery, order, retries, dead letters, repeated HTTP writes | [events.md](../events.md#publish) and [idempotent writes](../http-contract.md#idempotent-writes) | note |
| Each dependency: protocol, owner, address per environment, expected availability and latency, quota | a timeout on every call, retries for idempotent calls only, with the [deadlines](../operations.md#deadlines). Fail closed: return an error and do not continue without the dependency | note |
| Outbound hosts | only hosts from the configuration. A feature that fetches a URL from a user needs the SSRF rules in the security page of the language | note |
| Inputs | every input has a maximum size and one place that parses it. HTTP bodies follow [the limit](../http-contract.md#headers-and-limits) | note |
| Tests that need real systems | the real database and broker in containers, a stub server for external HTTP, and a CI job that runs them | note |

### Runtime

| Question | Default | Record |
|---|---|---|
| Platform | a container on Kubernetes, as in [operations.md](../operations.md#kubernetes). Locally, [Docker Compose](../suite.md#local-development) | note |
| Capacity: replicas, requests, limits, pools, queues | the values of the language templates. Tune them in the [rollout](rollout-readiness.md) | note |
| Source and rotation of secrets | environment variables or mounted files that the platform injects. No secret-manager SDK in the code. Rotate with a rolling restart | note |
| Registry and publishing identity | images go to `ghcr.io` from the release workflow, with the identity of the workflow. Build packages, but do not publish one until the owner names the index, because a publication is hard to take back | note |
| Telemetry destination | JSON logs on standard output, metrics and traces [over OTLP](../operations.md#metrics) | note |
| Configuration, per environment | environment variables, checked at start, with a committed `.env.example`. C# uses `appsettings.json` with environment overrides. Environments differ only in values. Mark each value that reaches the browser as public | note |

### Compliance And Objectives

| Question | Default | Record |
|---|---|---|
| Regime, for example GDPR, HIPAA, PCI DSS or SOC 2, and the permitted storage regions | no regime and no region limit. The rules for personal data and audit still apply | note |
| Service objectives | 99.9% of valid requests succeed, and 99% finish in less than 300 ms, both over 30 days. For a worker, 99% of the work finishes inside its deadline over 7 days. These are targets to tune with measured traffic, not promises to users | note and [runbook](operability.md#runbook) |
| On-call, escalation, vulnerability reports | the repository owner, and a private report path in `SECURITY.md` | note |

## Verification And Proof

- Every question that applies has an answer from the specification, the requester or this page.
- `decisions/0001-*` records the baseline stack. Each choice that differs from a default, and each default marked ADR, has an accepted ADR.
- This command finds all three headings: `rg -n "Assumptions|Non-goals|Acceptance Criteria" README.md docs decisions`.
