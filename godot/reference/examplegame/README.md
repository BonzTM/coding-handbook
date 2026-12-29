# examplegame

The smallest Godot project that passes the handbook gate. It is the starting point for a new game and the proof that the documented commands work.

```bash
pip install -r requirements-dev.txt
GODOT=/path/to/godot ./verify.sh
```

`tools/pins.env` names the engine version. Install the matching export templates first, or run `tools/install_godot.sh <directory>` on Linux x86_64. The script checks each download against a pinned checksum.

| Path | Shows |
|---|---|
| `verify.sh` | the whole gate: format, lint, import, script check, balance check, tests, full-disk test, export, `.pck` check, start of the exported game |
| `tools/` | engine and GUT installers, script check, balance generator, save fixture, SBOM and release packaging |
| `design/balance/enemies.csv` | the balance workbook export. `tools/generate_balance.gd` writes `data/enemies/*.tres` from it |
| `persistence/`, `autoload/save_service.gd` | versioned JSON saves and settings with a verified write and a backup |
| `autoload/pause_service.gd` | the one owner of the pause, which works in both states |
| `localization/text.csv` | translation keys with plural forms and contexts |
| `characters/goblin/` | a self-contained scene with typed signals |
| `harvest/`, `test/fixtures/scenarios/` | rules without a scene, and a [scenario](../../quality/gameplay-harness.md) that a test replays from the start and from a snapshot |
| `test/` | GUT tests in `unit/`, `integration/` and `full_disk/`. The gate runs `full_disk` with a file size limit |

`addons/gut` is downloaded on the first run and is not committed here. A project commits it: delete `addons/.gitignore` after `tools/install_gut.sh`.

`../probe_gate.sh` breaks copies of this project in different ways and confirms that the gate rejects each one.
