# Coding Handbook

This repository is a centralized engineering handbook for language- and stack-specific coding guidance.

## Start Here

- Humans: start with the README of the handbook matching your language or domain — `golang/README.md`, `csharp/README.md`, `python/README.md`, `typescript/README.md`, `rust/README.md`, `game-design/README.md`, or `godot/README.md`
- Agents: start with `AGENTS.md`
- Maintainers routing changes inside a handbook: use the Change Routing table in that handbook's `AGENTS.md` (`golang/AGENTS.md`, `csharp/AGENTS.md`, `python/AGENTS.md`, `typescript/AGENTS.md`, `rust/AGENTS.md`, `game-design/AGENTS.md`, `godot/AGENTS.md`)

## Current Handbooks

- `golang/` - production-oriented guidance for new Go services, workers, CLIs, and libraries
- `csharp/` - production-oriented guidance for new C#/.NET services, workers, CLIs, and libraries, developed and verified across Windows, Linux, and macOS
- `python/` - production-oriented guidance for Python 3.11+ services, workers, CLIs, and libraries
- `typescript/` - production-oriented guidance for new Node.js services, workers, CLIs, libraries, and React applications
- `rust/` - production-oriented guidance for new Rust services, workers, CLIs, and libraries, with compiler-enforced boundaries and compile-time checked SQL
- `game-design/` - engine-agnostic design guidance for new game projects: design pillars, core loops, one-page system docs, and playtest-proven design decisions
- `godot/` - production-oriented guidance for new Godot 4.x games and interactive tools, covering scene architecture, typed GDScript, data handling, and headless verification

All detailed guidance lives inside the language-specific handbook directories. The repo root stays intentionally thin so it can route cleanly as more handbooks are added later.

## Verify the handbook

Run `./verify` from a Linux checkout with Python 3.11+, Git, GNU Make and Bash. It uses the standard library so documentation checks can run before any package installation. It checks inline local Markdown paths and heading links, routing tables, directory indexes, gate commands, shared templates and formatter failure handling. It includes tracked and non-ignored new files. It does not fetch external links or judge design intent.

Run `./verify all` for the full reference suite, or select one row below. These commands install dependencies and contact package and advisory services. Use a disposable checkout if the reference packages already contain local builds. The TypeScript gate recreates each package's `node_modules`. The Go generation check regenerates tracked stubs and fails on a diff.

| Command | Prerequisites | Additional evidence |
|---|---|---|
| `./verify golang` | Go 1.26.x and a C compiler | Independent module gates, generation where configured, race tests and vulnerability analysis |
| `./verify python` | uv matching [the service pin](python/reference/exampleservice/pyproject.toml) | Import Linter must reject a Core import of the database adapter |
| `./verify csharp` | .NET 10 SDK and PowerShell 7 | The API must compile without Infrastructure and reject an endpoint using its concrete type |
| `./verify typescript` | Node from [.nvmrc](typescript/templates/.nvmrc) and npm | A valid inward import passes. Nested, aliased, dynamic, cyclic and ambient process examples must fail |
| `./verify rust` | rustup and a C compiler; `rust-toolchain.toml` in each package selects the version | Undeclared adapter imports, clock reads in the core crate, unused dependencies and a declared adapter dependency must each fail |

[CI](.github/workflows/verify.yml) runs the fast gate and each language independently. These checks cover the default package gates. Database integration, platform exports, playtests and manual reviews retain their separate evidence requirements.

When changing a rule, identify its owner and add a passing case and a failing case to the relevant suite. Keep [verification checks](checks/) and scaffolds synchronized. For changes that require judgment, identify the reviewer and evidence in the owning handbook. Follow the applicable contribution guide for changes to invariants.
