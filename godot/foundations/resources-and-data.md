# Resources And Data

Split data by who writes it.

| Data | Form |
|---|---|
| shipped with the game: stats, items, waves, curves | typed `Resource` in a `.tres` file |
| written at run time or received: saves, settings, downloads, mods, network | JSON, or `store_var` without objects, [validated on read](../systems/save-and-load.md) |

The split is a security boundary. Loading a resource file or a `ConfigFile` can run a script that the file contains.

## Default Approach

### Typed Resources

```gdscript
class_name EnemyStats
extends Resource

@export var display_name: String = ""
@export var max_health: int = 10
@export var move_speed: float = 80.0
```

- Model each named shape of game data this way, and assign it with `@export var stats: EnemyStats` on the node that uses it. Compared with a Dictionary, it has [a defined API and types](https://docs.godotengine.org/en/stable/tutorials/best_practices/data_preferences.html), and a change shows in the diff.
- Generated tuning files are in `data/`. A hand-made Resource is in the directory of the scene that uses it.
- A Resource script holds exported data, derived getters and signals. Behavior belongs to the node that uses the data.
- Never change a shipped Resource at run time. Every scene that references the file shares the same loaded object. Keep changing state on the node or in the save system.
- A shared Resource is one of the [alternatives to an autoload](scene-and-node-architecture.md#autoloads).

### Numbers From The Balance Workbook

The [balance workbook](../../game-design/templates/balance-spreadsheet-spec.md) is the only owner of tuning numbers. [0003](../decisions/0003-balance-workbook-generates-resources.md) gives the reasons.

| Design artifact | Commit as | Godot reads |
|---|---|---|
| workbook tab | `design/balance/<name>.csv`. The header is `id` plus one column for each exported property | `data/<name>/<id>.tres` |
| action list, layer table | rows in `docs/project-settings.md` | `project.godot` |
| player-facing text | CSV or PO translation source | translation keys |
| concept art, mockups, one-pagers | `design/` | nothing |

1. Change the workbook. Export the tab to its CSV file.
2. Run `godot --headless -s res://tools/generate_balance.gd`.
3. Commit the CSV and the `.tres` files together. The gate fails when they differ.

Never edit a generated file in the inspector. A Resource without tuning numbers stays editable there. [generate_balance.gd](../reference/examplegame/tools/generate_balance.gd) handles one Resource class. For each further class, copy it to `tools/generate_<name>.gd` and keep its `--check` mode. The gate runs every file with such a name.

### Dictionary Or Object

| Model | Use it for | Cost |
|---|---|---|
| `Resource` | named data that is stored, edited by a designer or shared by modules | slower property access |
| `RefCounted` class | structured data in memory | no inspector |
| `Dictionary` | a hot path that a profiler proved, the result of parsing JSON, data without a schema | a misspelled key is a silent miss at run time |

- Do not choose a Dictionary "for performance" without a [profiler capture](../operations/performance-and-profiling.md).
- Convert a Dictionary from JSON or the network to a typed object at the boundary. It does not travel through gameplay code.

### Untrusted Resource Files

> **Warning.** `ResourceLoader.load()`, `load()`, `ConfigFile.load()` and `str_to_var()` can run a script from the file: `.tres`, `.tscn`, `.res`, `.scn` or `.cfg`. A test on the pinned version [confirms it](../reference/untrusted_file_evidence.gd). The class references of `ResourceLoader` and `ConfigFile` do not say so, and the request for a safe mode is [still open](https://github.com/godotengine/godot-proposals/issues/4925).

- Load only literal `res://` or `uid://` paths: files that were reviewed and shipped with the game. In review, any other argument is a security finding until somebody proves otherwise.
- Never store a save or settings with `ResourceSaver.save()`, although it is the shortest code. A tool can use it to write files in `res://`. The game must load the file again, and a shared, synchronized or modified save then runs code on the player's machine.
- Treat [network input](../systems/multiplayer.md#server-authority) and mods in the same way. Supporting mods does not mean loading a `.tres` file from a modder. If a game really needs that, an ADR names the mitigation and limits the exception to mods. The community mitigation is a [loader that scans for scripts](https://github.com/derkork/godot-safe-resource-loader).

## Verification And Proof

```bash
grep -rnE --exclude-dir=addons --include='*.gd' "(ResourceLoader\.load|preload|[^_a-z]load|str_to_var)\(" . | grep -vE "res://|uid://"
```

- Review each hit. No path comes from `user://`, the network or other untrusted input.
- The `balance` stage of `./verify.sh` passes.
- Each Dictionary outside a boundary has a profiler capture, or a reason why it has no schema.
