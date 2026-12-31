<!-- Copy to .github/pull_request_template.md. -->

## Summary

<what changed and why, with the issue link>

## Checks

- [ ] `make verify` passes. `make test-integration` passes if SQL, migrations or transactions changed.
- [ ] A test fails without this change and passes with it.
- [ ] Settings, contracts, migrations, operator documents and `CHANGELOG.md` match the code.
- [ ] Each new dependency has a reason. The `uv.lock` diff is reviewed.
- [ ] An ADR exists for a decision that is hard to reverse.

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

## Compatibility And Rollback

<breaking change, migration, rollout order and rollback, or "None">

## Security And Operations

<effect on trust boundaries, secrets, telemetry, capacity and alerts, or "None">
