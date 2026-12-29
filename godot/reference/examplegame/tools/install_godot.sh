#!/usr/bin/env bash
# Install the pinned Godot editor and export templates on a Linux x86_64 CI runner.
# Prints GODOT=<path> for "$GITHUB_ENV". Stops when a checksum differs.
set -euo pipefail

destination="${1:?usage: install_godot.sh <directory>}"
# shellcheck source=tools/pins.env
source "$(dirname "${BASH_SOURCE[0]}")/pins.env"
release="https://github.com/godotengine/godot/releases/download/${GODOT_VERSION}-stable"
base="Godot_v${GODOT_VERSION}-stable"
templates="${XDG_DATA_HOME:-$HOME/.local/share}/godot/export_templates/${GODOT_VERSION}.stable"

fetch() { # <file> <sha512>
  curl --fail --silent --show-error --location --retry 3 --max-time 900 \
    --output "$destination/$1" "$release/$1"
  echo "$2  $destination/$1" | sha512sum --check --status || {
    echo "checksum mismatch: $1" >&2
    exit 1
  }
}

mkdir -p "$destination" "$templates"
fetch "${base}_linux.x86_64.zip" "$GODOT_LINUX_SHA512"
fetch "${base}_export_templates.tpz" "$GODOT_TEMPLATES_SHA512"
unzip -qo "$destination/${base}_linux.x86_64.zip" -d "$destination"
unzip -qjo "$destination/${base}_export_templates.tpz" 'templates/*' -d "$templates"
rm "$destination/${base}_linux.x86_64.zip" "$destination/${base}_export_templates.tpz"
echo "GODOT=$destination/${base}_linux.x86_64"
