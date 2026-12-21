# AGENTS.md - Coding Handbook Router

This root file is routing-only. It is not a second source of truth for any language handbook.

## Fast Path

1. Identify the language or domain: Go tasks read `golang/AGENTS.md`; C#/.NET tasks read `csharp/AGENTS.md`; Python tasks read `python/AGENTS.md`; TypeScript tasks read `typescript/AGENTS.md`; engine-agnostic game design tasks read `game-design/AGENTS.md`; Godot tasks read `godot/AGENTS.md`; agent-driven reverse engineering of shipped software reads `reverse-engineering/AGENTS.md`. If the task names no language or domain, ask or infer from the target repo before proceeding.
2. Use the Change Routing table in that handbook's `AGENTS.md` to route the change.
3. Read the relevant topical docs under that handbook before editing or answering.
4. For handbook maintenance, follow the domain contribution guide. Run [the repository checks](README.md#verify-the-handbook) and the affected reference gates. Keep negative fixtures with the check they exercise.

## Current Handbooks

- `golang/` — full handbook: `golang/README.md` for human onboarding, `golang/AGENTS.md` for the fast-path contract, `golang/maintainer-reference.md` for slower-path architectural rationale.
- `csharp/` — full handbook: `csharp/README.md` for human onboarding, `csharp/AGENTS.md` for the fast-path contract, `csharp/maintainer-reference.md` for slower-path architectural rationale. Covers Windows, Linux, and macOS development; the verification gate is `pwsh ./verify.ps1` on all three.
- `python/` — full handbook: `python/README.md` for human onboarding, `python/AGENTS.md` for the fast-path contract, `python/maintainer-reference.md` for slower-path architectural rationale. Covers Python 3.11+ services, workers, CLIs, and libraries; the verification gate is `make verify`.
- `typescript/` — full handbook: `typescript/README.md` for human onboarding, `typescript/AGENTS.md` for the fast-path contract, `typescript/maintainer-reference.md` for slower-path architectural rationale. Covers Node.js 24 services, workers, CLIs, libraries, and React applications; the verification gate is `npm run verify` per reference package.
- `game-design/` — full handbook: `game-design/README.md` for human onboarding, `game-design/AGENTS.md` for the fast-path contract, `game-design/maintainer-reference.md` for slower-path architectural rationale. Engine-agnostic game design: pillars, core loops, one-page system docs, and playtesting as the proof discipline.
- `godot/` — full handbook: `godot/README.md` for human onboarding, `godot/AGENTS.md` for the fast-path contract, `godot/maintainer-reference.md` for slower-path architectural rationale. Covers Godot 4.x with typed GDScript; the verification gate is `gdformat --check`, `gdlint`, headless tests, and a `godot --headless --export-release` export smoke.
- `reverse-engineering/` — full handbook: `reverse-engineering/README.md` for human onboarding, `reverse-engineering/AGENTS.md` for the fast-path contract, `reverse-engineering/maintainer-reference.md` for slower-path rationale. Covers agent-driven reverse engineering of shipped software with REA as the evidence layer: a target-neutral core (`foundations/`, `techniques/`, `operations/`) plus domain and platform sections (`domains/games/`, `platforms/linux-proton/`), with UE5 online games on Linux/Proton as the worked example; the verification bar is evidence-backed findings plus the runtime-session gate.
