# AGENTS.md - <PROJECT_NAME>

Handbook: <HANDBOOK_URL>/AGENTS.md

Read the handbook contract first. This file holds only what is specific to this game.

## Gate

```bash
pip install -r requirements-dev.txt
./verify.sh
```

Set `GODOT` to the editor path if `godot` is not on `PATH`. `tools/pins.env` names the version.

## Project Facts

- Pillars and scope: `design/pillars.md`, `design/game-one-pager.md`
- Platforms: <LINUX, WINDOWS, ...>
- Scripting language: <GDSCRIPT, OR THE C# DECISION RECORD>
- Autoloads: <NAME: WHAT IT OWNS>
- Settings and input actions: `docs/project-settings.md`
- Decisions: `decisions/` for engineering, `design/decisions/` for design

## Deviations From The Handbook

| Rule | Deviation | Record |
|---|---|---|
| <RULE> | <WHAT THIS PROJECT DOES> | <decisions/NNNN-...> |
