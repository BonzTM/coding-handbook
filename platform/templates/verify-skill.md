---
name: verify
description: Prove a change to <project> by starting the real program and using it as its user does. Use before a commit that changes behavior, when asked to verify <project>, or to reproduce a bug from a user's side. Tests alone are not this proof.
---

# Verify <project>

The gate proves the code. This skill proves the program.

## Safety rules

- Never use a real database, account or external service. TODO(verify): name the real systems that a run could reach.
- Use a stub for an external system, and say in the report which one was a stub.
- Never print a real secret.

## 1. Run the driver

```bash
EVIDENCE_DIR="$(mktemp -d)" scripts/verify-runtime.sh
```

Each line is `PASS`, `FAIL` or `SKIP`, the check, and its evidence file. Exit 1 means that a check failed. Exit 2 means that nothing was proven.

## 2. Drive the change itself

The driver does not know your change. Start an instance with `scripts/verify-runtime.sh --keep`, and find the row of your change:

| Feature | How a user reaches it | What proves it |
|---|---|---|
| TODO(verify): the feature | the route, command or button | the result that a user sees, and a second way to read it |

- For a screen, use the browser at a phone width and a desktop width. Keep a screenshot before and after the action.
- For a write, read the result through a second path.
- Drive one wrong input, and one account without the permission where roles exist.
- What you cannot create or reach is not verified. Say so. Do not weaken the check.

## 3. Compare with the base

For a bug fix, show the failure first. Build the base commit in a second worktree, and run the same steps with `APP_BIN=<that build>`. When you add a check to the driver, break the code in a scratch copy and see the check fail.

## Report

Give a table with the claim, the check, the result on the base, the result on the change and the evidence file. End with "Not verified:" and the reasons. Write "none" if there are none.
