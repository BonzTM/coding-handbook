#!/usr/bin/env bash
# The whole gate. Run it locally on Linux or macOS. CI runs the same file.
#   ./verify.sh                       all stages, with godot from PATH
#   GODOT=/path/to/godot ./verify.sh  all stages, with that binary
#   ./verify.sh lint test             only these stages
# Needs gdtoolkit (pip install -r requirements-dev.txt) and the export templates.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")"
# shellcheck source=tools/pins.env
source tools/pins.env

STAGES=(format lint import scripts balance test full_disk export boot)
ERRORS='^[[:space:]]*(SCRIPT |USER |SHADER )?ERROR:'
MIN_PACK_BYTES=1024
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

fail() {
  printf 'verify: %s\n' "$1" >&2
  exit 1
}

find_tools() {
  local actual
  GODOT="${GODOT:-$(command -v godot || true)}"
  [[ -n "$GODOT" && -x "$GODOT" ]] || fail "Godot $GODOT_VERSION not found. Set GODOT to its path, or put godot on PATH."
  actual="$("$GODOT" --version 2>/dev/null)" || fail "$GODOT did not start."
  [[ "$actual" == "$GODOT_VERSION.stable."* ]] || fail "tools/pins.env pins Godot $GODOT_VERSION, but $GODOT is $actual."
  command -v gdlint >/dev/null || fail "gdtoolkit not found. Run: pip install -r requirements-dev.txt"
  [[ -d addons/gut ]] || tools/install_gut.sh
}

first_party_scripts() {
  find . -name '*.gd' -not -path './addons/*' -not -path './.godot/*' -print0
}

fail_with_log() { # <message>
  grep -vE '^.{0,12}\[ *[0-9]+% \]|^[[:space:]]*$' "$work/log" >&2 || true
  fail "$1"
}

# Godot exits 0 after most failures, so an ERROR line in the log also fails the stage.
# Stdin is closed because the debugger waits on it. The log is printed only on a failure.
run_logged() {
  "$@" </dev/null >"$work/log" 2>&1 || fail_with_log "exit code $? from: $*"
  if grep -qE "$ERRORS" "$work/log"; then fail_with_log "errors in the log of: $*"; fi
}

# Tests and the exported game use a throwaway user:// directory.
isolated() { HOME="$work/home" XDG_DATA_HOME="$work/home/data" "$@"; }

# Limits files to 1 KiB, so a write stops part-way as it does on a full disk.
small_files() (
  trap '' XFSZ
  ulimit -f 1
  exec "$@"
)

run_gut() { # <wrapper> <res:// directories>
  isolated "$1" "$GODOT" --headless -s addons/gut/gut_cmdln.gd -gdir="$2" \
    -ginclude_subdirs -gexit -gdisable_colors </dev/null >"$work/log" 2>&1 ||
    fail_with_log "tests failed in $2"
  # GUT exits 0 when it skips a file or finds no test.
  if grep -q 'Ignoring script' "$work/log"; then fail_with_log "GUT skipped a test file"; fi
  grep -E '^Passing Tests +[1-9]' "$work/log" || fail_with_log "no test passed in $2"
}

check_pack() { # <export path>
  local pack="${1%.*}.pck" bytes
  [[ -f "$pack" ]] || fail "$pack is missing"
  bytes="$(wc -c <"$pack")"
  ((bytes >= MIN_PACK_BYTES)) || fail "$pack has only $bytes bytes"
  if grep -aqE '(design|test|tools)/[a-z0-9_]+[./]|addons/gut/[a-z]' "$pack"; then
    fail "$pack contains design, test or tool files"
  fi
  echo "$pack: $bytes bytes"
}

stage_format() {
  first_party_scripts | xargs -0 gdformat --check
}

stage_lint() {
  first_party_scripts | xargs -0 gdlint
}

translations_missing() {
  local file
  while IFS= read -r file; do
    [[ -f "$file" ]] || return 0
  done < <(grep -oE 'res://[^"]+\.translation' project.godot | sed 's|^res://||')
  return 1
}

stage_import() {
  local missing
  # Git ignores *.translation. In a new clone, the import that creates them also reports that
  # they are missing. So this first import fails only on an asset, and the second on any error.
  if translations_missing; then
    "$GODOT" --headless --import </dev/null >"$work/log" 2>&1 || fail_with_log "the first import failed"
    if grep -q 'Error importing' "$work/log"; then fail_with_log "an asset does not import"; fi
  fi
  run_logged "$GODOT" --headless --import
  git rev-parse --is-inside-work-tree >/dev/null 2>&1 || return 0
  missing="$(git ls-files --others --exclude-standard -- '*.uid' '*.import')"
  [[ -z "$missing" ]] || fail "add these files to Git: $missing"
}

stage_scripts() {
  run_logged "$GODOT" --headless -s res://tools/check_scripts.gd
}

# Each further Resource class has its own tools/generate_<name>.gd, which also supports --check.
stage_balance() {
  local generator
  run_logged "$GODOT" --headless -s res://tools/generate_balance.gd -- --check
  for generator in tools/generate_*.gd; do
    [[ "$generator" == tools/generate_balance.gd ]] ||
      run_logged "$GODOT" --headless -s "res://$generator" -- --check
  done
}

stage_test() {
  local suite suites=""
  for suite in unit integration; do
    if [[ -d "test/$suite" ]]; then suites="${suites:+$suites,}res://test/$suite"; fi
  done
  run_gut env "$suites"
}

stage_full_disk() {
  run_gut small_files res://test/full_disk
}

stage_export() {
  local name path
  rm -rf build
  while IFS=$'\t' read -r name path; do
    mkdir -p "$(dirname "$path")"
    run_logged "$GODOT" --headless --export-release "$name" "$path"
    [[ -s "$path" ]] || fail "$path is missing"
    case "$path" in *.x86_64 | *.exe) check_pack "$path" ;; esac
  done < <(awk -F'"' '/^name=/ { name = $2 } /^export_path=/ { print name "\t" $2 }' export_presets.cfg)
}

stage_boot() {
  local game version
  [[ "$(uname -s)" == Linux ]] || { echo "skipped: the Linux build needs Linux"; return; }
  version="$(awk -F'"' '/^config\/version=/ { print $2 }' project.godot)"
  for game in build/linux/*.x86_64; do
    run_logged isolated "$game" --headless --quit
    grep -qF " $version ready" "$work/log" || fail "$game did not report version $version"
  done
}

find_tools
for stage in "${@:-${STAGES[@]}}"; do
  declare -F "stage_$stage" >/dev/null || fail "unknown stage $stage. Stages: ${STAGES[*]}"
  printf '\n== %s\n' "$stage"
  "stage_$stage"
done
printf '\nverify: passed\n'
