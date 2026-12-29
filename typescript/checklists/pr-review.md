# Checklist: PR Review

Each box needs evidence: a diff, a test, a CI result, an artifact or a decision.

## Intent And Architecture

- [ ] The description states the result for the user or operator, the scope, and what is not included.
- [ ] The files of the matching [Change Routing](../AGENTS.md#change-routing) row changed together.
- [ ] `api -> core <- db` still holds. Each feature owns its files.
- [ ] A new dependency, public API, table, background task or network call has a reason.
- [ ] A changed invariant or a decision that is hard to reverse links an accepted ADR.

## Correctness And Risk

- [ ] External input is bounded and parsed before use.
- [ ] Authentication, authorization, tenant isolation and redaction are correct.
- [ ] Asynchronous work has an owner, a timeout, a signal, a limit and an observed failure.
- [ ] SQL has parameters, rows are parsed, clients are released, and the migration fits the running version.
- [ ] React uses semantic elements, works with the keyboard, and cleans up its effects.
- [ ] Compatibility, idempotency, retries, partial failure and rollback are solved.

## Maintainability

- [ ] Each function has one responsibility. A large one that changed was split or has a reason.
- [ ] Names, types, comments and exports carry the domain meaning. No assertion hides a gap.
- [ ] Tests cover success, the important failures and cancellation.
- [ ] The lockfile, generated files, schema, migration, configuration, changelog and runbook were read.
- [ ] A suppression is exact, local and explained.

## Proof

- [ ] `npm run verify` is green in CI after a clean install, without a warning.
- [ ] The real boundary is proven: PostgreSQL, the built service, the packed library or the deployed page.
- [ ] Integration, security, accessibility and rollout evidence is linked where it applies.
- [ ] The reviewer can say how a failure is detected, handled and repaired.
