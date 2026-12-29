# 0001. JSON for user settings

## Status

Accepted, 2026-12-29.

## Context

The handbook stored settings in `ConfigFile` and described it as a safe format. It is not safe. A `settings.cfg` with an `Object(...)` value that held a script ran that script during `ConfigFile.load()`, on Godot 4.7.1 and 4.8. The game never read the value. [untrusted_file_evidence.gd](../reference/untrusted_file_evidence.gd) repeats this check on each engine version. "Store only primitives" limits what the game writes. It does not limit what is in the file.

## Decision

Settings are JSON. The save service reads and writes them with the same verified write as a save. Each field is validated, and an invalid field falls back to its default. `ConfigFile` may load only `res://` files.

## Consequences

- `ConfigFile.load()` on `user://`, a download or a mod is a security finding, like `ResourceLoader.load()`.
- An existing game reads its old `settings.cfg` once with its own line parser, writes `settings.json`, and never calls `ConfigFile.load()` on it. If that is too much work, reset the settings to the defaults.

## Alternatives Considered

- **Keep `ConfigFile` and scan the text for `Object(`.** Rejected. A denylist must follow every change of the Variant text format.
- **`ConfigFile.load_encrypted_pass()`.** Rejected. The password ships with the game.
