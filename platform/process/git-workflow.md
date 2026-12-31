# Git Workflow

Branches, commits, pull requests and merges. Work is trunk-based: `main` is always releasable, green and protected.

## Default Approach

### Branches

- Branch from `main`. Name the branch `feature/`, `fix/`, `chore/` or `bug/` plus the work, for example `feature/order-export`. Never use the name of a tool or agent as the prefix.
- Merge within hours or two days. An older branch drifts from `main`.
- Rebase on `main` to stay current. Do not merge `main` into the branch.
- Put incomplete work behind a feature flag. Do not keep a long-running branch.
- Force-push only your own branch, before the review settles. If somebody else uses the branch, agree first. Never rewrite `main`.
- Create a release branch only when you must support an older release.
- Delete the branch after the merge.

### Commits

The subject on `main` follows [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/):

```text
<type>[(scope)][!]: <description>

<why the change was necessary>

<footer, for example BREAKING CHANGE: ... or Refs: ADR-0007>
```

- Types: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`.
- `feat` causes a minor release and `fix` a patch release. A breaking change of any type causes a major release. The others cause no release.
- Mark a breaking change with `!` or a `BREAKING CHANGE:` footer, and add the migration steps. Without the mark, the next version number is wrong.
- The scope is the module or boundary that changed.
- The description is imperative, lowercase and has no period: `feat(api): add order export endpoint`. State the change, not the file. `update handler` and `fix bug` say nothing.
- The body gives the reason, the constraint or the rejected option.
- Do not add AI attribution or a co-author trailer from a tool. This also applies to pull requests and comments.
- A person writes or reviews each changelog entry, because a subject does not tell users what changes for them.

### Pull Requests

- Make one logical change. Merge a refactor first, then the behavior that needs it.
- Stay below about 400 changed lines, without generated files, vendored code and lockfiles. A reviewer must be able to hold the change in mind. The author splits a larger change. If a wide mechanical change cannot be split, say so in the description.
- Change tests, schemas, migrations, configuration examples, documents, changelog and generated files in the same pull request as the behavior.
- Put generated output, such as stubs, migration scaffolding, API snapshots, golden files and lockfiles, in a separate commit. Name the command that creates it. Never edit it by hand.
- Describe the problem, the approach, the contract change, the proof, the effect on security, privacy and operations, the rollout and the rollback. Write "none" where nothing applies.
- Show the proof as in [agent-verification.md](agent-verification.md#report), with the list of what is not verified.
- Link the issue or the [ADR](decision-records.md) when the reason is not obvious.
- For a dependency update, name the direct changes and explain the indirect ones. Review the lockfile diff, install scripts, licenses, maintenance, advisories and runtime support. Do not mix it with behavior. Do not merge it automatically without this review.

### Review

| Repository | Needed before the merge |
|---|---|
| two or more maintainers | green gate, and the approval of a code owner who is not the author |
| one maintainer | green gate, and a self-review of the full diff. For a risky change, also a review by an independent agent |

- A change is risky when it touches authentication, authorization, personal data, money, a schema, a public contract, concurrency or shutdown, or is hard to undo.
- An independent agent did not write the change. [Review by an agent](agent-verification.md#review-by-an-agent) says what it gets and when to stop.
- With one maintainer, do not require an approval in the branch rule. GitHub [does not let authors approve their own pull request](https://docs.github.com/en/pull-requests/collaborating-with-pull-requests/reviewing-changes-in-pull-requests/approving-a-pull-request-with-required-reviews), so the rule blocks every merge.
- Answer each comment with a change or with evidence. A question about correctness is not a matter of style.

### Merge

- Squash every pull request, and never create a merge commit on `main`. With one commit for each change, the subjects match the changelog, and a revert undoes exactly one change.
- The title of the pull request becomes the subject. Keep it correct when the scope changes. Set the default squash message to the pull request title in the [repository settings](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/configuring-commit-squashing-for-pull-requests), because GitHub otherwise uses the commit message when there is only one commit.
- Protect `main` with a [branch rule](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches), not with an agreement: no direct push, no force-push, linear history, the gate and integration jobs as required checks, dismissal of old approvals after a new commit, and no bypass for administrators. A C# gate runs on Linux, Windows and macOS. See [C# CI](../../csharp/operations/ci-and-release.md).
- GitHub enforces this rule in a private repository only [with a paid plan](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches), GitHub Pro or higher. Without one, record the gap in an ADR. Merge only through pull requests with a green gate, and check `main` with the `git log` command below.
- An urgent fix follows the same rules, without exception. To restore users faster, [roll back](incident-response.md#stabilize).

## Verification And Proof

- Read the branch rule in the repository settings. Confirm that it is active. For a private repository without a paid plan, confirm that the ADR exists.
- `git log --first-parent --oneline main` shows one Conventional Commits subject for each pull request.
- `git diff --check` prints nothing, and the gate passes on the final commit.
- Before a release, compare the subjects since the last tag with the `Unreleased` section of the changelog. Each change that users notice has an entry, and the version step matches.
