# Checklist: Feature Definition Of Done

Use this before you call a feature complete.

## Behavior

- [ ] A test of observable behavior proves each acceptance criterion. None depends on knowledge that nobody wrote down.
- [ ] The API, the events, the schema, the UI and the errors agree with their contracts.
- [ ] Old and new versions work together where deployments overlap.
- [ ] Input is parsed, bounded and mapped to domain values.
- [ ] Each expected failure has a code. An unknown failure is safe.
- [ ] The UI works with the keyboard, and shows focus, names, and the loading, empty, error and success states.

## Reliability And Security

- [ ] Tests cover authorization, another tenant, injection, SSRF, XSS, replay and size, where they apply.
- [ ] Each I/O call has a timeout, a signal, a retry limit, a concurrency limit and a cleanup.
- [ ] A repeated write or event has one effect.
- [ ] No log, metric, trace, error, snapshot or artifact contains a secret or sensitive data.
- [ ] The migration works on an empty database and on the previous schema, and has a rollout and a recovery plan.

## Operations

- [ ] Logs, metrics, traces, probes, dashboard and alerts answer the question of the operator.
- [ ] The configuration, `.env.example`, the manifest, the changelog and the runbook agree.
- [ ] The limits of queues, pools, batches, responses and memory are written down.
- [ ] The rollout has steps, an observation time, a condition that stops it, an artifact digest and a rollback.
- [ ] The code, dependency, data, alert, runbook and later cleanup have owners.

## Proof

- [ ] `npm run verify` and `npm run test:integration` are green in a clean checkout.
- [ ] You used the feature in the built service, bundle, image or package, and the evidence follows [agent-verification.md](../../platform/process/agent-verification.md#rules-of-evidence).
