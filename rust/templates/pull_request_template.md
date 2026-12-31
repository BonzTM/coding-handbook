## What And Why

<!-- Two or three sentences. Link the issue. Link the decision record if this changes the architecture. -->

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

<!-- The commands that you ran and their results. Name the test that fails without this change. -->

- [ ] `make verify` passes.
- [ ] A test covers the change, including its failure path.
- [ ] `.env.example`, `.sqlx/`, the contract in `api/` and `CHANGELOG.md` match the change.

## Risk

<!-- Does it break a client, a schema, a setting or an event? How do you roll it back? Write "None" if nothing changes for them. -->

The full bar is the [definition of done](<HANDBOOK_URL>/checklists/feature-definition-of-done.md).
