# Decisions

The rules for making and recording hard-to-reverse choices: what process a non-obvious decision goes through, and the default dependency and framework picks that keep agents from inventing new architecture each task.

This directory holds the decision process, the defaults, and the ADRs for changes to this handbook. A project keeps its own ADRs in **its own `decisions/` directory**.

## Contents

- [architecture-decision-records.md](../../platform/process/decision-records.md) - the ADR process and when a decision requires one before it merges. Use it whenever a change is non-obvious or hard to reverse.
- [framework-selection.md](framework-selection.md) - the default dependency and framework choices, and the bar a new package must clear. Use it before adding any third-party NuGet package.

## Handbook ADRs

| Record | Decision |
|---|---|
| [0001-current-stable-dotnet.md](0001-current-stable-dotnet.md) | use the current stable .NET release, not only LTS |
| [0002-release-tag-is-the-version.md](0002-release-tag-is-the-version.md) | the release tag is the only version, without MinVer |

## Recording A Decision

Project ADRs use [../templates/adr-template.md](../templates/adr-template.md). Copy it into the project's `decisions/` directory, fill in status, alternatives, and consequences, and follow the process in [architecture-decision-records.md](../../platform/process/decision-records.md).

## Where To Go Next

- Handbook overview: [../README.md](../README.md)
- Routing a decision-shaped change: [../AGENTS.md](../AGENTS.md) (## Change Routing)
- The ADR file to copy: [../templates/adr-template.md](../templates/adr-template.md)
