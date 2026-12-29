# PR Review Checklist

Review checklist for Rust changes that affect behavior, boundaries, or operations.

## Boundaries

- [ ] The code is in the right crate. `core` gained no adapter dependency.
- [ ] New traits have two implementations or a stated reason.
- [ ] Public items need to be public.
- [ ] Wire types, row types, and domain types stay separate.

## Correctness

- [ ] Invalid values cannot be constructed.
- [ ] Every `match` on your own enum lists all cases.
- [ ] Errors keep their source and are logged once.
- [ ] No `unwrap`, `expect`, or indexing outside tests without a justified `#[expect]`.
- [ ] Numeric conversions and arithmetic on outside values are checked.

## Async And Concurrency

- [ ] Each future can be dropped at any `.await` without leaving broken state.
- [ ] Each task has an owner that waits for it.
- [ ] No blocking call runs on an async thread.
- [ ] No lock is held during I/O, except to share one load that has a short timeout.
- [ ] Channels, queues, and fan-out have limits.

## Security

- [ ] The use case authorizes its caller, and every query filters by tenant.
- [ ] Input is limited, parsed, and validated at the boundary.
- [ ] No secret or personal data appears in logs, errors, or `Debug` output.
- [ ] A sensitive change has a completed [security-review.md](security-review.md).

## Operations

- [ ] New outside calls have a deadline. Retries are safe to repeat.
- [ ] New behavior is visible in logs or metrics with bounded labels.
- [ ] Configuration, migrations, and contracts are in the changelog.
- [ ] Old and new versions work with the same schema.

## Proof

- [ ] A test fails without this change.
- [ ] Failure paths are tested, not only success.
- [ ] `make verify` passed. If SQL changed, `make sqlx-check` and `make test-db` passed too.
- [ ] New dependencies answer the [approval questions](../decisions/framework-selection.md#approval-questions).
- [ ] A new feature meets [feature-definition-of-done.md](feature-definition-of-done.md).
