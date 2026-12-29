# Platform Standards

Shared, language-neutral contracts for a suite of applications.

| Document | Owns |
|---|---|
| [http-contract.md](http-contract.md) | errors, JSON shape, identifiers, money, pagination, versioning, idempotency, headers |
| [events.md](events.md) | event envelope, naming, evolution, delivery, dead letters |
| [security.md](security.md) | authentication, token claims, roles, tenancy, service identity, audit |
| [operations.md](operations.md) | logs, metrics, traces, config names, ports, probes, deadlines, release evidence |
| [suite.md](suite.md) | repository layout, shared contracts, local stack, end-to-end tests, deploy order |
| [fixtures/](fixtures/README.md) | the examples that every reference tests against |
| [decisions/](decisions/README.md) | why these values were chosen |

Agents start at [AGENTS.md](AGENTS.md).

## Point A Project At This Handbook

1. Choose a tag or a full commit SHA. Do not follow `main`, because a rule can change under a running project.
2. Replace `<HANDBOOK_URL>` in the copied templates with `https://github.com/BonzTM/coding-handbook/blob/<ref>/<language>`.
3. Add this line to the project `AGENTS.md`: `Handbook: https://github.com/BonzTM/coding-handbook/blob/<ref>/AGENTS.md`.
4. To take newer rules, change `<ref>` in one pull request. Compare the two refs, then apply the template changes that affect the project.

An agent without a checkout can read the same files from `https://raw.githubusercontent.com/BonzTM/coding-handbook/<ref>/`.
