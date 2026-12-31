# Spec Intake

The decisions about what to build, settled before the first line of code. Each open question has one default. For a later feature or fix, use [change-spec.md](change-spec.md).

## Default Approach

### Resolve Each Question

1. Take the answer from the specification. An existing suite also answers: its ADRs, `contracts/`, `compose.yaml` and the platform that it already runs.
2. Ask all open questions once, in one batch, before the build. Ask only where the answer changes the build. Always ask about tenancy and compliance, because a wrong guess there is expensive to undo.
3. Take the default from the tables below, record it and continue. Do this without questions when nobody can answer, or when the requester says "just build it". An open question never stops the build.
4. If no row answers a question, look at the kind of choice:
   - A choice that costs money, reaches real people or is hard to undo: build an interface with a local fake. List the missing choice first under `Assumptions`. Never select a paid provider, and never send a real message.
   - A detail inside the project: take the smallest solution that passes the acceptance criteria, and list it.

An answer names a scheme, a product or a number. "TBD" and "probably" are not answers.

Write the results into the project README:

| Heading | Content |
|---|---|
| `Assumptions` | first the missing choices, then tenancy and compliance, then every other default marked **note**. Repeat this list in the delivery summary, so that the requester can reject an entry early |
| `Non-goals` | what the first version does not do |
| `Acceptance Criteria` | the criteria from the table below |

**ADR** means a [decision record](decision-records.md) in `decisions/`. Write it as `proposed` and start to build. It becomes `accepted` when the change merges.

### Skip By Shape

Skip a question only when the shape makes it meaningless.

| Shape | Skip |
|---|---|
| any shape that stores nothing for its callers | data, backup and tenancy |
| worker | identity, except its credential for the broker |
| CLI | tenancy, objectives, and runtime except the registry. Identity, unless it calls a remote service |
| library | identity, tenancy, objectives, and runtime except the registry |

### Scope And Contracts

