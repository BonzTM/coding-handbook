# 0002. Enforce Import Boundaries With depguard

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

The dependency direction is the central rule of the package map. Only a reviewer checked it. The linting page excluded `depguard` because each repository has its own rules. But every project of this handbook has the same map.

## Decision

We enable `depguard` in the shared configuration with one rule for each package of the map, and we prove each forbidden import with a probe.

A probe is a package `boundaryprobe` below the package that it tests. It has a build tag, so no build contains it. Nothing imports it, so probes in both directions cause no import cycle. `make boundary-check` fails when the number of findings is lower than the number of planted imports.

## Consequences

- **Good:** A forbidden import fails the gate with a message that names the rule.
- **Good:** The probes find a rule that matches nothing. Two earlier versions had that defect: one entry for the standard library did not match, and four edges of the map had no rule.
- **Bad:** A new or deleted package changes the map, a rule and the probes of the other packages.
- **Review when:** a project needs a different map often.

## Alternatives

- **Review only:** it misses the import that arrives in a large change.
- **A test that parses imports:** it is more code for the same result.
