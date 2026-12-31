# Change Spec

What one change must do, agreed before the code. [spec-intake.md](spec-intake.md) settles a new project. This page covers each later feature or fix.

## Default Approach

### When

A spec costs time and tokens. Write one only where it prevents wrong work.

| Change | Write |
|---|---|
| The result is obvious and one module changes, or it is a bug with a known cause | no file. State the expected behavior and its proof in one or two sentences before the edit |
| New behavior in three or more production modules, a schema, a public contract, authorization, money, personal data, or work for several agents | a change spec |
| The question is what to build at all | a throwaway prototype first. Then a change spec for the result |

A bug with an unknown cause needs a diagnosis, not a spec. Reproduce it first.

### Content

Copy [the template](../templates/change-spec.md) to `specs/NNNN-kebab-title.md`, or into the issue when the project keeps its specs there. A project uses one place. Keep the spec to one page.

| Part | Rule |
|---|---|
| Problem | who has it, and the evidence: a request, an issue, a log line or a number |
| Outcome | what is different for this person afterwards. Not a list of tasks |
| Acceptance criteria | `AC-1`, `AC-2` and so on. Each one names a start state, an action and a result that a person outside the code can observe. Include each failure that a user can cause or notice |
| Proof | for each criterion, how it is shown: a test, a runtime check or a measurement, with the number that decides |
| Non-goals | what a reader could expect and does not get |
| Must not change | the behavior, contract or data near the change that stays as it is |
| Open questions | each with a default. Ask them in one batch, as [spec-intake.md](spec-intake.md#resolve-each-question) says |

- Write what and why. Do not name classes, functions or library versions. They change in the next refactoring, and the spec is then wrong. A choice that is hard to undo goes into an [ADR](decision-records.md).
- Replace "fast", "robust", "handles errors" and "works correctly" with a number or an observation.
- Write the wrong behavior next to the right one where they are easy to confuse: "an expired code gets 410, not 404".

### Agree

1. The owner writes or approves the acceptance criteria. An agent can draft all of the spec, but one misunderstanding by one author then reaches the spec, the code and the tests.
2. Before the approval, give the spec to an agent that did not write it. Ask for contradictions, missing failures, and criteria that wrong code could still pass.
3. If nobody can answer and the work is easy to undo, take the defaults, mark them as assumptions and continue.

### Build

1. Divide the work into slices. Each slice ends with something that a user or caller can observe, and leaves `main` releasable.
2. Turn the criteria of a slice into checks first, and see them fail for the right reason.
3. Name the criterion in the test name or a comment, for example `AC-3`, so that a reader finds the proof.
4. If the code shows that a criterion is wrong, stop. Change the spec, show the difference to the owner, and continue after the approval. Never change a criterion silently to match the code.

### After The Merge

- The spec is a record of this change. Set its status to `shipped` and do not maintain it.
- What stays true belongs to its durable home in the same pull request: behavior in tests and the contract, use in the documents, reasons in an ADR, rules for agents in `AGENTS.md`.
- Current code and tests win over an old spec.

### Set Up A Project

Create these once. [adoption.md](adoption.md) lists the templates. An agent that starts with no history then finds the purpose, the rules and the proof.

| Path | Holds | Changes |
|---|---|---|
| `README.md` | purpose, assumptions, non-goals and the criteria of the first version, from [spec-intake.md](spec-intake.md) | with the product |
| `AGENTS.md` | the commands, invariants and routing that nobody can read from the code. No overview of the folders | when a rule becomes a check, or a new risk appears |
| `docs/PRODUCT.md`, `docs/DESIGN.md`, `docs/SECURITY.md` | how the product behaves for its users, the design rules, the threat model. Only the ones that the project needs | with the product |
| `decisions/` | [ADRs](decision-records.md) | one new file for each decision |
| `specs/` | one change spec for each larger change | never after `shipped` |
| `.agents/skills/verify/` and the driver | the [runtime proof](agent-verification.md#the-verify-skill) | with each user-visible feature |

Create the driver together with the first feature that a user can reach. It is cheap then, and each later change uses it.

### Tools

Use plain Markdown. Spec Kit, OpenSpec and Kiro create the same content with more files. Choose one only when several people review specs in it, and record the reason in an ADR. Two of them in one repository create two sources of truth.

## Verification And Proof

- A person who did not write the spec can say for each criterion whether a given build meets it.
- Each criterion has a check that failed without the change, or a line under "not verified".
- The diff contains nothing that no criterion asks for.
- The owner approved the current text of the criteria, or the pull request lists them as assumptions.

Reading key: `criteria-before-code`
