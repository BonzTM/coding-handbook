# Save And Load

The persistence contract: which format a save file uses, how its schema is versioned and migrated, and how writes stay atomic and loads survive corruption. Guidance targets the current Godot 4.x stable line (`docs.godotengine.org/en/stable`).

## Default Approach

A save file is a wire contract with your own past releases, and it lives on a disk you do not control. Treat it accordingly: declare the shape explicitly, version it from the first release, write it atomically, and treat every byte read back as untrusted input.

- All saves and settings live under `user://` — the per-user, per-project writable directory (`docs.godotengine.org/en/stable/tutorials/io/data_paths.html`). Never write into `res://`; it is read-only in exported builds.
- One save service owns all persistence I/O. It is an autoload registered via [../recipes/add-an-autoload.md](../recipes/add-an-autoload.md) — a wide-scope system that owns its data, the legitimate autoload case per [../foundations/signals-and-decoupling.md](../foundations/signals-and-decoupling.md). Gameplay code hands it typed state and receives typed state; no scene script opens a `FileAccess` to a save path directly.
- Game state and user settings are JSON with a top-level `version`. Binary `store_var` is the measured exception. See [Save Format Selection](#save-format-selection).
- [examplegame](../reference/examplegame/README.md) implements this contract in `persistence/` and `autoload/save_service.gd`. Copy those files. Change the fields, not the write and recovery logic.
- Adding or changing a persisted field goes through [../recipes/add-a-save-field.md](../recipes/add-a-save-field.md); it is a schema change, not a code tweak.

## Save Format Selection

The official saving-games doc offers three mechanisms (`docs.godotengine.org/en/stable/tutorials/io/saving_games.html`). Each has one job:

| Format | Use for | Never for |
|---|---|---|
| JSON (`JSON.stringify` / `JSON.parse`) | Saves and user settings: progress, inventory, volume, key bindings | Raw engine types without explicit encoding |
| `ConfigFile` | Read-only configuration inside `res://` | Any user-writable file: loading it can run a script |
| `FileAccess.store_var` / `get_var` | Large binary payloads where profiling shows JSON cost matters | Anything with `full_objects` / `allow_objects` enabled |
| Custom `Resource` (`.tres`) via `ResourceLoader` | Shipped, read-only design data inside `res://` | Any user-writable file — see [Never Load Untrusted Resources](#never-load-untrusted-resources) |

- **JSON is the default** because it is human-readable, diffable in a bug report, and forces an explicit schema. Its known limit: JSON cannot round-trip Godot types — the docs call out that saving `Vector2`, `Color`, and friends requires you to encode and decode them yourself (`docs.godotengine.org/en/stable/tutorials/io/saving_games.html`). Encode them as explicit fields (`{"x": ..., "y": ...}`) in the save service; never rely on `var_to_str` stringification leaking into the schema.
- **`ConfigFile` is not a user-file format.** Its values are Variants, and an `Object(...)` value runs a script during `load()`. Writing only primitives does not change what an edited file contains. See [0001](../decisions/0001-json-for-user-settings.md).
- **Binary `store_var` is an optimization, not a default.** Reach for it only when a profiled save is too large or too slow as JSON, and record the decision in an ADR ([../decisions/architecture-decision-records.md](../decisions/architecture-decision-records.md)). Always leave `full_objects` (write) and `allow_objects` (read) at their default `false` (`docs.godotengine.org/en/stable/classes/class_fileaccess.html`).
- Settings and game state never share a file. A corrupted save must not take the player's key bindings with it, and a settings reset must not touch progress.
- In a save, one invalid field rejects the file, and the backup loads. In settings, an invalid field falls back to its default, so one bad value does not reset the rest.

## Schema Versioning And Migration

- Every save file carries a top-level integer `version`, written on every save and read before anything else on load. A file without a version field is version-unknown and is treated as corrupt, not guessed at.
- Every change to the saved shape, including a new field, raises the version by one and ships with a migration. See [0002](../decisions/0002-every-save-field-bumps-the-version.md).
- Migrations are a ladder of pure, stepwise functions — `_migrate_1_to_2(data)`, `_migrate_2_to_3(data)` — each taking and returning a `Dictionary`. Load runs them in order from the file's version up to the current one; the loop is bounded by the version distance. No migration reads files, touches the scene tree, or skips a step.
- A version **newer** than the running build refuses to load. The save call also refuses to replace that file. Tell the player to update the game.
- After migration, validate: required keys present, types correct, values in range, enum-like strings in the allowed set. JSON numbers arrive as `float`; accept a whole number and convert it. Validation failure is a load failure and falls through to the backup, exactly like a parse failure.
- Loading does not write. The next save stores the migrated state, and the pre-migration file becomes the backup.
- Keep one committed fixture save file per historical version under `test/`; they are the proof the ladder still works (see [Verification And Proof](#verification-and-proof)).

## Never Load Untrusted Resources

The rule is owned by [../foundations/resources-and-data.md](../foundations/resources-and-data.md): custom `Resource`s are for shipped, read-only data. This section is its application to persistence, where the file being loaded is user-writable by definition.

- `.tres`, `.tscn`, `.res`, `.scn` and `ConfigFile` files can carry a script, and loading the file runs it. The evidence is in [0001](../decisions/0001-json-for-user-settings.md) and [resources-and-data.md](../foundations/resources-and-data.md#untrusted-resource-files).
- Therefore: never call `ResourceLoader.load()`, `load()`, `preload()` or `ConfigFile.load()` on any path under `user://`, any cloud-synced save, any mod or UGC file, or anything another player produced. A "save my custom Resource with `ResourceSaver`" tutorial pattern is forbidden here regardless of how convenient the inspector round-trip is.
- The same rule covers Variant deserialization. The `FileAccess.get_var` docs warn: "Deserialized objects can contain code which gets executed. Do not use this option if the serialized object comes from untrusted sources to avoid potential security threats such as remote code execution" (`docs.godotengine.org/en/stable/classes/class_fileaccess.html`). `get_var(true)`, `bytes_to_var_with_objects`, and `str_to_var` on object-bearing strings are all the same door.
- The community mitigation — a scanning loader addon (`github.com/derkork/godot-safe-resource-loader`) — is a defense-in-depth option for a project that genuinely must load resource-format UGC, not an alternative to this rule. Adopting it is an addon decision under [../foundations/project-setup.md](../foundations/project-setup.md) and requires an ADR.

## Atomic Writes And Corruption Recovery

A failed write must not destroy the previous good save. [json_file.gd](../reference/examplegame/persistence/json_file.gd) does this:

1. Serialize to a string. Write it to a temporary file next to the save.
2. Read the temporary file back and compare it with the string. If it differs, delete it and return an error.
3. Rename the current save to `.bak`.
4. Rename the temporary file to the save path. This is the commit point.

> **Warning:** return values alone do not detect a full disk. For a small file, `store_string()` returned `true` and `get_error()` returned `OK`, and the file was empty. The write fails later, when the buffer drains. Do not remove the read-back.

- Report every error to the caller. The caller tells the player.
- `flush()` passes the buffer to the operating system. It does not force the bytes to the device, so a power loss can still damage the newest file. The backup covers that case.
- Load in this order: main file, backup, new state. Tell the player when the backup or a new state was used.
- Before the next save, rename an unreadable main file to `.corrupt`. Otherwise the next save moves it over the good backup.
- The load path treats failure as an expected input, not an exception: unreadable file, JSON parse error, missing `version`, and validation failure all take the same fallback ladder without crashing.
- Autosave frequency is bounded and off the critical path — saving every frame or in `_process()` is an I/O storm; save on meaningful boundaries (checkpoint, scene exit, quit) through the one save service.

## Common Mistakes And Forbidden Patterns

- Calling `ResourceLoader.load()` or `ConfigFile.load()` on anything under `user://`, a mod folder, or downloaded content — that file can carry an embedded script and loading it runs the script.
- Using `store_var(value, true)` or `get_var(true)` on user-writable data; `full_objects` deserialization is code execution per the `FileAccess` docs.
- Writing directly over the live save file — a crash mid-write corrupts the only copy.
- Renaming the temporary file without reading it back — on a full disk this replaces a good save with an empty one and reports success.
- Shipping a save schema with no `version` field, then shape-sniffing old files forever.
- Passing `Vector2`/`Color`/`Transform` values through `JSON.stringify` and expecting them back — JSON cannot round-trip them; encode explicitly.
- Ignoring the `null` return of `FileAccess.open()` or the `Error` from `rename_absolute`, so a failed save reports success.
- Silently resetting progress on a parse failure instead of falling back to the backup and telling the player.
- Storing user settings inside the game-state save.
- An older build overwriting a save whose `version` is newer than it understands.
- Migrating in place with no surviving pre-migration copy, so a migration bug is unrecoverable.
- Scene scripts doing their own file I/O instead of going through the save service.

## Verification And Proof

Tests run under the framework and layout owned by [../quality/testing.md](../quality/testing.md), headless in CI per [../operations/ci-and-release.md](../operations/ci-and-release.md).

- Every persisted field has a round-trip test: save, load, and compare typed state — added alongside the field per [../recipes/add-a-save-field.md](../recipes/add-a-save-field.md).
- One round-trip test compares the complete saved dictionary, so an accidental schema change fails.
- One committed fixture per historical schema version loads through the migration ladder to a validated current-version state.
- Corruption tests feed the loader a truncated file, invalid JSON, a missing `version`, and a future `version`, and assert the backup fallback runs and nothing crashes or clobbers the input file.
- The `full disk` stage of `./verify.sh` proves that a failed write returns an error and keeps the previous save.
- Static proof that the forbidden loaders are absent from the save path:

```bash
grep -rnE --include='*.gd' "get_var\(true\)|bytes_to_var_with_objects|str_to_var|store_var\(.+, *true\)|ConfigFile" . | grep -v '^./addons/'
grep -rnE --include='*.gd' "(ResourceLoader\.load|[^_a-z]load)\(.*user://" .
```

Each hit is justified in an ADR or reads only `res://`.

## Where To Go Next

- [../foundations/resources-and-data.md](../foundations/resources-and-data.md) — owner of the untrusted-resource rule this doc applies.
- [../recipes/add-a-save-field.md](../recipes/add-a-save-field.md) — the end-to-end recipe for a schema change.
- [../recipes/add-an-autoload.md](../recipes/add-an-autoload.md) — registering the save service.
- [../quality/testing.md](../quality/testing.md) — where the round-trip, migration, and corruption tests live.
- [../decisions/architecture-decision-records.md](../decisions/architecture-decision-records.md) — the escape hatch for binary formats and resource-loading exceptions.
