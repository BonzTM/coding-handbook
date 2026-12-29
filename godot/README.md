# Godot Project Handbook

One way to build Godot 4 games and interactive tools, with a complete project to copy. [pins.env](reference/examplegame/tools/pins.env) names the engine version.

## Start

| You want to | Go to |
|---|---|
| decide what the game is | the [game design handbook](../game-design/README.md) |
| create a project | [checklists/new-project.md](checklists/new-project.md) |
| change a project | [AGENTS.md](AGENTS.md#change-routing) finds the right page |
| give the handbook to an agent | point it to [AGENTS.md](AGENTS.md) |
| change the handbook | [CONTRIBUTING.md](CONTRIBUTING.md) |

[examplegame](reference/examplegame/README.md) is the reference. It is the smallest project that passes the gate, and each new project starts as a copy of it.

## Default Stack

| Concern | Default | Something else when |
|---|---|---|
| language | typed GDScript, standard editor | [C#](foundations/gdscript-vs-csharp.md) for heavy computation or a .NET library. It excludes the web |
| communication | calls down, signals up | [groups or an event bus](foundations/signals-and-decoupling.md) for many or unrelated receivers |
| tuning data | typed `Resource` files, generated from the balance workbook | a [Dictionary](foundations/resources-and-data.md#dictionary-or-object) in a measured hot path or without a schema |
| saves and settings | validated JSON | [`store_var`](systems/save-and-load.md#format) for a measured size problem |
| 3D physics | Jolt | an ADR |
| tests | GUT, headless | [gdUnit4](quality/testing.md#framework) with C# or tests from an IDE |
| format and lint | `gdformat`, `gdlint` | an ADR |
| interface | one project theme with type variations | a [separate theme](systems/ui-and-theming.md#theme) for a really different part |
| multiplayer | the server decides, over ENet with DTLS | [WebSocket](systems/multiplayer.md#transport) for the web, WebRTC for peer-to-peer |
| gate | `./verify.sh`, in GitHub Actions | another CI system runs the same script |

## Reading Paths

For a person who wants to learn the approach. Read the reference next to each page.

| Game | Pages |
|---|---|
| every game | [project-setup](foundations/project-setup.md), [scene-and-node-architecture](foundations/scene-and-node-architecture.md), [signals-and-decoupling](foundations/signals-and-decoupling.md), [gdscript-style-and-typing](foundations/gdscript-style-and-typing.md), [resources-and-data](foundations/resources-and-data.md), [input-handling](foundations/input-handling.md), [testing](quality/testing.md), [accessibility](systems/accessibility.md) |
| action with physics | [physics-and-movement](systems/physics-and-movement.md), [animation](systems/animation.md), [audio](systems/audio.md), [performance-and-profiling](operations/performance-and-profiling.md) |
| many screens, or a tool | [ui-and-theming](systems/ui-and-theming.md), [localization](systems/localization.md), [add-a-ui-screen](recipes/add-a-ui-screen.md) |
| progress and saves | [game-flow](systems/game-flow.md), [save-and-load](systems/save-and-load.md), [add-a-save-field](recipes/add-a-save-field.md) |
| multiplayer | [multiplayer](systems/multiplayer.md) |
| GDScript with C# | [gdscript-vs-csharp](foundations/gdscript-vs-csharp.md) first |
| before the release | [ci-and-release](operations/ci-and-release.md), [observability](operations/observability.md), [release](checklists/release.md) |

## Map

- `foundations/`: layout, [assets](foundations/asset-pipeline.md), scenes, signals, data, style, language, input
- `systems/`: interface, accessibility, audio, animation, game flow, physics, saves, translation, multiplayer
- `quality/`: [testing](quality/testing.md), [linting and formatting](quality/linting-and-formatting.md) and optional [gameplay harnesses](quality/gameplay-harness.md) for repeatable scenarios
- `operations/`: gate, export, release, logs, performance
- [recipes/](recipes/README.md), [checklists/](checklists/README.md), [decisions/](decisions/README.md), [templates/](templates/README.md): each has an index
- [glossary.md](glossary.md), [maintainer-reference.md](maintainer-reference.md)
- [../platform/](../platform/README.md): contracts and processes that all handbooks share
