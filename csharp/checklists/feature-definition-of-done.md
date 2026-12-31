# Feature Definition of Done Checklist

For the author, before the review. Point to the evidence for each box: a test, a line of the diff, a metric.

## Behavior

- [ ] The acceptance criteria of the specification are met, each with a test.
- [ ] The rule is in Core. The endpoint translates, and Infrastructure stores.
- [ ] Input is validated. The use case checks the role and the tenant.
- [ ] Tests cover wrong input, a missing role, another tenant, limits, "not found", a conflict, a cancelled request and a dependency that fails.
- [ ] Each new test failed without the change.
- [ ] A database or another service has an [integration test](../quality/testing.md#integration-defaults).

## Contracts And Data

- [ ] The diff of `api/`, `contracts/events/` and the golden files contains only what you wanted.
- [ ] Old clients still work, or the [removal](../recipes/deprecate-and-remove-contract.md) has begun.
- [ ] The previous version runs on the new schema.
- [ ] A write that a client can repeat is idempotent.

## Operation

- [ ] An operator can see from logs, metrics and traces whether the feature works, and why not.
- [ ] A change that matters has an audit record.
- [ ] `/readyz` contains a new dependency that all requests need.
- [ ] A new outbound call has a timeout, a retry decision and a result for the failure.
- [ ] New keys are validated, and in `appsettings.json`, the README and the manifest.
- [ ] No secret and no personal data in code, logs, errors or metrics.
- [ ] A changed objective, alert or manual step is in the runbook of the project.
- [ ] The changelog names what an operator or a client notices. A public API has XML comments with its contract.

## Verification

```powershell
pwsh ./verify.ps1 -Integration
```

It passes from a clean checkout. You also used the feature in the published program, and the evidence follows [agent-verification.md](../../platform/process/agent-verification.md#rules-of-evidence).
