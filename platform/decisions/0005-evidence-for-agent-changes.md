# 0005. Evidence for changes that agents write

- Status: accepted
- Date: 2026-12-31

## Context

Agents write most of the code in the projects that use this handbook. The gates of the language handbooks prove the code. They do not start the program, and no page says when a single change needs a specification.

Evidence, with its limits:

| Finding | Source | Limit |
|---|---|---|
| Of 900 attempts, 400 passed the tests and 172 could be merged. A workflow file with a read-only reviewer raised the mergeable share from 23% to 49%. An instruction file alone did not raise both quality and honesty of the report | [MergeReady-Bench](https://arxiv.org/abs/2612.02506) | preprint. The improvement is from seven tasks in one repository, and the judge is a model |
| About a third of the output tokens of agents went to checks in October 2026 | [Anthropic Institute](https://www.anthropic.com/institute/scaling-agents) | internal figures of a vendor |
| "Most of my token usage goes to verification". She quotes a colleague's 70% | Lauren Tan in a talk of November 2026, from [published notes with quotes](https://moderncreator.app/2026-11-14-ai-engineer-all-code-is-slop-except-mine) | self-reported by single engineers |
| 69% direct verification in one week of one developer. A proof check by another model flagged about 45% of the runs | [Ryan McCue](https://ryanmccue.ca/writing/most-of-my-tokens-go-to-verification/) | one person, own categories |
| Validation took 16.6% of the rounds and 20.3% of the cost of agents that fix issues | [token study](https://arxiv.org/abs/2604.22750) | benchmark tasks, not daily work |
| Specs helped on medium and large tickets, and not on small ones or bug fixes | [Uvik benchmark](https://uvik.net/blog/spec-driven-development-benchmark/) | a vendor. The total gain is about as large as its noise |
| 75% of the specs with implementation detail name classes, functions or versions, which decay. People should write or approve the acceptance criteria | [Agarwal et al.](https://arxiv.org/abs/2608.25202) | interviews and repositories. It shows no cause |
| Context files did not change the success rate significantly, and raised the cost by about 20% | [Gloaguen et al.](https://arxiv.org/abs/2602.11988) | Python issues only |

Andrej Karpathy asks for a detailed spec that is "maybe basically the docs", and [does not fully like](https://karpathy.bearblog.dev/sequoia-ascent-2026/) plan mode as a concept. Boris Cherny [says](https://x.com/bcherny/status/2064034799711588805) that newer models do not need a planning step, and keeps the advice to give the agent a way to check its work. Both fit a short spec of results with strong checks. Neither supports a long plan of steps.

## Decision

- [change-spec.md](../process/change-spec.md) defines when a change needs a spec, and what is in it. The owner approves the acceptance criteria.
- [agent-verification.md](../process/agent-verification.md) defines the evidence for a change. A project that runs has a verify skill with a driver.
- A check in CI fails a pull request without a complete proof section, and without the reading keys of both pages from a commit on `main`.
- No rule sets a share of tokens for verification.

## Alternatives

- **Adopt Spec Kit, OpenSpec or Kiro for all projects.** Rejected. The benefit seems to come from complete criteria and not from the tool, and each one adds files that decay.
- **A spec for every change.** Rejected. The benchmark shows no gain for small changes.
- **Only more tests.** Rejected. The tests of a change share the misunderstanding of their author.
- **A tool that audits and creates the parts.** Rejected. It sees that a file exists and not that it is good, and it is one more program to maintain. Templates are enough.
- **Trust that an agent reads the linked pages.** Rejected. A link is easy to skip, and a local checkout can be on an old branch.
- **More rules in `AGENTS.md`.** Rejected as the main measure. The studies show cost and little effect. A check that can fail replaces a rule.

## Consequences

- A project needs work once to write its driver, and each run costs time and tokens.
- A pull request has an evidence table. A person can decide without reading each line, but must read the list of what is not verified.
- The figures are young. Look at this record again when a controlled study of verification or specs appears, or after 2027-06-30.
