# Recipes

Steps for common changes. Each recipe has Files To Touch, Steps, Invariants, and Proof. [Change Routing](../AGENTS.md#change-routing) names the recipe for a change.

| Recipe | Use it to |
|---|---|
| [add-http-endpoint.md](add-http-endpoint.md) | add or change a route |
| [add-http-middleware.md](add-http-middleware.md) | add behavior that applies to many routes |
| [add-idempotent-write.md](add-idempotent-write.md) | make a create request safe to retry |
| [add-grpc-method.md](add-grpc-method.md) | add or change a gRPC method |
| [add-database-feature.md](add-database-feature.md) | add or change a query |
| [add-migration.md](add-migration.md) | change the schema without an outage |
| [add-event-consumer.md](add-event-consumer.md) | consume an event type |
| [add-event-publisher.md](add-event-publisher.md) | publish an event through the outbox |
| [add-background-worker.md](add-background-worker.md) | add a supervised loop |
| [add-scheduled-job.md](add-scheduled-job.md) | run work on a schedule |
| [add-cli-command.md](add-cli-command.md) | add a subcommand or flag |
| [add-config-key.md](add-config-key.md) | add a setting |
| [add-external-client.md](add-external-client.md) | call another system |
| [add-metric.md](add-metric.md) | make a behavior measurable |
| [add-workspace-crate.md](add-workspace-crate.md) | split code into a new crate |
| [bump-dependency.md](bump-dependency.md) | add, update, or remove a crate, or raise the toolchain |
| [deprecate-and-remove-contract.md](deprecate-and-remove-contract.md) | retire something others use |
| [release-library-version.md](release-library-version.md) | publish a crate |
