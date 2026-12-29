# PR Review Checklist

For the reviewer, or for your own review when you are the only maintainer. The [review questions](../foundations/style-and-review.md#review-questions) help with the design.

## Structure

- [ ] The code is in the project that owns it ([shared-constructs.md](../foundations/shared-constructs.md)). `Program.cs` only wires.
- [ ] The change does one thing. Unrelated edits are in another pull request.
- [ ] Nothing is more general or more public than the callers need.

## Correctness

- [ ] Every wait takes the token. Nothing blocks on a task. Every task has an owner.
- [ ] No `catch` hides a failure. A wrapped exception keeps its cause.
- [ ] A side effect is outside every transaction that can run again.
- [ ] Time, random values and settings are injected.
- [ ] Two callers at the same time get a correct result.

## Safety

- [ ] The role and the tenant are checked in the use case. A new endpoint has no `AllowAnonymous`.
- [ ] No secret, personal data or body in logs, errors, tests or examples.
- [ ] A security-relevant change passed the [security review](security-review.md).

## Contracts And Operation

- [ ] API, event, schema and configuration changes are compatible, or announced.
- [ ] New behavior has the logs, metrics and readiness that an operator needs.
- [ ] A new package has its four answers ([framework-selection.md](../decisions/framework-selection.md#approval-questions)). You read the lock files.

## Proof

- [ ] The tests can fail for the right reason. They check results, not calls.
- [ ] No test waits with a sleep.
- [ ] Coverage of the change did not go down. Error mappings and parsers have tests.
- [ ] Database, broker and duplicate deliveries were tested with the real thing.
- [ ] Each new suppression has an ID and a reason.
- [ ] CI is green on three systems, with the integration job.
- [ ] A feature meets the [definition of done](feature-definition-of-done.md).
