# PR Review Checklist

Review gate for a Python change. A solo maintainer uses it on their own diff before the merge.

## Boundaries

- [ ] `core` imports no framework, adapter or telemetry type.
- [ ] Routes, workers and commands parse and map only. Repositories and clients own I/O. `main.py` stays thin.
- [ ] A new port is a small `Protocol` in `core`. There is no service locator, ambient context or `utils.py`.
- [ ] A new package or framework follows [framework selection](../decisions/framework-selection.md), and its lock diff was read.

## Correctness

- [ ] Input is bounded, parsed, authorized and converted to core values.
- [ ] An exception is caught only to map, retry or compensate. Cancellation passes. An error is logged once.
- [ ] Every task and resource has an owner, a deadline, a limit and a cleanup.
- [ ] No blocking call runs on the event loop.
- [ ] SQL is bound, a session belongs to one unit of work, and no network call runs in a transaction.
- [ ] No secret or personal data enters source, logs, errors, metrics, traces, audit records or examples.

## Operation

- [ ] Shared values follow [platform](../../platform/AGENTS.md): error codes, JSON names, log fields, metric names, deadlines.
- [ ] Timeouts, retries, idempotency and overload follow [resilience](../operations/resilience.md).
- [ ] Contracts, migrations, settings, the changelog, the runbook and alerts match the code.
- [ ] Manifests keep [the platform requirements](../../platform/operations.md#kubernetes).

## Proof

- [ ] Tests prove the behavior and its failure, denial and cancellation.
- [ ] The gate is green without a new `noqa`, `type: ignore`, skip or audit exception that has no reason.
- [ ] PostgreSQL proves changed SQL.
- [ ] A changed OpenAPI, protobuf, event or golden file is deliberate.
- [ ] A changed start, package or image was started or installed.
- [ ] A feature passes [the definition of done](feature-definition-of-done.md).

## Verification

```bash
make verify
make test-integration
git diff --check
```
