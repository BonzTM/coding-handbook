#!/usr/bin/env bash
# Put the pinned GUT release in addons/gut. Git checks the content against the commit ID.
# In a project, run this once and commit addons/gut. Run it again when the pin moves.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
# shellcheck source=tools/pins.env
source tools/pins.env
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

git init --quiet "$work"
git -C "$work" fetch --quiet --depth 1 https://github.com/bitwes/Gut.git "$GUT_COMMIT"
git -C "$work" checkout --quiet FETCH_HEAD -- addons/gut
rm -rf addons/gut
mkdir -p addons
mv "$work/addons/gut" addons/gut
echo "installed GUT $GUT_VERSION"
