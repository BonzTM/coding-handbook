# Feature Definition Of Done

The bar for the author. A reviewer must be able to trace each box to a test, a diff, a metric, or a changelog line.

## Behavior And Tests

- [ ] The transport parses, `core` decides, storage persists.
- [ ] Input is validated at every boundary, and the use case authorizes its caller before it touches storage.
- [ ] A test fails without the change. It is at the right level per [testing.md](../quality/testing.md). SQL and brokers are not mocked.
- [ ] Tests cover invalid input, a missing role, another tenant, limits, not found, partial failure, and cancellation.
- [ ] Tests are deterministic. The clock is injected, and no `sleep` waits for work.

## Contracts And Data

- [ ] Each wire type is its own `serde` struct in the adapter. See [serialization.md](../foundations/serialization.md).
- [ ] The change is compatible, or it follows [deprecate-and-remove-contract.md](../recipes/deprecate-and-remove-contract.md).
- [ ] Old and new code work with the same schema. See [add-migration.md](../recipes/add-migration.md).
- [ ] A changed event keeps its order rule, and a repeated delivery has one effect.

## Configuration And Documentation

- [ ] New settings follow [add-config-key.md](../recipes/add-config-key.md) and are in `.env.example`.
- [ ] No secret is in source, logs, panic messages, `Debug` output, or build arguments.
- [ ] Public items have doc comments with `# Errors` and `# Panics`.

## Operations

- [ ] A log or metric answers "is it working?" and "why did it fail?". Attributes have few values.
- [ ] `/readyz` covers a new dependency that every request needs. `/livez` does not.
- [ ] A new outbound call has a deadline and a retry policy. See [resilience.md](../operations/resilience.md).
- [ ] A changed objective has its alert and runbook entry. See [operability.md](../../platform/process/operability.md).
- [ ] The changelog names each change that an operator or client can see.

## Verification

- [ ] `make verify` passes from a clean tree. `make test-integration` passes when SQL or events changed.
- [ ] You used the feature in the built program, and the evidence follows [agent-verification.md](../../platform/process/agent-verification.md#rules-of-evidence).
- [ ] `make cover` shows no loss in `core`, the error mapping, and the decoders.
