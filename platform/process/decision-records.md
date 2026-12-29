# Decision Records

An architecture decision record (ADR) states one decision, its context, the rejected options and the consequences. It tells a later owner why the system is this way.

## Default Approach

### When

Write an ADR for a changed default, a choice that is hard to undo, or a dependency that shapes the design.

| Reason | Examples |
|---|---|
| changed default | layout, error model, validation, logging, configuration, typing, tests or gate. An exception to the dependency direction of the core. Runtime version policy, process and scheduling model, package manager, build or publish model: Native AOT in C#, the build backend in Python, workspaces in TypeScript |
| hard to undo | database, broker and its delivery rules, transport of a boundary, authentication, tenancy, data classes, secret model, service split or merge, shared package, code generation, new public API, consistency, caching or rollout model, irreversible migration, compatibility break, accepted security exception |
| dependency that shapes the design | framework, ORM, broker client, container for dependency injection, key management, monitoring tool, unusual operational dependency |

- Skip the ADR when the choice is obvious, local and cheap to undo. The pull request description is enough. Too many records hide the important ones.
- If unsure, ask: would a competent new owner be surprised, and is it expensive to undo? If both are true, write it.
- Write it as `proposed` before the implementation. You can build at once. Set it to `accepted` in the pull request that merges the change. A record written later invents its reasons.
- An ADR says how and why. What to build comes from [spec intake](spec-intake.md).
- An ADR cannot approve unlimited concurrency, ignored cancellation, migrations at service start, an exposed secret or a weaker gate.

### Files

- Store records in the project repository as `decisions/NNNN-kebab-title.md`, one decision for each file. Not in a wiki, ticket, chat or code comment.
- `NNNN` has four digits and increases. Never reuse, renumber or delete a record. Gaps are allowed.
- The title is `# NNNN. Title`, and it matches the file name.
- `0001` records the language and the baseline stack, so that later exceptions have something to differ from.
- Start from the template of the language: [Go](../../golang/templates/adr-template.md), [C#](../../csharp/templates/adr-template.md), [Python](../../python/templates/adr-template.md), [TypeScript](../../typescript/templates/adr-template.md), [Rust](../../rust/templates/adr-template.md) or [Godot](../../godot/templates/adr-template.md).
- Link `decisions/` from the project README.

### Content

| Part | Content |
|---|---|
| Header | status, date, owner |
| Context | the problem, constraints and evidence. An order of the requester is a valid constraint. Mark a forecast as a forecast |
| Decision | one sentence that a reader can test, then the necessary detail. Name the layers that can use a new dependency |
| Alternatives | each serious option, and why it lost |
| Consequences | good and bad effects on security, privacy, reliability, operations, compatibility, performance, tests and maintenance. Name the ones that do not apply |
| Migration | rollout, rollback and removal, when state, runtime, build or a public contract changes |
| Proof and review | how to see that the decision is implemented, what would reopen it, and the owner of remaining work |

- Put the reasons into the record. A link supports them and does not replace them.
- State a decision, not a plan or a wish. State the reason, not what the code does.
- Popularity and "industry standard" are not reasons.
- Put exact versions into lockfiles, unless the version is the decision.

### Status

| Status | Meaning |
|---|---|
| `proposed` | written, and the change is not merged yet |
| `accepted` | merged and binding |
| `rejected` | decided against. Keep it, so that nobody repeats the discussion |
| `superseded by NNNN` | a later record replaces it |
| `deprecated` | the capability is gone, and nothing replaces it |

To change a decision, write a new record with `Supersedes: NNNN`. In the old record, change only the status and the link. Never edit the body of an accepted record, because the chain of records is the history.

## Verification And Proof

- Each decision that needs a record has one. It became `accepted` in the pull request of the change.
- `ls decisions/` shows unique, increasing numbers.
- `git log --diff-filter=M --oneline -- decisions/` lists only changes of status and links in accepted records.
- Each superseded record links to its replacement, and the replacement links back. No two accepted records conflict.
- The README, change routing, templates and code match the accepted records.
- A person who did not write the records can answer "why is it this way" and "what does it cost to undo" from them alone. With one maintainer, an independent agent answers.
