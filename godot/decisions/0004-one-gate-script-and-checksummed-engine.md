# 0004. One gate script and a checksummed engine

## Status

Accepted, 2026-12-29.

## Context

The documented gate was a list of commands that nobody had run. It passed a build with no textures, a test that hit a runtime error, and an untyped script. Godot and GUT exit 0 after most failures.

## Decision

- [examplegame](../reference/examplegame/README.md) owns the gate as `verify.sh`. Projects copy it. CI runs only that file.
- The script treats an `ERROR:` line as a failure, loads every script, and starts the exported game.
- `tools/pins.env` is the home of the engine and GUT versions and of the SHA-512 of each Godot download. `tools/install_godot.sh` replaces a third-party setup action that does not check a checksum.
- [probe_gate.sh](../reference/probe_gate.sh) must show that the gate rejects each known kind of broken project.

## Consequences

- The gate needs Linux or macOS. On Windows, use WSL. The export of the Linux build starts only on Linux.
- The engine pin moves by hand, together with GUT.

## Alternatives Considered

- **Commands in the workflow file.** Rejected. They cannot run locally, so nobody notices when they stop working.
