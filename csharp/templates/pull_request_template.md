<!-- Destination: .github/pull_request_template.md. The full list is in checklists/pr-review.md of the handbook. -->

## What And Why

<!-- Two or three sentences. Link the issue. -->

## Checks

- [ ] `pwsh ./verify.ps1` passes. With a database, a broker or the host in the change, `-Integration` too.
- [ ] A test fails without this change. A feature meets the [definition of done](<HANDBOOK_URL>/checklists/feature-definition-of-done.md).
- [ ] The README table, the runbook and the changelog contain what an operator or a client must know.
- [ ] A new package has its [four answers](<HANDBOOK_URL>/decisions/framework-selection.md#approval-questions) below.

## Proof

<!-- CI checks this section. platform/process/agent-verification.md of the coding handbook explains it. -->

| Claim | Check | Base | Change | Evidence |
|---|---|---|---|---|
| | | | | |

- Handbook commit:
- Reading keys: agent-verification=, change-spec=
- Spec:
- Tests removed, skipped or loosened:
- Stand-ins on the proven path:
- Not verified:
- Undo:

## Compatibility

<!-- API, events, schema, configuration: who is affected, what an operator must do, and how to go back. Or "None". -->

None.

## Decision Record

<!-- Link the ADR of an architectural change, or "None". -->

None.
