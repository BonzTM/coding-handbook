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
  rm -rf "$copy/.godot" "$copy/build"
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
probe "script with a type error" 'Parse Error' \
  "printf 'extends Node\n\n\nfunc broken() -> void:\n\tvar x: int = \"text\"\n\tprint(x)\n' > autoload/unused.gd"
probe "workbook and .tres differ" 'differs from the workbook' \
  "sed -i.bak 's/,10,3/,11,3/' design/balance/enemies.csv"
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
probe "design files in the export" 'contains design, test or tool files' \
  "rm design/.gdignore"
probe "error when the exported game starts" 'errors in the log of' \
  "sed -i.bak 's/^\t_spawn_goblin()/&\n\tpush_error(\"broken\")/' main.gd"

if GODOT=/nonexistent examplegame/verify.sh >"$work/log" 2>&1 || ! grep -qF 'Set GODOT to its path' "$work/log"; then
  echo "probe 'Godot is missing': no clear failure" >&2
  exit 1
fi
echo "rejected: Godot is missing"

HOME="$work/home" XDG_DATA_HOME="$work/home/data" "${GODOT:-godot}" --headless --path examplegame \
  -s "$PWD/config_file_evidence.gd" </dev/null >"$work/log" 2>&1 || {
  echo "ConfigFile.load() no longer runs a script. Review decision 0001." >&2
  exit 1
}
echo "confirmed: ConfigFile.load() runs a script from the file"

../templates/new_project.sh sample_game "$work/new" >"$work/log" 2>&1 || { cat "$work/log" >&2; exit 1; }
(cd "$work/new" && ./verify.sh && tools/package_release.sh 0.1.0) >"$work/log" 2>&1 || {
  tail -n 20 "$work/log" >&2
  echo "a new project fails its own gate" >&2
  exit 1
}
(cd "$work/new/dist" && sha256sum --check --quiet SHA256SUMS)
echo "accepted: new project and its release files"

echo "probe_gate: passed"
