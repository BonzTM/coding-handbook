# 0002. Every save field bumps the version

## Status

Accepted, 2026-12-29.

## Context

[save-and-load.md](../systems/save-and-load.md) said that a new field keeps the version. [add-a-save-field.md](../recipes/add-a-save-field.md) said that it raises the version. Two agents could follow the handbook and write incompatible saves.

## Decision

Every change to the saved shape, including a new field, raises `VERSION` by one and adds one migration step and one fixture.

## Consequences

- An older build sees a newer version and refuses the file. With an unchanged version it would load the save, drop the field that it does not know, and write the loss back.
- Each field costs one short function and one fixture file.

## Alternatives Considered

- **Additive fields keep the version.** Rejected because of the silent loss above.
