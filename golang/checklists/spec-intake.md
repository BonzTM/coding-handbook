# Spec Intake Checklist

Decide what to build before you write code. The handbook says how to build it. An answer is complete when you can act on it: a name, a number or a rule.

## Resolve Each Box

1. **Specification.** Take the answer from it.
2. **Question.** Ask once, in one list, before you start. Ask only what changes the design. Always ask about tenancy and compliance, because a later change is expensive.
3. **Default.** If nobody answers, use the [table of defaults](#defaults-when-the-spec-is-silent). Write each default that you used into the delivery notes, with tenancy and compliance first.
4. **Skip.** A section that does not fit the shape has no answer.

Never invent an answer.

| Section | HTTP | gRPC | Worker | CLI | Library |
|---|---|---|---|---|---|
| Scope | yes | yes | yes | yes | yes |
| Identity and tenancy | yes | yes | tenancy | skip | skip |
| Data | if it stores data | if it stores data | yes | if it writes files | skip |
| Integration | yes | yes | yes | external calls | skip |
| Operation | yes | yes | yes | release only | release only |

## Scope

- [ ] The shape: HTTP service, server-rendered web application, gRPC service, worker, CLI, library, or several of them.
- [ ] More than one deployable part has a reason. See [when to split](../../platform/suite.md#split-a-service-only-for-a-reason).
- [ ] What the first version does, and what it does not do.
- [ ] An acceptance test for each feature, in one sentence.
- [ ] Which boundaries have a contract in `api/`, and who uses them.
- [ ] Whether a browser calls the API, and from which origins.

## Identity And Tenancy

- [ ] The identity provider, its issuer and its key address. See [identity-and-access.md](../operations/identity-and-access.md).
- [ ] The roles, and the actions that each role allows.
- [ ] Which rules depend on the owner of a resource.
- [ ] One tenant or many. With many, the isolation: a filter in each query, row-level security, or a database for each tenant.
- [ ] Which actions need an audit record beyond the default.

## Data

- [ ] The entities, their relations and their unique keys.
- [ ] The [class](../operations/data-handling.md#classification) of each field.
- [ ] How long each class is kept, and what a deletion request deletes.
- [ ] The expected number of rows and the growth.
- [ ] A second kind of storage, such as a cache, a search index or an object store, with its reason.

## Integration

- [ ] The external systems: address, credential, limits, and what the service does when one is down.
- [ ] The events that the service publishes and consumes, and the broker.
- [ ] Which writes a client can repeat.

## Operation

- [ ] The platform, the registry and the source of secrets.
- [ ] The telemetry collector.
- [ ] Availability and latency targets, and who answers an alert.
- [ ] Regulations: none, GDPR, HIPAA, PCI or others.
- [ ] How much data may be lost, and how long a restore may take.

## Defaults When The Spec Is Silent

**ADR** means a record in `decisions/`. **Note** means a line in the delivery notes. A decision that is not in this table has no default.

| Decision | Default | Record |
|---|---|---|
| authentication | bearer tokens of an OpenID Connect provider, as in [exampleservice](../reference/exampleservice/README.md). A CLI and a library have none. | ADR |
| authorization | roles in the token, checked in the use case | same ADR |
| tenancy | the data has a `tenant_id` from the token, also with one tenant | ADR, first in the notes |
| browser access | none, so no CORS | note |
| storage | PostgreSQL only | note |
| personal data | names, addresses and similar fields are `restricted-PII` | note |
| retention | until a user deletes it. The deletion is final. | note |
| broker | the one that the platform already has. Otherwise NATS JetStream, as in [exampleworker](../reference/exampleworker/README.md). | ADR |
| delivery | at least once, with an inbox and an outbox | note |
| repeated writes | each create accepts an `Idempotency-Key` | note |
| external calls | [platform deadlines](../../platform/operations.md#deadlines), and an error when the system is down | note |
| platform | Kubernetes, with compose for local work | note |
| registry | `ghcr.io` | note |
| secrets | environment variables from the platform store | note |
| telemetry | OTLP to a collector, logs to standard output | note |
| targets | 99.9% of requests without a 5xx, 99% under 300 ms, over 30 days. Adjust them after a month of traffic. | runbook |
| compliance | none | note, first in the notes |

## Verification

- [ ] Each box has an answer from the specification, from a person or from the table.
- [ ] Each ADR in the table exists.
- [ ] The delivery notes list the defaults.
