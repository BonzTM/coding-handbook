# 0002. Enforce Import Boundaries With depguard

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

The dependency direction is the central rule of the package map. Only a reviewer checked it. The linting page excluded `depguard` because each repository has its own rules. But every project of this handbook has the same map.

## Decision

We enable `depguard` in the shared configuration with rules for `internal/core` and for the database driver, and we prove the rule with a file that breaks it.

`internal/core/boundary_probe.go` has a build tag, so no build contains it. `make boundary-check` lints it and fails when there is no finding.

## Consequences

- **Good:** A forbidden import fails the gate with a message that names the rule.
- **Good:** The probe finds a rule that matches nothing. The first version of our own rule had that defect.
- **Bad:** A project with another map must change the rules.
- **Review when:** a project needs a different map often.

## Alternatives

- **Review only:** it misses the import that arrives in a large change.
- **A test that parses imports:** it is more code for the same result.
