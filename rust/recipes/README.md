# Recipes

Step-by-step guides for common Rust changes. Each recipe has the same parts: Files To Touch, Steps, Invariants, and Proof.

To find the recipe for a change, start at the Change Routing table in [../AGENTS.md](../AGENTS.md).

## HTTP And gRPC

- [add-http-endpoint.md](add-http-endpoint.md) - add or change a route. Rules: [../services/http-services.md](../services/http-services.md).
- [add-http-middleware.md](add-http-middleware.md) - add behavior that applies to many routes. Rules: [../services/http-services.md](../services/http-services.md).
- [add-idempotent-write.md](add-idempotent-write.md) - make a create request safe to retry. Rules: [../services/http-services.md](../services/http-services.md), [../services/database.md](../services/database.md).
- [add-grpc-method.md](add-grpc-method.md) - add or change a gRPC method. Rules: [../services/grpc-services.md](../services/grpc-services.md).

## Data

- [add-database-feature.md](add-database-feature.md) - add or change a query. Rules: [../services/database.md](../services/database.md).
- [add-migration.md](add-migration.md) - change the schema without an outage. Rules: [../services/database.md](../services/database.md).

## Events And Background Work

- [add-event-consumer.md](add-event-consumer.md) - consume an event type. Rules: [../services/eventing-and-messaging.md](../services/eventing-and-messaging.md).
- [add-event-publisher.md](add-event-publisher.md) - publish an event through the outbox. Rules: [../services/eventing-and-messaging.md](../services/eventing-and-messaging.md).
- [add-background-worker.md](add-background-worker.md) - add a supervised loop. Rules: [../foundations/async-and-cancellation.md](../foundations/async-and-cancellation.md).
- [add-scheduled-job.md](add-scheduled-job.md) - run work on a schedule. Rules: [../foundations/time.md](../foundations/time.md).

## Programs And Configuration

- [add-cli-command.md](add-cli-command.md) - add a subcommand or flag. Rules: [../foundations/configuration.md](../foundations/configuration.md).
- [add-config-key.md](add-config-key.md) - add a setting. Rules: [../foundations/configuration.md](../foundations/configuration.md).
- [add-external-client.md](add-external-client.md) - call another system. Rules: [../operations/resilience.md](../operations/resilience.md).
- [add-metric.md](add-metric.md) - make a behavior measurable. Rules: [../operations/observability.md](../operations/observability.md).

## Structure, Dependencies, And Releases

- [add-workspace-crate.md](add-workspace-crate.md) - split code into a new crate. Rules: [../foundations/crate-and-module-design.md](../foundations/crate-and-module-design.md).
- [bump-dependency.md](bump-dependency.md) - add, update, or remove a crate, or raise the toolchain. Rules: [../decisions/framework-selection.md](../decisions/framework-selection.md).
- [deprecate-and-remove-contract.md](deprecate-and-remove-contract.md) - retire something others use. Rules: [../foundations/contracts-and-compatibility.md](../foundations/contracts-and-compatibility.md).
- [release-library-version.md](release-library-version.md) - publish a crate. Rules: [../operations/ci-and-release.md](../operations/ci-and-release.md).
