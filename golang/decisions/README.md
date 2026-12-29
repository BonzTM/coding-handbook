# Decisions

How a project makes and records a choice that is hard to reverse, and the choices that this handbook made.

## Rules

- [architecture-decision-records.md](../../platform/process/decision-records.md): when a decision needs a record, and how to write it.
- [framework-selection.md](framework-selection.md): the default library for each concern, and the bar for a new one.

A project keeps its own records in its own `decisions/` directory. Start from the [template](../templates/adr-template.md). It does not repeat a record of this list.

## Handbook Records

| Record | Decision |
|---|---|
| [0001-separate-tools-module.md](0001-separate-tools-module.md) | development tools have their own `go.mod` |
| [0002-enforce-import-boundaries.md](0002-enforce-import-boundaries.md) | the linter rejects an import against the package map |
| [0003-openapi-document-with-contract-tests.md](0003-openapi-document-with-contract-tests.md) | the OpenAPI document is written by hand and tested |
| [0004-strict-json-v2.md](0004-strict-json-v2.md) | JSON uses `encoding/json/v2` |
| [0005-service-settings-from-the-environment.md](0005-service-settings-from-the-environment.md) | a service reads settings from environment variables only |

Choices that apply to every language are in the [platform records](../../platform/decisions/README.md).
