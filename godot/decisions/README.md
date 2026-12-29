# Decisions

[decision-records.md](../../platform/process/decision-records.md) says when a decision needs a record and how to write one. This page adds what is specific to Godot.

A game keeps its engineering records in its own `decisions/` directory, and its design records in `design/decisions/`. Start from the [template](../templates/adr-template.md). Record only the difference from this handbook, and link to the page that owns the default.

## When A Game Needs A Record

| Decision | The record also contains |
|---|---|
| `0001`, the baseline | engine version, renderer, languages, addons, platforms, test framework. For each: the default, or the difference with its reason |
| minor version of the engine | what the upgrade page changes for this game, and the result of [Move The Engine Pin](../operations/ci-and-release.md#move-the-engine-pin) |
| addon | how well it is maintained, the Godot version that it supports, what it replaces, and how to remove it when nobody maintains it |
| C#, or a system that moves between the languages | the answers to the [four questions](../foundations/gdscript-vs-csharp.md#questions-for-the-adr) |
| multiplayer | the transport, and who has authority |
| save format | why it differs from [save-and-load.md](../systems/save-and-load.md) |
| autoload that keeps state between scenes | why the [alternatives](../foundations/scene-and-node-architecture.md#autoloads) do not work |
| another physics engine or tick rate, object pool, your own replication, unsigned platform, build with debug symbols | the measurement or the reason that the owning page asks for |

## Handbook Records

| Record | Decision |
|---|---|
| [0001-json-for-user-settings.md](0001-json-for-user-settings.md) | settings are JSON, and `ConfigFile` loads only from `res://` |
| [0002-every-save-field-bumps-the-version.md](0002-every-save-field-bumps-the-version.md) | each new save field raises the version |
| [0003-balance-workbook-generates-resources.md](0003-balance-workbook-generates-resources.md) | the workbook owns tuning numbers and generates `.tres` files |
| [0004-one-gate-script-and-checksummed-engine.md](0004-one-gate-script-and-checksummed-engine.md) | `verify.sh` is the gate, and engine downloads are checked |
| [0005-unsafe-property-access-is-an-error.md](0005-unsafe-property-access-is-an-error.md) | a wrong property or signal name on a typed node does not compile |

Choices that apply to every handbook are in the [platform records](../../platform/decisions/README.md).
