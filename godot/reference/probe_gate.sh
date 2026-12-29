#!/usr/bin/env bash
# Prove that examplegame/verify.sh rejects broken projects, that a new project passes it,
# and that the release files can be built.
#   GODOT=/path/to/godot ./probe_gate.sh
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

probe() { # <name> <expected text in the output> <command that breaks the copy>
  local copy="$work/project"
  rm -rf "$copy"
  cp -R examplegame "$copy"
  # As in a new clone, there is no import cache and no imported translation.
  rm -rf "$copy/.godot" "$copy/build" "$copy"/localization/*.translation
  (cd "$copy" && eval "$3")
  if (cd "$copy" && ./verify.sh) >"$work/log" 2>&1; then
    echo "probe '$1': the gate passed a broken project" >&2
    exit 1
  fi
  grep -qF -- "$2" "$work/log" || {
    tail -n 20 "$work/log" >&2
    echo "probe '$1': failed for another reason. Expected: $2" >&2
    exit 1
  }
  echo "rejected: $1"
}

compare() { # <template> <file in examplegame>
  cmp "../templates/$1" "examplegame/$2" || exit 1
}

compare gitignore.txt .gitignore
compare gitattributes.txt .gitattributes
compare gdlintrc.txt .gdlintrc

[[ -d examplegame/addons/gut ]] || examplegame/tools/install_gut.sh

probe "asset is a Git LFS pointer" "Error importing 'res://characters/goblin/goblin.svg'" \
  "printf 'version https://git-lfs.github.com/spec/v1\n' > characters/goblin/goblin.svg"
probe "untyped script that nothing loads" 'has no static type' \
  "printf 'extends Node\n\n\nfunc _ready() -> void:\n\tvar x = 1\n\tprint(x)\n' > autoload/unused.gd"
probe "wrong signal name on a typed node" 'is not present on the inferred type' \
  "sed -i.bak 's/goblin.died.connect/goblin.dieed.connect/' main.gd"
probe "script with a type error" 'Parse Error' \
  "printf 'extends Node\n\n\nfunc broken() -> void:\n\tvar x: int = \"text\"\n\tprint(x)\n' > autoload/unused.gd"
probe "workbook and .tres differ" 'differs from the workbook' \
  "sed -i.bak 's/,10,3/,11,3/' design/balance/enemies.csv"
probe "second generator reports a difference" 'pickups differ from the workbook' \
  "printf 'extends SceneTree\n\n\nfunc _initialize() -> void:\n\tprinterr(\"pickups differ from the workbook\")\n\tquit(1)\n' > tools/generate_pickups.gd"
probe ".tres without a workbook row" 'has no workbook row' \
  "cp data/enemies/goblin.tres data/enemies/orc.tres"
probe "runtime error in tested code" 'tests failed in' \
  "sed -i.bak 's/^\thealth_changed.emit(old_value, health)/&\n\tget_node(\"Missing\").queue_free()/' characters/goblin/goblin.gd"
probe "test file that GUT skips" 'GUT skipped a test file' \
  "printf 'extends Node\n' > test/unit/test_skipped.gd"
probe "save that is not read back" 'tests failed in' \
  "sed -i.bak 's/if stored and FileAccess.*/if stored:/' persistence/json_file.gd"
probe "scenario that resumes without its random state" 'tests failed in' \
  "sed -i.bak '/season._random.state = random_state/d' harvest/harvest_season.gd"
probe "pause owner that stops with the game" 'tests failed in' \
  "sed -i.bak 's/PROCESS_MODE_ALWAYS/PROCESS_MODE_PAUSABLE/' autoload/pause_service.gd"
probe "design files in the export" 'contains design, test or tool files' \
  "rm design/.gdignore"
probe "error when the exported game starts" 'errors in the log of' \
  "sed -i.bak 's/^\t_spawn_goblin()/&\n\tpush_error(\"broken\")/' main.gd"

if GODOT=/nonexistent examplegame/verify.sh >"$work/log" 2>&1 || ! grep -qF 'Set GODOT to its path' "$work/log"; then
  echo "probe 'Godot is missing': no clear failure" >&2
  exit 1
fi
echo "rejected: Godot is missing"

evidence() { # <script> <statement>
  HOME="$work/home" XDG_DATA_HOME="$work/home/data" "${GODOT:-godot}" --headless --path examplegame \
    -s "$PWD/$1" </dev/null >"$work/log" 2>&1 || {
    cat "$work/log" >&2
    echo "$1: the engine changed. Review the pages that the script names." >&2
    exit 1
  }
  echo "confirmed: $2"
}

evidence untrusted_file_evidence.gd "ConfigFile, ResourceLoader and str_to_var() run a script from the file"
evidence multiplayer_evidence.gd "the login handshake and the visibility of a hidden property"

../templates/new_project.sh sample_game "$work/new" >"$work/log" 2>&1 || { cat "$work/log" >&2; exit 1; }
(cd "$work/new" && ./verify.sh && tools/package_release.sh 0.1.0) >"$work/log" 2>&1 || {
  tail -n 20 "$work/log" >&2
  echo "a new project fails its own gate" >&2
  exit 1
}
(cd "$work/new/dist" && sha256sum --check --quiet SHA256SUMS)
echo "accepted: new project and its release files"

echo "probe_gate: passed"
