# Godot Project Handbook

This handbook is the default engineering contract for new Godot 4.x repositories. It is not a Godot tutorial. It exists to make games and interactive tools converge on the same project layout, scene architecture, scripting discipline, data handling, and proof of correctness. The engine version has one home, [pins.env](reference/examplegame/tools/pins.env).

## Start Here

- Humans: read this file, then follow the reading path for your project shape.
- Agents: read [AGENTS.md](AGENTS.md) first (it includes the change-routing table), then the relevant topical docs and recipes.
- Default assumptions unless a repo says otherwise:
  - current stable Godot, standard (non-.NET) editor build, pinned in `tools/pins.env`
  - GDScript with static typing enforced via the `UNTYPED_DECLARATION` warning
  - `snake_case` file and folder names; PascalCase node names (`docs.godotengine.org/en/stable/tutorials/best_practices/project_organization.html`)
  - self-contained scenes; children signal up, parents call down
  - `.godot/` and `*.translation` gitignored; Git LFS for binary assets, configured before the first asset commit
  - `./verify.sh` as the only gate, locally and in CI

## Reading Paths

| If you are building... | Read in this order |
|---|---|
| 2D or 3D single-player game | [foundations/project-setup.md](foundations/project-setup.md) -> [foundations/scene-and-node-architecture.md](foundations/scene-and-node-architecture.md) -> [foundations/signals-and-decoupling.md](foundations/signals-and-decoupling.md) -> [foundations/gdscript-style-and-typing.md](foundations/gdscript-style-and-typing.md) -> [foundations/resources-and-data.md](foundations/resources-and-data.md) -> [foundations/input-handling.md](foundations/input-handling.md) -> [quality/testing.md](quality/testing.md) -> [recipes/add-a-scene.md](recipes/add-a-scene.md) |
| Physics-driven action game | the single-player path above, inserting [systems/physics-and-movement.md](systems/physics-and-movement.md) after [foundations/input-handling.md](foundations/input-handling.md), then [operations/performance-and-profiling.md](operations/performance-and-profiling.md) and [systems/audio.md](systems/audio.md) |
| UI-heavy game or tool | [foundations/project-setup.md](foundations/project-setup.md) -> [foundations/scene-and-node-architecture.md](foundations/scene-and-node-architecture.md) -> [systems/ui-and-theming.md](systems/ui-and-theming.md) -> [foundations/input-handling.md](foundations/input-handling.md) -> [systems/localization.md](systems/localization.md) -> [recipes/add-a-ui-screen.md](recipes/add-a-ui-screen.md) |
| Game with saves and progression | the single-player path above, then [systems/save-and-load.md](systems/save-and-load.md) -> [recipes/add-a-save-field.md](recipes/add-a-save-field.md) |
| Multiplayer game | the single-player path above, then [systems/multiplayer.md](systems/multiplayer.md) -> [foundations/resources-and-data.md](foundations/resources-and-data.md) -> [operations/ci-and-release.md](operations/ci-and-release.md) |
| Mixed GDScript and C# project | [foundations/gdscript-vs-csharp.md](foundations/gdscript-vs-csharp.md) first — it decides whether C# is justified and owns the interop rules — then the path matching your game shape |

Every shape starts from [examplegame](reference/examplegame/README.md) through [new-project.md](checklists/new-project.md). Every shape also follows [systems/accessibility.md](systems/accessibility.md), [operations/ci-and-release.md](operations/ci-and-release.md) and [operations/observability.md](operations/observability.md).

## Non-Negotiables

