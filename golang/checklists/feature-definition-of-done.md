# Feature Definition Of Done

A feature is done when each box has evidence: a test, a line of the diff or an observation.

## Behavior

- [ ] Each acceptance criterion has a test.
- [ ] Failure paths have tests: invalid input, no permission, another tenant, not found, conflict, timeout.
- [ ] The tests fail without the change. They use no real sleep and no date that expires.
- [ ] SQL and concurrency have integration tests on a real database.

## Boundaries

- [ ] The contract in `api/` describes the new behavior, and the tests check it.
- [ ] `make api-breaking` passes, or the transition is documented.
- [ ] A migration works with the previous version of the code.
- [ ] A write that a client or a broker can repeat has one effect.

## Operation

- [ ] A failure of the feature is visible in the logs and in a metric.
- [ ] Each new external call has a deadline, a limit on attempts and a defined behavior when the system is down.
- [ ] Each new setting is validated and is in `.env.example`.
- [ ] The runbook has each new alert, command and dependency.

## Documents

- [ ] `CHANGELOG.md` has the change if an operator or a client can see it.
- [ ] A decision that is hard to reverse has an ADR.

## Verification

- [ ] `make verify` and `make integration` pass on the last commit.
- [ ] You used the feature in the built image, and the evidence follows [agent-verification.md](../../platform/process/agent-verification.md#rules-of-evidence).
