# Glossary

> Look up one term. You do not need to read the page.

| Term | Meaning | Rules |
|---|---|---|
| autoload | a script or scene that loads before the main scene and stays until the exit | [scene-and-node-architecture.md](foundations/scene-and-node-architecture.md#autoloads) |
| call down, signal up | a parent calls its children, and a child reports with signals. The name comes from the community, the pattern from the official guide | [signals-and-decoupling.md](foundations/signals-and-decoupling.md) |
| event bus | an autoload that contains only signals | [signals-and-decoupling.md](foundations/signals-and-decoupling.md#event-bus) |
| export preset | the export configuration of one platform, in `export_presets.cfg`. The command line uses its name | [ci-and-release.md](operations/ci-and-release.md#export-presets) |
| export template | the compiled engine for one platform. Its version must equal the editor. Each machine that exports needs it | [ci-and-release.md](operations/ci-and-release.md) |
| gate | `./verify.sh` | [ci-and-release.md](operations/ci-and-release.md) |
| group | a tag on nodes, to call many of them at once | [signals-and-decoupling.md](foundations/signals-and-decoupling.md#groups) |
| import cache | `.godot/`, which the editor can always create again | [project-setup.md](foundations/project-setup.md#version-control) |
| input action | a named input, such as `jump`, without its key | [input-handling.md](foundations/input-handling.md) |
| PCK | the `.pck` archive next to the exported program, with the content of the game. Its paths are case-sensitive. A ZIP is the choice when players should read or change the content | [ci-and-release.md](operations/ci-and-release.md) |
| physics tick | the fixed step in which `_physics_process()` runs | [physics-and-movement.md](systems/physics-and-movement.md) |
| probe | a broken copy of the reference that proves that the gate notices it | [CONTRIBUTING.md](CONTRIBUTING.md) |
| Resource | a typed data file, `.tres`, that ships with the game | [resources-and-data.md](foundations/resources-and-data.md) |
| scene | a saved tree of nodes, `.tscn`. The unit of reuse and review | [scene-and-node-architecture.md](foundations/scene-and-node-architecture.md) |
| signal contract | the name, typed parameters, sender and receivers of a signal that crosses a scene boundary | [add-a-signal-contract.md](recipes/add-a-signal-contract.md) |
| type variation | a named style in the project theme, such as `DangerButton` | [ui-and-theming.md](systems/ui-and-theming.md#theme) |
| workbook | the spreadsheet with every tuning number, exported to `design/balance/` | [balance-spreadsheet-spec.md](../game-design/templates/balance-spreadsheet-spec.md) |
