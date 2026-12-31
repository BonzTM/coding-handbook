# Coding Handbook

This repository is a centralized engineering handbook for language- and stack-specific coding guidance.

## Start Here

- Humans: start with the README of the handbook matching your language or domain — `golang/README.md`, `csharp/README.md`, `python/README.md`, `typescript/README.md`, `rust/README.md`, `game-design/README.md`, or `godot/README.md`
- Agents: start with `AGENTS.md`
- Writers of handbook pages: read [CONTRIBUTING.md](CONTRIBUTING.md) first. Pages are complete and short
- Maintainers routing changes inside a handbook: use the Change Routing table in that handbook's `AGENTS.md` (`golang/AGENTS.md`, `csharp/AGENTS.md`, `python/AGENTS.md`, `typescript/AGENTS.md`, `rust/AGENTS.md`, `game-design/AGENTS.md`, `godot/AGENTS.md`)

## Current Handbooks

- `platform/` - shared contracts that every language follows: errors, JSON, events, tokens, logs, metrics, deadlines, and how several services form one suite. [Point a project at this handbook](platform/README.md#point-a-project-at-this-handbook) from there
- `platform/process/` - one shared copy of the project processes: specification, [work with agents](platform/process/agent-verification.md), data handling, Git, decisions, operability, rollout, incidents and handoff
- `golang/` - production-oriented guidance for new Go services, workers, CLIs, and libraries
- `csharp/` - production-oriented guidance for new C#/.NET services, workers, CLIs, and libraries, developed and verified across Windows, Linux, and macOS
- `python/` - production-oriented guidance for Python services, workers, CLIs, and libraries
- `typescript/` - production-oriented guidance for new Node.js services, workers, CLIs, libraries, and React applications
- `rust/` - production-oriented guidance for new Rust services, workers, CLIs, and libraries, with compiler-enforced boundaries and compile-time checked SQL
- `game-design/` - engine-agnostic design guidance for new game projects: design pillars, core loops, one-page system docs, and playtest-proven design decisions
- `godot/` - production-oriented guidance for new Godot games and interactive tools, covering scene architecture, typed GDScript, data handling, and headless verification

Values that must match across languages live in `platform/`. All other guidance lives inside the language-specific handbook directories. The repo root stays intentionally thin so it can route cleanly as more handbooks are added later.

## Verify the handbook

Run `./verify` from a Linux checkout with Git, GNU Make, Bash and Python. The oldest supported Python is `target-version` in [checks/ruff.toml](checks/ruff.toml). This fast gate uses only the standard library, so it runs before any package installation. It includes tracked and non-ignored new files. It checks these contracts:

- local Markdown links, headings and handbook placeholders
- routing tables, directory indexes, and a root route for each handbook
- gate stages that run their tool and cannot hide a failure
- workflow actions pinned to a commit, with permissions, timeouts and concurrency groups
- template copies, shared dependency pins and platform fixture copies
- [one home for each version](platform/decisions/0002-current-stable-versions.md)
- the size of the pages that one routing row names, with the limit from [CONTRIBUTING.md](CONTRIBUTING.md)
- code that the references repeat, and copies of the [local identity provider](platform/local-identity/README.md)

It does not fetch external links or judge design intent. It lists every finding. `./verify <language>` still runs the stages of that language when the findings are only in other handbooks.

Run `./verify all` for the full reference suite, or select one row below. These commands install dependencies and contact package and advisory services. Use a disposable checkout if the reference packages already contain local builds. The TypeScript gate recreates each package's `node_modules`. The Go generation check regenerates tracked stubs and fails on a diff.

| Command | Prerequisites | Additional evidence |
|---|---|---|
| `./verify golang` | Go from [the service module](golang/reference/exampleservice/go.mod) and a C compiler | Independent module gates, generation where configured, race tests and vulnerability analysis |
| `./verify python` | uv from [the service pin](python/reference/exampleservice/pyproject.toml) | Import Linter must reject a Core import of the database adapter. Every YAML file must parse |
| `./verify csharp` | .NET SDK from [global.json](csharp/templates/global.json), and PowerShell | The API must compile without Infrastructure and reject an endpoint using its concrete type |
| `./verify typescript` | Node.js from [.nvmrc](typescript/templates/.nvmrc) and npm | A valid inward import passes. Nested, aliased, dynamic, cyclic and ambient process examples must fail |
| `./verify rust` | Rust from [rust-toolchain.toml](rust/templates/rust-toolchain.toml), which rustup installs, and a C compiler | Undeclared adapter imports, clock reads in the core crate, unused dependencies and a declared adapter dependency must each fail |
| `./verify godot` | Godot from [pins.env](godot/reference/examplegame/tools/pins.env) in `GODOT` or on `PATH`, its export templates, Git LFS and [gdtoolkit](godot/reference/examplegame/requirements-dev.txt) | Ten broken copies of the example must fail, and a missing Godot must stop the gate. A new project must pass and build its release files |

Each command then proves the templates. `golang`, `csharp` and `typescript` create a project of each shape with their generator ([new-project.go](golang/templates/new-project.go), [new-project.ps1](csharp/templates/new-project.ps1), [new-project.mjs](typescript/templates/new-project.mjs)) and run the gate of each one. `godot` creates one project. `python` and `typescript` install the templates over a copy of `exampleservice`, run the gate and compile the source templates.

Run `./verify <language> --integration` for the database suites only. They need Docker. The Go suite also needs `TEST_DATABASE_URL`, and the Rust suite needs `DATABASE_URL` and `NATS_URL`. [CI](.github/workflows/verify.yml) shows a working database.

Run `./verify <language> --repeat 20` to find tests that fail only sometimes. It runs the unit tests of each reference 20 times, three runs at once, and reports each test that failed at least once.

Packages, probes and new projects run at the same time, at most three together. Each log appears when its part ends. A failed package stops only the later parts of its own language.

CI runs the fast gate, each language and each integration suite. The job `required` passes only when all of them passed, so it is the one status to require. It also runs every week to find new advisories. Platform exports, playtests and manual reviews retain their separate evidence requirements.

When changing a rule, identify its owner and add a passing case and a failing case to the relevant suite. Keep [verification checks](checks/) and scaffolds synchronized. For changes that require judgment, identify the reviewer and evidence in the owning handbook. Follow the applicable contribution guide for changes to invariants.

## Keep versions current

[renovate.json](renovate.json) proposes one weekly pull request for each language, for GitHub Actions and for PostgreSQL. A repository owner must enable the Renovate app before it runs. A pull request that misses a copy of a version fails the fast gate.

## Add a language

1. Create the handbook folder with the same structure as an existing one. Give the new templates a Template Index with a destination for each file.
2. Add one entry to `LANGUAGES` in [checks/languages.py](checks/languages.py), and one to `HOMES` in [checks/versions.py](checks/versions.py).
3. Add its toolchain to [the setup action](.github/actions/setup/action.yml).
4. Add a group to [renovate.json](renovate.json).
5. Run `./verify`. It names each remaining list, route and workflow job that must include the language.
