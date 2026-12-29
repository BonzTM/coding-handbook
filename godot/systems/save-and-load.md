# Save And Load

A save file is a contract with your own older releases, on a disk that you do not control. Declare its shape, version it, write it atomically, and validate everything that you read back.

[examplegame](../reference/examplegame/README.md) implements this page in `persistence/` and `autoload/save_service.gd`. Copy those files. Change the fields, not the write and recovery logic.

## Default Approach

- Write under [`user://`](https://docs.godotengine.org/en/stable/tutorials/io/data_paths.html) only. `res://` is read-only in an exported game.
- One autoload, the save service, does all file access. Gameplay gives it typed state and gets typed state back. No scene script opens a save file.
- Game state and settings are two files. A damaged save must not take the key bindings with it, and a reset of the settings must not touch progress.
- Save at a boundary: a checkpoint, a scene exit, the quit path. Never save in each frame.
- To add or change a stored field, follow [add-a-save-field.md](../recipes/add-a-save-field.md).

### Format

The [official guide](https://docs.godotengine.org/en/stable/tutorials/io/saving_games.html) describes several mechanisms. Each has one job.

| Format | Use for | Never for |
|---|---|---|
| JSON | saves and settings. People can read it, and it forces an explicit schema | engine types without an explicit encoding |
| `store_var()`, `get_var()` | a save that is measurably too large or too slow as JSON, with an [ADR](../decisions/README.md) | anything with `full_objects` or `allow_objects` turned on |
| `ConfigFile` | configuration inside `res://` | a file that a user can write |
| `Resource` | read-only game data inside `res://` | a file that a user can write |

JSON has no `Vector2` or `Color`. Encode each one as fields, such as `{"x": 1.0, "y": 2.0}`, in the save service. Do not let the text form of `var_to_str()` into the schema.

### Files That Can Run Code

> **Warning.** `.tres`, `.tscn`, `.res`, `.scn` and `ConfigFile` files can contain a script, and loading them runs it. [resources-and-data.md](../foundations/resources-and-data.md#untrusted-resource-files) has the evidence, and [0001](../decisions/0001-json-for-user-settings.md) the decision.

- Never call `ResourceLoader.load()`, `load()` or `ConfigFile.load()` on a file from `user://`, cloud storage, a mod or another player. It does not help that your game writes only simple values, because somebody can edit the file.
- Never use `get_var(true)`, `bytes_to_var_with_objects()` or `str_to_var()` on such data. The [`FileAccess` reference](https://docs.godotengine.org/en/stable/classes/class_fileaccess.html) warns: "Deserialized objects can contain code which gets executed."

### Version And Migration

These rules are for a save. Settings load field by field. An absent or newer `version` does not reject them.

- Each save has an integer `version` at the top level. Read it first. A file without it is damaged. Do not guess.
- Each change of the shape raises the version by one and comes with a migration, [also for a new field](../decisions/0002-every-save-field-bumps-the-version.md).
- A migration is a pure function for one step: `_migrate_v1_to_v2(data)`. It takes and returns a `Dictionary`, and it reads no file and no node. Run the steps in order. The version distance bounds the loop.
- If the version is newer than the game, refuse to load the file and refuse to overwrite it. Ask the player to update the game.
- After the migration, validate that each required key is present, and check type, range and allowed values. JSON numbers arrive as `float`. Accept a whole number and convert it.
- In a save, one invalid field rejects the file, and the backup loads. In the settings, an invalid field falls back to its default, so that one bad value does not reset the rest.
- Loading never writes. The next save stores the new shape, and the old file becomes the backup. A faulty migration can therefore be repaired.

### Write And Recover

[json_file.gd](../reference/examplegame/persistence/json_file.gd) writes in this order:

1. Write the text to a temporary file next to the save.
2. Read it back and compare. If it differs, delete it and return an error.
3. Rename the current save to `.bak`.
4. Rename the temporary file to the save. This is the commit point.

> **Warning.** Do not remove the read-back. On a full disk, `store_string()` returned `true` and `get_error()` returned `OK` for a small file, and the file was empty. The write fails later, when the buffer drains.

- Return every error to the caller, including the `null` of `FileAccess.open()` and the result of `rename_absolute()`. The caller tells the player.
- `flush()` gives the buffer to the operating system, not to the device. After a power loss, the newest file can be damaged. The backup covers that.
- Load the main file, then the backup, then a new state. An unreadable file, bad JSON, a missing version and a failed validation all take this path. Tell the player when the backup or a new state was used. Never reset progress silently.
- Before the next save, rename an unreadable main file to `.corrupt`. Otherwise the next save moves it over the good backup.

## Verification And Proof

- One round-trip test for each field compares typed state. One more compares the complete saved dictionary, so that an accidental change of the schema fails.
- Keep one committed fixture for each old version in `test/`. Each one loads as valid current state.
- A truncated file, bad JSON, a missing version and a future version each take the right path. None of them crashes or overwrites its input.
- The `full_disk` stage of `./verify.sh` proves that a failed write returns an error and keeps the previous save.

```bash
grep -rnE --exclude-dir=addons --include='*.gd' "get_var\(true\)|bytes_to_var_with_objects|str_to_var|store_var\(.+, *true\)|ConfigFile" .
grep -rnE --exclude-dir=addons --include='*.gd' "(ResourceLoader\.load|[^_a-z]load)\(.*user://" .
```

Each hit reads only `res://` or has an ADR.
