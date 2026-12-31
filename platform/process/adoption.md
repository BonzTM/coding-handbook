# Adoption

How a new or existing project gets the parts of [change-spec.md](change-spec.md) and [agent-verification.md](agent-verification.md), and keeps them.

## Default Approach

### The Parts

Copy each file from `platform/templates/` of this handbook, at its current `main`. Replace `<project>` and each `TODO(verify)`. Never replace a file that the project already has: add the missing content to it.

| Template | Destination | Needed |
|---|---|---|
| [agents-section.md](../templates/agents-section.md) | a section in `AGENTS.md` | always |
| [verify-runtime.sh](../templates/verify-runtime.sh) | `scripts/verify-runtime.sh`, and a CI step after the gate | when the project starts, serves or prints something |
| [verify-skill.md](../templates/verify-skill.md) | `.agents/skills/verify/SKILL.md`, with a link from `.claude/skills/verify` | with the driver |
| [pull-request-proof.md](../templates/pull-request-proof.md) | a section in `.github/pull_request_template.md` | always |
| [check-proof.py](../templates/check-proof.py) | `scripts/check-proof.py`, unchanged | always |
| [github-workflows-proof.yml](../templates/github-workflows-proof.yml) | `.github/workflows/proof.yml`. Make its job `proof` a required check | always |
| [change-spec.md](../templates/change-spec.md) | `specs/0000-template.md` | when a change can need a spec |
| [review-skill.md](../templates/review-skill.md) | `.agents/skills/review-change/SKILL.md`, with a link from `.claude/skills/review-change` | when a change can be risky |

- The driver skeleton exits 2 until it is complete, so an unfinished proof cannot look like a pass.
- A project with outside contributors can leave out the proof check. They cannot be expected to read this handbook.
- A project can keep agent files out of its repository. Then put the driver into `scripts/` and its description into the test documentation.

### Existing Project

One project, one branch, one pull request. Do not start with several at once: the first one shows what the templates miss for your kind of program.

1. **Audit.** Compare the project with the table above. If there is no gate, add the gate first. A driver on top of an unknown state proves little.
2. **Copy** the missing parts in a separate worktree.
3. **Complete the driver** for the three to five paths that must never break. Use the table of [shapes](agent-verification.md#the-verify-skill), and one of the examples below. Probe the program by hand first, and write each check from what you saw.
4. **See it red.** Break the code once for each rule. Fix a check that stays green.
5. **Attack the driver.** Interrupt it at several moments and look for processes and containers. Start it with a wrong setting in the shell and in `.env`. Start it twice.
6. **Complete the skill.** Each row of the feature map comes from a real route, command or button.
7. **Connect it:** CI, `AGENTS.md`, and the pull request template.
8. **Shorten `AGENTS.md`.** Delete each sentence that a check now enforces, and each overview that the code already shows.
9. **Review** the pull request with the new review skill. Fix what it finds in the driver itself.

Existing failures that you find on the way are findings, not part of this change. Report each one, and compare it with `main` first.

Order for several projects: first the ones where a defect harms people or data, then the ones with the most changes by agents. A project without changes can wait.

### New Project

1. Complete [spec-intake.md](spec-intake.md), and create the project with the generator or templates of its language.
2. Copy the parts from the table above.
3. Build the first feature that a user can reach, from its acceptance criteria. Complete the driver in the same pull request.
4. From then on, each feature with a new route, command or screen adds its row to the feature map.

### Worked Examples

| Shape | Project | Shows |
|---|---|---|
| CLI | [agent-context-manager](https://github.com/BonzTM/agent-context-manager/blob/main/scripts/verify-runtime.sh) | an own `HOME`, a real database file, a search for a secret in every file |
| service with a web frontend | `bloom`, `scripts/verify-runtime.sh` | sign-in, each denial next to the same call that succeeds, SQLite and a disposable PostgreSQL |
| several services with a browser | [soundspan](https://github.com/soundspan/soundspan/blob/main/scripts/verify-runtime.sh) | containers, a generated library, an existing browser suite against the real backend |

### Keep It Alive

| When | Do |
|---|---|
| each pull request | CI runs the driver. The proof table is complete |
| a defect reaches a user | ask which level should have caught it, and add the check there |
| a run finds a wrong step in the skill | fix the skill in the same change |
| each month | compare all projects with the table of parts. Drive every row of one feature map, and correct the rows that changed |

Look at the results after ten merged pull requests: how many were reverted, how many defects came after the merge, and how many valid findings the review had. If the review never finds anything, make it rarer. If defects still arrive, the driver misses a path.

## Verification And Proof

- Each needed part of the table exists, and `grep -rn "TODO(verify)" .agents scripts` finds nothing.
- The proof check failed for an empty proof section, and passes for the complete one.
- The pull request shows for each driver check the edit that made it fail.
- The driver passes from a clean checkout and in CI, and an interrupted run leaves nothing behind.
- An agent without history can prove a small change with the skill alone.
