<!-- Destination: .github/pull_request_template.md. Delete this comment. -->

## Summary

<!-- What changed and why, in two or three sentences. Link the issue and any decision record. -->

## Scenes And Scripts Touched

<!-- List added, moved and renamed scenes, resources and scripts. The exported game is case-sensitive, so a rename that changes only the case can break it. -->

| Path | Change |
|---|---|
| | |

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

- [ ] `./verify.sh` passes.
- [ ] A test fails without this change, or the reason why not is here:
- [ ] For a change to input, UI, audio or feel: what a person checked, and on which device:

## Contracts

- [ ] A save field change raises `VERSION`, and adds a migration and a fixture.
- [ ] An `@rpc` signature change is marked as breaking. Client and server must ship together.
- [ ] A tuning number changed in the workbook, not in a `.tres` file.
- [ ] New `.uid` and `.import` files are in the commit.
