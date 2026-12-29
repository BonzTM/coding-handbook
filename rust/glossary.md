# Glossary

Each term has one meaning in this handbook. The linked page owns the rule.

| Term | Meaning |
|---|---|
| [Adapter](foundations/crate-and-module-design.md) | A module in the `service` crate that connects `core` to something outside: HTTP, gRPC, a database, or a broker. |
| [ADR (architecture decision record)](../platform/process/decision-records.md) | A short document with one decision, its reasons, and its consequences. |
| [Audit record](operations/security.md#audit-logging) | Evidence of who did what, kept apart from logs. |
| [Backoff with full jitter](operations/resilience.md) | A wait before a retry, drawn at random between zero and a limit that doubles with each attempt. |
| [Cancel safe](foundations/async-and-cancellation.md) | Describes a future that can be dropped at any `.await` without losing data. |
| [Checked constructor](foundations/data-modeling.md) | The only way to create a type with a rule. It returns an error for invalid input. |
| [Core](foundations/crate-and-module-design.md) | The crate with the domain's types, rules, use cases, and traits. It does no I/O. |
| [Cursor](../platform/http-contract.md#lists) | Opaque text that marks a position in a sorted list. |
| [Dead letter](services/eventing-and-messaging.md) | An event that was set aside after it could not be processed. |
| [Delivery](services/eventing-and-messaging.md#settle-by-ownership) | A message that a broker has handed to one consumer. Dropping it without an acknowledgment returns it. |
| [Drain](foundations/async-and-cancellation.md#graceful-shutdown) | To finish accepted work after a stop signal while accepting no more. |
| [Expand and contract](recipes/add-migration.md) | A schema change in steps, so that old and new code always work. |
| [Gate](operations/ci-and-release.md) | The ordered checks that `make verify` runs. |
| [Idempotency key](recipes/add-idempotent-write.md) | A value the client sends so that repeating a request has the effect of sending it once. |
| [Inbox](services/eventing-and-messaging.md#consume) | The table of event ids that a consumer has applied. |
| [MSRV (minimum supported Rust version)](foundations/project-setup.md#toolchain-policy) | The oldest toolchain that compiles a crate, stated in `rust-version`. |
| [Outbox](services/eventing-and-messaging.md#publish) | A table of events written in the same transaction as the change they describe. A relay publishes them. |
| [Principal](operations/security.md) | The authenticated caller: subject, tenant, and roles. |
| [Sound](foundations/unsafe-and-ffi.md) | Describes safe code that cannot cause undefined behavior, whatever the caller does. |
| [Supervision](foundations/async-and-cancellation.md#supervision) | Owning long-running tasks and reacting when one ends. |
| [Use case](foundations/crate-and-module-design.md) | A public method of a `core` service that performs one action for a caller. |
| [Wire type](foundations/serialization.md) | A struct that describes data as clients see it. It lives in an adapter and maps to a `core` type. |