| Question | Default | Record |
|---|---|---|
| Language | the language of the existing suite. For a new suite: Go for a service, worker or CLI, TypeScript for a browser application, Godot for a game. Rust instead of Go when the specification asks for it, or needs one of these: predictable latency without garbage collection, a small memory limit, CPU-heavy work, or a native or WebAssembly library for other languages. Record the need in ADR `0001` | ADR `0001` |
| Shape: HTTP API, server-rendered web application, React application, gRPC service, worker, CLI, library or a combination | an HTTP API. Always the smallest shape that does the job, as [one deployable](../suite.md#split-a-service-only-for-a-reason) | note |
| Name and place | the plural of the main record, for example `orders`, in the current repository. The package path and the image owner come from the Git remote. Without a remote, use `example.com/<name>` and list the owner as a missing choice | note |
| Scope of the first version | the features that the request names. For a stored record: create it, read one, list them. Update and delete only when the request or a rule for personal data needs them | note |
| Acceptance criteria | one sentence for each feature, and one for each failure that a user can notice. Each is observable and testable | note |
| Users, operators and consumers | one group of users in one tenant. No consumer outside the suite | note |
| Published contracts, with owner and compatibility period | the files in [suite.md](../suite.md#repository), owned by the provider. Remove an old version as [http-contract.md](../http-contract.md#versions-and-compatibility) says | note |
| Synchronous or asynchronous, for each boundary | synchronous when the caller needs the answer. Otherwise a [side effect](#integration) | note |
| Browser client | none, so no CORS. If there is one, use the [browser rules](../security.md#browsers) | note |
| User interface | server-rendered: `services/web-apps.md` of [Go](../../golang/services/web-apps.md), [C#](../../csharp/services/web-apps.md), [Python](../../python/services/web-apps.md) or [Rust](../../rust/services/web-apps.md). Browser application: [React](../../typescript/services/react-applications.md). Define keyboard use, focus, and the loading, empty, error and success states of each screen | note |

### Identity And Tenancy

| Question | Default | Record |
|---|---|---|
| Authentication | OIDC bearer tokens, as in [security.md](../security.md#user-and-service-tokens). The audience is the name of the service. None for a worker without an inbound API, a local CLI or a library | ADR |
| Identity provider | locally the [Keycloak realm of this handbook](../local-identity/README.md). For production, `AUTH_ISSUER` is a missing choice of the owner | note |
| Authorization | [roles](../security.md#claims-and-roles): `<name>.reader` reads, `<name>.writer` creates and changes. A service with personal data has a third one, `<name>.privacy`, that exports and deletes the data of a person. A role covers all records of the tenant. Add a check of the record owner only when end users sign in and see their own records | same ADR |
| Audited actions | the [audit list](../security.md#audit). Add reads of regulated data when the compliance regime requires it | note |
| Tenancy | one tenant. The provider adds the fixed claim `tenant_id: default`. Tables and queries still use `tenant_id`, because [security.md](../security.md#claims-and-roles) requires it and a later change touches every table and query | ADR |
| Isolation of several tenants | a `tenant_id` column and a filter in every query. Use row-level security, or a schema or database for each tenant, only for a reason in the ADR. Put the tenant into every cache key, event and idempotency key. Add a cross-tenant test and a test of a missing role to the acceptance criteria | same ADR |

### Data

| Question | Default | Record |
|---|---|---|
| Fields, keys and states | only fields that an acceptance criterion or the [API rules](../http-contract.md#json) use. A state only when a criterion changes it. The server creates the key. A record about a person holds the ID that the caller gives this person, for example `customerId`, and only the contact fields that a criterion uses | note |
| Primary database | PostgreSQL. The framework page of the language names the access library: [Go](../../golang/decisions/framework-selection.md), [C#](../../csharp/decisions/framework-selection.md), [Python](../../python/decisions/framework-selection.md), [TypeScript](../../typescript/decisions/framework-selection.md), [Rust](../../rust/decisions/framework-selection.md). A CLI uses files, or SQLite when it needs queries | note |
| Other stores: cache, search, objects | none | ADR for each |
| Class, purpose and owner of each field | the [classification rules](data-handling.md#classification) | note |
| Retention, deletion, export and legal basis | the [retention table](data-handling.md#retention-and-deletion). The basis is the contract with the person when that person asked for the record. Any other basis is a missing choice | note |
| Backup | daily, kept for 30 days, at most 24 hours of lost data, restored in 4 hours. Restore once before the first release. These are start values to tune | note |

### Integration

| Question | Default | Record |
|---|---|---|
| Side effect inside one service, for example a mail or a webhook | write an [outbox](../events.md#publish) row in the transaction of the change. A background worker in the same deployable calls the provider, with the [attempts and waits](../events.md#retry-and-dead-letters) of events.md. It sends the ID of the row as the deduplication key. The caller gets success when the transaction commits. An outage of the provider pauses the worker. It rejects no request, and `/readyz` stays 200 | note |
| Broker | none, until another service consumes an event. Then NATS JetStream behind an interface of the project. See [events.md](../events.md#broker) | ADR |
| Message to a person | a plain-text email to the address in the record. Until the owner names a provider, a fake marks the row as sent and sends nothing. The service refuses to start with the fake when `APP_ENV` is not `development` or `test` | note, as a missing choice |
| Delivery, order, dead letters, repeated HTTP writes | [events.md](../events.md#publish) and [idempotent writes](../http-contract.md#idempotent-writes) | note |
| Each dependency that a request needs: protocol, owner, address per environment, expected availability and latency, quota | a timeout on every call, retries for idempotent calls only, with the [deadlines](../operations.md#deadlines). Fail closed: return an error and do not continue without the dependency | note |
| Outbound hosts | only hosts from the configuration. A feature that fetches a URL from a user needs the SSRF rules in the security page of the language | note |
| Inputs | one place parses each input. A text field has at most 255 characters and a list at most 100 entries. HTTP bodies follow [the limit](../http-contract.md#headers-and-limits) | note |
| Tests that need real systems | the real database and broker in containers, a stub server for external HTTP, and a CI job that runs them | note |

### Runtime

| Question | Default | Record |
|---|---|---|
| Platform | a container on Kubernetes, as in [operations.md](../operations.md#kubernetes). Locally, [Docker Compose](../suite.md#local-development) | note |
| Capacity: load, replicas, requests, limits, pools, queues | the values of the language templates, on one database. Tune them in the [rollout](rollout-readiness.md) | note |
| Source and rotation of secrets | environment variables or mounted files that the platform injects. No secret-manager SDK in the code. Rotate with a rolling restart | note |
| Registry and publishing identity | images go to `ghcr.io` from the release workflow, with the identity of the workflow. Build packages, but do not publish one until the owner names the index, because a publication is hard to take back | note |
| Telemetry destination | JSON logs on standard output, metrics and traces [over OTLP](../operations.md#metrics) | note |
| Configuration, per environment | environment variables, checked at start, with a committed `.env.example`. C# uses `appsettings.json` with environment overrides. List the values that have a default. A missing value without one stops the start. Environments differ only in values. Mark each value that reaches the browser as public | note |

### Compliance And Objectives

| Question | Default | Record |
|---|---|---|
| Regime, for example GDPR, HIPAA, PCI DSS or SOC 2, and the permitted storage regions | no regime and no region limit. The rules for personal data and audit still apply | note |
| Service objectives | 99.9% of valid requests succeed, and 99% finish in less than 250 ms. For a worker or side effect, 99% of the work finishes within 5 minutes. Each over 30 days. These are start values to tune with measured traffic, not promises to users | note and [runbook](operability.md#runbook) |
| Rollout and incident numbers | the start values in [rollout-readiness.md](rollout-readiness.md#start-values) and [incident-response.md](incident-response.md#start-values) | runbook |
| On-call, escalation, vulnerability reports | the repository owner, and a private report path in `SECURITY.md` | note |

## Verification And Proof

- Every question that applies has an answer from the specification, the requester or this page.
- `decisions/0001-*` records the language and the baseline stack. Each choice that differs from a default, and each default marked ADR, has an ADR.
- This command prints nothing:

  ```bash
  for h in Assumptions Non-goals "Acceptance Criteria"; do grep -q "^#.*$h" README.md || echo "missing: $h"; done
  ```
