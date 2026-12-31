# Feature Definition Of Done Checklist

The author's gate before a feature is complete. Each box points to evidence: a test, a diff, a command output or a changelog line.

## Behavior And Tests

- [ ] The adapter parses, `core` decides and authorizes, the repository or client does I/O, `main.py` connects.
- [ ] Unit tests prove the decisions. Integration tests prove each changed database, broker, file or process boundary.
- [ ] Tests cover invalid input, denial, empty and limit values, partial failure, timeout, cancellation and "not found".
- [ ] Each change of behavior has a test that fails without it.
- [ ] Asynchronous tests use events and fake clocks, not sleeps.

## Contracts And Data

- [ ] HTTP, event, gRPC, CLI and public Python shapes show only deliberate fields.
- [ ] The change is compatible, or follows [the deprecation procedure](../recipes/deprecate-and-remove-contract.md).
- [ ] The previous version of the code works on the new schema.
- [ ] An event change keeps versions, duplicates, order, replay and dead letters correct.
- [ ] New data has a class, a retention time, and rules for logs, deletion and export.

## Settings And Documents

- [ ] A new setting is validated and is in `.env.example`, the README table and the manifests.
- [ ] No secret is in the source, the lock, an example, a log, an error, a build argument or an image.
- [ ] Public names have docstrings.
- [ ] The changelog and the runbook describe what an operator sees.

## Operation

- [ ] Logs, metrics and traces show if the feature works and why it failed, without private data.
- [ ] A new required dependency changes readiness, not liveness.
- [ ] Every outbound call has timeouts, bounded retries for idempotent calls only, and a failure test.
- [ ] Queues, pools, bodies, fan-out and the drain have limits.
- [ ] Objectives, dashboards and alerts match the changed behavior.
- [ ] The rollout, the rollback, the migration and the compatibility have notes that an operator can follow.

## Verification

```bash
make verify
make test-integration
docker compose up --build --wait
```

- [ ] The commands ran on a clean checkout with the committed `uv.lock`.
- [ ] The coverage of decisions, parsing, authorization, retries and cancellation did not fall.
- [ ] The built package or container shows the changed path, the probes and the shutdown. The evidence follows [agent-verification.md](../../platform/process/agent-verification.md#rules-of-evidence).
