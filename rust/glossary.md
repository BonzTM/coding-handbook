# Glossary

> A lookup aid. You do not need to read it from start to end.

Each term has one meaning in this handbook. The linked document owns the rule.

## Adapter
A module in the `service` crate that connects `core` to something outside: HTTP, gRPC, a database, or a broker. See [foundations/crate-and-module-design.md](foundations/crate-and-module-design.md).

## ADR (architecture decision record)
A short document with one decision, its reasons, and its consequences. See [decisions/architecture-decision-records.md](decisions/architecture-decision-records.md).

## Audit record
Evidence of who did what, kept apart from logs. See [operations/security.md](operations/security.md#audit-logging).

## Backoff with full jitter
A wait before a retry, drawn at random between zero and a limit that doubles with each attempt. See [operations/resilience.md](operations/resilience.md).

## Cancel safe
Describes a future that can be dropped at any `.await` without losing data. See [foundations/async-and-cancellation.md](foundations/async-and-cancellation.md).

## Checked constructor
The only way to create a type with a rule. It returns an error for invalid input. See [foundations/data-modeling.md](foundations/data-modeling.md).

## Core
The crate with the domain's types, rules, use cases, and traits. It does no I/O. See [foundations/crate-and-module-design.md](foundations/crate-and-module-design.md).

## Cursor
Opaque text that marks a position in a sorted list. See [services/http-services.md](services/http-services.md#lists).

## Dead letter
An event that was set aside after it could not be processed. See [services/eventing-and-messaging.md](services/eventing-and-messaging.md).

## Delivery
A message that a broker has handed to one consumer. Dropping it without an acknowledgment returns it. See [services/eventing-and-messaging.md](services/eventing-and-messaging.md#settle-by-ownership).

## Drain
To finish accepted work after a stop signal while accepting no more. See [foundations/async-and-cancellation.md](foundations/async-and-cancellation.md#graceful-shutdown).

## Edition
A set of language rules that a crate opts into. Crates of different editions work together. See [foundations/project-setup.md](foundations/project-setup.md).

## Expand and contract
A schema change in steps, so that old and new code always work. See [recipes/add-migration.md](recipes/add-migration.md).

## Gate
The ordered checks that `make verify` runs. See [operations/ci-and-release.md](operations/ci-and-release.md).

## Idempotency key
A value the client sends so that repeating a request has the effect of sending it once. See [recipes/add-idempotent-write.md](recipes/add-idempotent-write.md).

## Inbox
The table of event ids that a consumer has applied. See [services/eventing-and-messaging.md](services/eventing-and-messaging.md#idempotent-processing).

## MSRV (minimum supported Rust version)
The oldest toolchain that compiles a crate, stated in `rust-version`. See [foundations/project-setup.md](foundations/project-setup.md#toolchain-policy).

## Newtype
A struct with one private field that gives a plain value a meaning and a rule. See [foundations/data-modeling.md](foundations/data-modeling.md).

## Outbox
A table of events written in the same transaction as the change they describe. A relay publishes them. See [services/eventing-and-messaging.md](services/eventing-and-messaging.md#transactional-outbox).

## Principal
The authenticated caller: subject, tenant, and roles. See [operations/security.md](operations/security.md).

## Projection
State built by applying events. See [services/eventing-and-messaging.md](services/eventing-and-messaging.md).

## Sound
Describes safe code that cannot cause undefined behavior, whatever the caller does. See [foundations/unsafe-and-ffi.md](foundations/unsafe-and-ffi.md).

## Supervision
Owning long-running tasks and reacting when one ends. See [foundations/async-and-cancellation.md](foundations/async-and-cancellation.md#supervision).

## Use case
A public method of a `core` service that performs one action for a caller. See [foundations/crate-and-module-design.md](foundations/crate-and-module-design.md).

## Wire type
A struct that describes data as clients see it. It lives in an adapter and maps to a `core` type. See [foundations/serialization.md](foundations/serialization.md).

## Yank
To mark a published crate version so that new projects do not select it. Existing lock files still use it. See [recipes/release-library-version.md](recipes/release-library-version.md).
