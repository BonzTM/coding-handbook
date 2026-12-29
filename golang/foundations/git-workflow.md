# Git Workflow

How a change reaches `main`.

## Default Approach

1. Branch from `main`: `feature/<topic>`, `fix/<topic>`, `chore/<topic>` or `bug/<topic>`. Keep the branch for days, not weeks.
2. Commit in steps that each pass the gate.
3. Open a pull request with one change, in fewer than about 400 lines without generated code. Put a refactor in its own pull request.
4. Rebase on `main` when it moved. Do not merge `main` into the branch.
5. Squash and merge. Delete the branch.

### Commit Messages

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/). The title of the pull request becomes the commit on `main`.

```text
fix(orders): keep the idempotency key free after a timeout

A client that disconnected blocked its own retry for a day.
```

- Types: `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`.
- Write the subject in the imperative and in lower case, without a period.
- The body says why. The diff says what.
- Mark a break with `!` and a `BREAKING CHANGE:` footer.

### Protected Main

- `main` accepts only pull requests with a green CI.
- **When the project has a second maintainer, a person other than the author must approve.** New commits dismiss the approval.
- With one maintainer, do not require an approval. GitHub does not let an author approve their own pull request. The author reads the full diff with [the review checklist](../checklists/pr-review.md) instead.
- Nobody pushes to `main` or rewrites it.

### Unfinished Work

Merge it behind a setting that is off, see [feature flags](configuration.md#feature-flags). Do not keep a long branch.

## Common Mistakes And Forbidden Patterns

- A refactor and a behavior change in one diff.
- A subject that repeats the diff: "update handler.go".
- A bypass of the gate for an urgent fix.

## Verification And Proof

- `git log --oneline main` reads like a list of changes.
- A direct push to `main` is refused.
