# Platform Standards

Shared, language-neutral contracts and processes for a suite of applications.

| Document | Owns |
|---|---|
| [http-contract.md](http-contract.md) | errors, JSON shape, identifiers, money, pagination, versioning, idempotency, headers |
| [events.md](events.md) | event envelope, naming, evolution, delivery, dead letters |
| [security.md](security.md) | authentication, token claims, roles, tenancy, service identity, audit |
| [operations.md](operations.md) | logs, metrics, traces, config names, ports, probes, deadlines, release evidence |
| [suite.md](suite.md) | repository layout, shared contracts, local stack, end-to-end tests, deploy order |
| [process/spec-intake.md](process/spec-intake.md) | questions to settle before code, with one default each |
| [process/change-spec.md](process/change-spec.md) | when a single change needs a spec, and its content, with a [template](templates/change-spec.md) |
| [process/agent-verification.md](process/agent-verification.md) | evidence for a change, the verify skill, review by an agent |
| [process/adoption.md](process/adoption.md) | how a new or existing project gets the spec and proof parts |
| `templates/` | the files that [adoption](process/adoption.md) copies into a project |
| [process/data-handling.md](process/data-handling.md) | data classes, redaction, retention, deletion, export, backups |
| [process/git-workflow.md](process/git-workflow.md) | branches, commits, pull requests, review, merge |
| [process/decision-records.md](process/decision-records.md) | when and how to write an ADR |
| [process/operability.md](process/operability.md) | service objectives, alerts, dashboards, runbooks |
| [process/rollout-readiness.md](process/rollout-readiness.md) | the gate before production traffic |
| [process/incident-response.md](process/incident-response.md) | what the responder does after a page |
| [process/handoff.md](process/handoff.md) | transfer of a project to a new owner |
| [local-identity/](local-identity/README.md) | an identity provider for local work, with a tested realm |
| [fixtures/](fixtures/README.md) | the examples that every reference tests against |
| [decisions/](decisions/README.md) | why these values were chosen |

Agents start at [AGENTS.md](AGENTS.md).

## Point A Project At This Handbook

1. Choose a tag or a full commit SHA. Do not follow `main`, because a rule can change under a running project.
2. Replace `<HANDBOOK_URL>` in the copied templates with `https://github.com/BonzTM/coding-handbook/blob/<ref>/<language>`.
3. Add this line to the project `AGENTS.md`: `Handbook: https://github.com/BonzTM/coding-handbook/blob/<ref>/AGENTS.md`.
4. To take newer rules, change `<ref>` in one pull request. Compare the two refs, then apply the template changes that affect the project.

An agent without a checkout can read the same files from `https://raw.githubusercontent.com/BonzTM/coding-handbook/<ref>/`.
