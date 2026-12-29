<!-- Copy to README.md. Replace every <PLACEHOLDER>. Then delete this comment. -->

# <PROJECT_NAME>

<ONE SENTENCE: WHAT THE GAME IS, AND FOR WHOM.>

- **Platforms:** <LINUX, WINDOWS, ...>
- **Owner and contact:** <NAME, CHANNEL>

## Start

You need Git LFS, Python 3 and the Godot editor in the version of `tools/pins.env`, with its export templates.

```bash
git lfs install && git lfs pull
pip install --require-hashes -r requirements-dev.txt
export GODOT=<PATH_TO_GODOT>
./verify.sh
"$GODOT" --path .
```

`./verify.sh` is the gate. The last command starts the game. [AGENTS.md](AGENTS.md) has the rules for changes.

## Assumptions

- <EACH DEFAULT THAT NOBODY CONFIRMED>

## Non-Goals

- <WHAT THE FIRST VERSION DOES NOT DO>

## Acceptance Criteria

- <ONE TESTABLE SENTENCE FOR EACH FEATURE>

## Documents

- Design: `design/`. Decisions: [decisions/](decisions/) for engineering, `design/decisions/` for design
- Settings and input actions: `docs/project-settings.md`