The [repo-wide invariants](AGENTS.md#repo-wide-invariants) apply to every project. An exception needs an ADR.

## Default Stack

| Concern | Default | Reach for something else when |
|---|---|---|
| Scripting language | typed GDScript | compute-heavy systems or .NET library needs justify C# per [foundations/gdscript-vs-csharp.md](foundations/gdscript-vs-csharp.md); C# rules out web export |
| Cross-node communication | direct calls down, signals up | one-to-many broadcast justifies groups; cross-system decoupling justifies a signal-contract event bus per [foundations/signals-and-decoupling.md](foundations/signals-and-decoupling.md) |
| Tuning data | typed `Resource` files that a script generates from the balance workbook | hot-path or schemaless data where Dictionary speed measurably matters |
| Saves and user settings | JSON with validation on load | binary `store_var` when file size dominates; never resource or `ConfigFile` files for user-writable data |
| Testing | GUT, run headless in CI | C# tests or IDE test-adapter integration justify gdUnit4 |
| Lint and format | `gdlint` + `gdformat` from gdtoolkit | almost never; editor-side plugins supplement, not replace, the CI gate |
| UI consistency | one project-wide `Theme` resource plus type variations | branch-level themes for distinct sections; local overrides only for one-off tweaks |
| Multiplayer transport | high-level `MultiplayerAPI` over `ENetMultiplayerPeer` | web targets need `WebSocketMultiplayerPeer`; P2P needs WebRTC |
| CI | GitHub Actions runs `./verify.sh`, per [templates/github-workflows-ci.yml](templates/github-workflows-ci.yml) | a different CI system runs the same script |

## Handbook Map

- [AGENTS.md](AGENTS.md) - fast-path contract and change routing for autonomous agents and reviewers
- [maintainer-reference.md](maintainer-reference.md) - architecture, rationale, and deeper guidance
- `foundations/` - [project setup](foundations/project-setup.md), [asset pipeline](foundations/asset-pipeline.md), [scene and node architecture](foundations/scene-and-node-architecture.md), [signals and decoupling](foundations/signals-and-decoupling.md), [resources and data](foundations/resources-and-data.md), [GDScript style and typing](foundations/gdscript-style-and-typing.md), [GDScript vs C#](foundations/gdscript-vs-csharp.md), and [input handling](foundations/input-handling.md)
- `quality/` - [testing](quality/testing.md), [linting and formatting](quality/linting-and-formatting.md) and optional [gameplay harnesses](quality/gameplay-harness.md) for repeatable scenarios
- `systems/` - gameplay-facing subsystems: [UI and theming](systems/ui-and-theming.md), [audio](systems/audio.md), [animation](systems/animation.md), [game flow](systems/game-flow.md), [physics and movement](systems/physics-and-movement.md), [save and load](systems/save-and-load.md), [localization](systems/localization.md), and [multiplayer](systems/multiplayer.md)
- `operations/` - [ci-and-release.md](operations/ci-and-release.md), [observability.md](operations/observability.md) and [performance-and-profiling.md](operations/performance-and-profiling.md)
- `decisions/` ([README.md](decisions/README.md)) - [architecture decision records](decisions/architecture-decision-records.md); ADRs gate autoloads, C# adoption, and new addons
- `checklists/` ([README.md](checklists/README.md)) and `recipes/` ([README.md](recipes/README.md)) - executable startup and implementation guidance, including [new-project.md](checklists/new-project.md), [pr-review.md](checklists/pr-review.md), [release.md](checklists/release.md), and [handoff.md](checklists/handoff.md)
- `templates/` ([README.md](templates/README.md)) - workflows and project documents that the example does not contain
- `reference/` - [examplegame](reference/examplegame/README.md), the smallest project that passes the gate
- Team process (human-facing; not read during app builds): [onboarding-and-handoff.md](onboarding-and-handoff.md) for ownership transfer, [glossary.md](glossary.md) as a term lookup, and [CONTRIBUTING.md](CONTRIBUTING.md) for changing the handbook itself

## What This Handbook Optimizes For

- code that still looks obvious six months later
- boundaries that make testing and refactoring cheaper
- runtime behavior that is safe under load and easy to debug
- defaults that keep agents from inventing new architecture every task
- minimal dependency surface unless there is a clear return on complexity

## Where To Go Next

- New repo bootstrap: [checklists/new-project.md](checklists/new-project.md)
- Active agent work: [AGENTS.md](AGENTS.md)
- Routing a change quickly: [AGENTS.md](AGENTS.md) (## Change Routing)
- Deciding GDScript vs C#: [foundations/gdscript-vs-csharp.md](foundations/gdscript-vs-csharp.md)
- Recording an architecture decision: [decisions/architecture-decision-records.md](decisions/architecture-decision-records.md)
- Taking over or handing off a project: [onboarding-and-handoff.md](onboarding-and-handoff.md)
- Setting up headless CI export: [recipes/set-up-ci-export.md](recipes/set-up-ci-export.md)
- Implementing a specific change step by step: [recipes/README.md](recipes/README.md)
- Looking up a handbook term: [glossary.md](glossary.md)
- Changing the handbook itself: [CONTRIBUTING.md](CONTRIBUTING.md)
