# Decisions

This directory records binding architecture and dependency decisions for TypeScript projects.

## Contents

- [architecture-decision-records.md](architecture-decision-records.md) defines when and how to record an ADR.
- [framework-selection.md](framework-selection.md) defines the default stack, alternatives, and approval questions.
- [0001-vitest-test-runner.md](0001-vitest-test-runner.md) records why Vitest replaced Jest.
- [0002-typescript-7-side-by-side.md](0002-typescript-7-side-by-side.md) records why two compilers are installed, and when to remove one.
- [0003-jose-access-tokens.md](0003-jose-access-tokens.md) records how services verify access tokens.

## Recording A Decision

Use [templates/adr-template.md](../templates/adr-template.md). Record the decision before implementing a hard-to-reverse change, number it monotonically, and link superseded records rather than rewriting history.

## Where To Go Next

- Change routing: [../AGENTS.md](../AGENTS.md)
- Dependency upgrades: [../recipes/bump-dependency.md](../recipes/bump-dependency.md)
- Security review: [../checklists/security-review.md](../checklists/security-review.md)
