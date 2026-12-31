# Agent Verification

How a change is proven when an agent writes most of the code. A claim is not a proof. A person decides from the evidence, because nobody can read every line with full attention.

[decision 0005](../decisions/0005-evidence-for-agent-changes.md) has the research behind these rules.

## Default Approach

### Levels

Use the lowest level that can catch a mistake. A rule in prose is the weakest one, because an agent can miss it.

| Level | Catches | Home |
|---|---|---|
| 1. Types and compiler | a state that must not exist | the code |
| 2. Lint, format, import boundaries, generated files | a forbidden pattern. The message says how to fix it | the gate |
| 3. Unit and contract tests | wrong logic at one boundary | the gate |
| 4. Integration tests on real systems | wrong assumptions about a database or a broker | CI |
| 5. Runtime proof | code that is correct in parts and wrong as a program | the verify skill |
| 6. Independent review | the wrong problem solved, a needless change, a weak test | the pull request |
| 7. Observation after the release | what no earlier level can see | [rollout-readiness.md](rollout-readiness.md) |

If the same correction is necessary twice, move it to a lower level. Then delete the sentence from `AGENTS.md`.

### How Much Proof

| Risk | Examples | Needed |
|---|---|---|
| low | documents, comments, a rename that the compiler checks | levels 1 to 3 |
| normal | a behavior that is easy to undo | levels 1 to 5 where they apply, and a review of the full diff |
| high | the risky changes of [git-workflow.md](git-workflow.md#review) | all levels. The reviewer did not write the change. Show the rollback |

Do not set a target for tokens or time. Published shares of verification run from a sixth to three quarters, and they count different things. Measure what gets through: reverts, defects after the merge, and reviews that found a real problem.

### Rules Of Evidence

1. **Fail first.** Show the check failing on the base commit, and passing on the change. A check that passes on both sides proves nothing about the change.
2. **Use the real path.** Do what the user does. Do not call an internal setter, and do not replace the part that you changed with a mock.
3. **Read the result through a second path.** After a write, reload the page, use another account or read the database.
4. **Prove absence with a control.** "The secret is not in the log" counts only if the log is not empty and the same search finds what must be there.
5. **Drive the wrong input too.** At least one invalid input and, where roles exist, one account without the permission.
6. **Keep the evidence.** Commands with exit codes, responses, screenshots and logs go into a folder that the cleanup does not delete.
7. **Evidence expires.** After an edit, run the affected checks again.
8. **Exit 0 is not enough.** Read how many checks ran and how many were skipped. A tool that did not start is a failure.
9. **Say what is not proven.** "Hard to set up" is an entry in that list, not a reason to be silent.

Never delete, skip or loosen a test to get a green gate. If a test is wrong, say so and change it in its own commit.

### The Verify Skill

Each project that starts, serves or prints something has one scripted way to use it. Without it, each agent invents one, and most stop at the tests.

| Part | Content |
|---|---|
| Driver | one command, such as `make verify-runtime` or `scripts/verify-runtime.sh`. It builds, starts, checks, stops and names the evidence folder. Below one minute where possible |
| Isolation | free loopback ports, a data store that the driver creates, and its own home. It starts with a clean environment and ignores the `.env` files of the developer, because they can name real systems. Two runs at the same time do not collide. It listens on loopback only. An interrupted run leaves no process and no container, also when a process ignores SIGTERM |
| Result | one line for each check: `PASS`, `FAIL` or `SKIP`, the name, the evidence file. Exit 0 is passed, 1 is failed, 2 is could not run |
| Binary from outside | a variable that selects another build, so that the base and the change run through the same checks |
| Stay-up mode | a flag that leaves the program running for manual checks |
| Feature map | for each feature: how a user reaches it, how to drive it, what proves it |
| Skill file | `.agents/skills/verify/SKILL.md`, and the link `.claude/skills/verify`. Claude Code runs a project skill with the name `verify` [before a commit](https://code.claude.com/docs/en/skills#run-your-checks-before-each-commit) |

By shape:

| Shape | Drive | Minimum |
|---|---|---|
| HTTP or gRPC service | the built binary or image, over the network | ready, one success, one refused input, one refused caller, clean stop on SIGTERM, no secret in the log |
| Web application | a browser, against the built frontend and the real backend | the changed path at a phone and a desktop width, an error state, the keyboard |
| Worker | publish to a real broker | the effect happens once after a repeated message, and a bad message goes to the dead letters |
| CLI | the built binary with its own `HOME` | output, exit codes, a wrong argument, the files that it leaves |
| Library | a new project that installs the package | the example of the README |
| Game | the exported build, headless and with input | start, the changed scene, no error in the log. The feel needs a person |
| Infrastructure | a rendered diff, then the live state | the diff holds only the intended objects. After the apply, the state is healthy and the old alert is gone |

To create one:

1. Copy the [skeleton](../templates/verify-runtime.sh). It refuses to pass until it is complete. Find the start command, ports, settings and seed data in the repository. Do not ask for what you can read.
2. Write the driver for the three to five paths that must never break.
3. Run it from a clean checkout.
4. Break the code in a scratch copy, one rule at a time, and see the matching check fail. Confirm first that the edit is on the path that runs. A driver that was never red is a draft.
5. Run it in CI when it is quick and repeatable. A driver that nobody runs stops working without notice.

When a run finds a wrong step in the skill, fix the skill in the same change. When the program is wrong, report it. Do not change the map to match a defect.

### Review By An Agent

The [review skill](../templates/review-skill.md) has the instruction for the reviewer.

- Use a new agent without the history of the build, and another model when you have one. It can read and run commands. It does not edit.
- Give it the request, the acceptance criteria, the diff and the evidence. Do not give it the summary of the builder.
- Ask it to write down what the request demands before it reads the diff, and then to try to refute the claims.
- It looks for unrequested changes, a second copy of an existing helper, a fix in the wrong layer, weaker tests and mocks on the proven path.
- Each finding names a file, a line and a concrete failure. Check a finding against the code before you act on it.
- Stop when a round has no valid finding. After three rounds with new findings, the design is the problem: go back to the [change spec](change-spec.md).

### Report

Put this into the pull request. The [template](../templates/pull-request-proof.md) has the same lines:

| Claim | Check | Base | Change | Evidence |
|---|---|---|---|---|
| AC-2: an expired code gets 410 | `invite_test.go`, driver | 404 | 410 | `expired.json` |

Then these lines:

- `Handbook commit:` the full SHA of the handbook that you read, from `git -C ~/git/coding-handbook rev-parse origin/main`
- `Reading keys:` the last line of this page and of [change-spec.md](change-spec.md), as `agent-verification=<key>, change-spec=<key>`
- `Spec:` its path or link, or "none" and the reason
- `Tests removed, skipped or loosened:` none, or which and why
- `Stand-ins on the proven path:` none, or which
- `Not verified:` none, or what and why
- `Undo:` how

The [proof check](../templates/check-proof.py) fails the pull request when a line is empty, a claim has an empty cell, or a key does not match the page at that commit on `main`. It proves that the author opened the right version to its end. It cannot prove that the author followed it, or that a claim is true. The review does that.

## Verification And Proof

- Each claim in the pull request has a row, and each evidence file exists.
- The driver failed at least once for each rule that it protects.
- The driver passes on `main` from a clean checkout.
- A person can decide about the merge from the report alone.

Reading key: `red-before-green`
