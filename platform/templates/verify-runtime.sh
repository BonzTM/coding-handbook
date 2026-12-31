#!/usr/bin/env bash
# Builds <project>, starts it apart from everything real, uses it as a user does,
# and keeps the evidence.
#
# Usage: scripts/verify-runtime.sh          run every check, then stop
#        scripts/verify-runtime.sh --keep   stay up for manual checks until Ctrl-C
#   APP_BIN=<path>       drive this build, for example one from the base commit
#   EVIDENCE_DIR=<path>  keep the evidence here (default: a new temporary folder)
#
# Exit 0: every check passed. Exit 1: a check failed. Exit 2: it could not run.
set -uo pipefail

# Settings of the developer's shell must not reach the program under test: they can
# name a real server. Only these variables pass.
if [ -z "${VERIFY_CLEAN_ENV:-}" ]; then
  keep=(VERIFY_CLEAN_ENV=1)
  for variable in PATH HOME TMPDIR LANG EVIDENCE_DIR APP_BIN \
    DOCKER_HOST DOCKER_CONTEXT DOCKER_CONFIG XDG_RUNTIME_DIR; do
    if [ -n "${!variable:-}" ]; then keep+=("$variable=${!variable}"); fi
  done
  exec env -i "${keep[@]}" bash "${BASH_SOURCE[0]}" "$@"
fi

# Each background job gets its own process group, so that cleanup reaches its children.
set -m

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
evidence="${EVIDENCE_DIR:-$(mktemp -d "${TMPDIR:-/tmp}/verify-evidence.XXXXXX")}"
work="$(mktemp -d "${TMPDIR:-/tmp}/verify-work.XXXXXX")"
# Without this check, an empty path would point below the root folder.
if [ -z "$evidence" ] || [ ! -d "$work" ]; then
  echo "verify-runtime: cannot create a temporary folder" >&2
  exit 2
fi
pids=()
failed=0

die() { echo "verify-runtime: $*" >&2; exit 2; }

# stop_group <pid>: ends the whole process group, also a member that ignores SIGTERM.
stop_group() {
  local try
  kill -TERM -- "-$1" 2>/dev/null
  for try in {1..100}; do
    kill -0 -- "-$1" 2>/dev/null || break
    [ "$try" -lt 100 ] || kill -KILL -- "-$1" 2>/dev/null
    sleep 0.1
  done
  wait "$1" 2>/dev/null
}

cleanup() {
  local pid
  for pid in "${pids[@]:-}"; do
    if [ -n "$pid" ]; then stop_group "$pid"; fi
  done
  rm -rf -- "$work"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

record() {
  printf '%s\t%s\t%s\n' "$1" "$2" "$3" | tee -a "$evidence/results.tsv"
  if [ "$1" = FAIL ]; then failed=1; fi
}

# check <name> <evidence file> <command...>
check() {
  local name="$1" file="$2"
  shift 2
  if "$@"; then record PASS "$name" "$file"; else record FAIL "$name" "$file"; fi
}

free_port() {
  python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'
}

# wait_for <seconds> <what> <command...>
wait_for() {
  local deadline=$((SECONDS + $1)) what="$2"
  shift 2
  until "$@" >/dev/null 2>&1; do
    [ "$SECONDS" -lt "$deadline" ] || die "$what was not ready; see $evidence"
    sleep 0.25
  done
}

# call <evidence name> <curl arguments...>: keeps the body and the status.
call() {
  local name="$1"
  shift
  curl -sS -m 10 -o "$evidence/$name.body" -w '%{http_code}' "$@" >"$evidence/$name.status"
}

status_is() { [ "$(cat "$evidence/$1.status")" = "$2" ]; }
has() { grep -qF -- "$2" "$evidence/$1"; }
# An empty file proves nothing, so "lacks" fails for it.
lacks() { [ -s "$evidence/$1" ] && ! grep -qF -- "$2" "$evidence/$1"; }

# --- Project part. Replace each TODO(verify). For a CLI, delete start and call. ---

build() {
  # app="${APP_BIN:-$work/app}"
  # [ -n "${APP_BIN:-}" ] || (cd "$repo" && go build -o "$app" ./cmd/app) || die "the build failed"
  die "TODO(verify): build the program in $repo"
}

start() {
  # base="http://127.0.0.1:$(free_port)"
  # Give it an empty data store below $work, and never an address from outside.
  # Let it listen on 127.0.0.1 only: the driver uses published passwords.
  # Start containers in the foreground, and add their removal to cleanup.
  # "$app" --listen "${base#http://}" --data "$work/data" >"$evidence/server.log" 2>&1 &
  # pids+=("$!")
  # wait_for 30 "the program" curl -fsS -m 2 "$base/readyz"
  die "TODO(verify): start the program"
}

drive() {
  # One path that must work, one refused input, one refused caller.
  # call create -X POST -d '{"name":"a"}' "$base/api/things"
  # check "things: a user creates one" create.status status_is create 201
  # call list "$base/api/things"
  # check "things: the new one is in the list" list.body has list.body '"name":"a"'
  # call empty -X POST -d '{}' "$base/api/things"
  # check "things: an empty name is refused" empty.status status_is empty 422
  # check "log: no secret" server.log lacks server.log "$test_secret"
  die "TODO(verify): use the program as a user does"
}

# --- End of the project part. ---

main() {
  local keep_up=no
  case "${1:-}" in
    "") ;;
    --keep) keep_up=yes ;;
    *) die "unknown argument: $1" ;;
  esac
  mkdir -p "$evidence" || die "cannot create $evidence"
  : >"$evidence/results.tsv"
  build
  # The build uses the caches of the real home. The program gets an empty one.
  export DOCKER_CONFIG="${DOCKER_CONFIG:-$HOME/.docker}"
  export HOME="$work/home"
  mkdir -p "$HOME" || die "cannot create $HOME"
  start
  if [ "$keep_up" = yes ]; then
    echo "address: ${base:-none}, evidence: $evidence"
    wait "${pids[@]}"
    return
  fi
  drive
  [ -s "$evidence/results.tsv" ] || die "no check ran"
  echo "evidence: $evidence"
}

main "$@"
exit "$failed"
