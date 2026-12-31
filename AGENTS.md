# AGENTS.md - Coding Handbook Router

This root file is routing-only. It is not a second source of truth for any language handbook.

## Fast Path

1. Identify the language or domain: Go tasks read `golang/AGENTS.md`; C#/.NET tasks read `csharp/AGENTS.md`; Python tasks read `python/AGENTS.md`; TypeScript tasks read `typescript/AGENTS.md`; Rust tasks read `rust/AGENTS.md`; engine-agnostic game design tasks read `game-design/AGENTS.md`; Godot tasks read `godot/AGENTS.md`. If the task names no language or domain, ask or infer from the target repo before proceeding.
2. Use the Change Routing table in that handbook's `AGENTS.md` to route the change.
3. If the change crosses a process boundary (HTTP body, token, event, log, metric, port, deadline) or adds a second service, also route it through `platform/AGENTS.md`. That section owns every value that must be the same in all languages.
4. For a specification, the proof of a change, a branch, ADR, rollout, incident or handoff, use the pages in `platform/process/`. `platform/AGENTS.md` routes to them.
5. Read only the documents that your routing row names. Follow a further link only when you need it.
6. To write or change a handbook page, follow [CONTRIBUTING.md](CONTRIBUTING.md) and the contribution guide of that handbook. Run [the repository checks](README.md#verify-the-handbook) and the affected reference gates. Keep negative fixtures with the check they exercise.

## Current Handbooks

- `platform/` — shared contracts for all languages: `platform/README.md` for human onboarding, `platform/AGENTS.md` for routing, `platform/decisions/` for rationale. Covers HTTP, events, security, operations, and multi-service suites. If a language handbook disagrees with it on a shared value, `platform/` wins.
- `golang/` — full handbook: `golang/README.md` for human onboarding, `golang/AGENTS.md` for the fast-path contract, `golang/maintainer-reference.md` for slower-path architectural rationale.
- `csharp/` — full handbook: `csharp/README.md` for human onboarding, `csharp/AGENTS.md` for the fast-path contract, `csharp/maintainer-reference.md` for slower-path architectural rationale. Covers Windows, Linux, and macOS development; the verification gate is `pwsh ./verify.ps1` on all three.
- `python/` — full handbook: `python/README.md` for human onboarding, `python/AGENTS.md` for the fast-path contract, `python/maintainer-reference.md` for slower-path architectural rationale. Covers Python services, workers, CLIs, and libraries; the verification gate is `make verify`.
- `typescript/` — full handbook: `typescript/README.md` for human onboarding, `typescript/AGENTS.md` for the fast-path contract, `typescript/maintainer-reference.md` for slower-path architectural rationale. Covers Node.js services, workers, CLIs, libraries, and React applications; the verification gate is `npm run verify` per reference package.
- `rust/` — full handbook: `rust/README.md` for human onboarding, `rust/AGENTS.md` for the fast-path contract, `rust/maintainer-reference.md` for slower-path architectural rationale. Covers Rust HTTP services, gRPC services, workers, CLIs, and libraries; the verification gate is `make verify`.
- `game-design/` — full handbook: `game-design/README.md` for human onboarding, `game-design/AGENTS.md` for the fast-path contract, `game-design/maintainer-reference.md` for slower-path architectural rationale. Engine-agnostic game design: pillars, core loops, one-page system docs, and playtesting as the proof discipline.
- `godot/` — full handbook: `godot/README.md` for human onboarding, `godot/AGENTS.md` for the fast-path contract, `godot/maintainer-reference.md` for slower-path architectural rationale. Covers Godot with typed GDScript; the verification gate is `./verify.sh`.
