# PR Review Checklist

Read the full diff with these questions. An author without a second maintainer does the same before the merge.

## Design

- [ ] The change does one thing, and the title says it.
- [ ] Each piece of behavior is in the package that owns it. See [package-design.md](../foundations/package-design.md).
- [ ] No function has two responsibilities, and no new abstraction has one user.
- [ ] A new dependency has a reason. See [framework-selection.md](../decisions/framework-selection.md).

## Correctness

- [ ] Each error reaches a caller or a log record. None is lost.
- [ ] Each external call, loop, queue and body has a limit.
- [ ] Each goroutine has an owner and an end.
- [ ] Two writes that belong together are in one transaction.
- [ ] A repeated request or message has one effect.

## Security

- [ ] Each use case checks a role, and each query filters by tenant.
- [ ] Untrusted input is parsed and limited before its use.
- [ ] No secret or personal data in a log, an error, a metric or a test.
- [ ] A sensitive change also passes [security-review.md](security-review.md).

## Compatibility

- [ ] The previous version runs with the new schema, contract and events.
- [ ] A break has a transition and an entry in `CHANGELOG.md`.

## Proof

- [ ] A test fails without the change. Failure paths have tests too.
- [ ] The coverage of the core, the error mappings and the decoders is not lower than before.
- [ ] A new `//nolint` has a reason that is true.
- [ ] CI is green for the last commit.
