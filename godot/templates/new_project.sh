#!/usr/bin/env bash
# Create a new repository from examplegame and the templates. The result passes ./verify.sh.
#   templates/new_project.sh <my_game> <new directory>
set -euo pipefail

name="${1:?usage: new_project.sh <my_game> <new directory>}"
target="${2:?usage: new_project.sh <my_game> <new directory>}"
templates="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

[[ "$name" =~ ^[a-z][a-z0-9_]*$ ]] || {
  echo "use lowercase letters, digits and underscores for the name: $name" >&2
  exit 1
}
[[ ! -e "$target" ]] || {
  echo "$target already exists" >&2
  exit 1
}

mkdir -p "$target"
git -C "$(git -C "$templates" rev-parse --show-toplevel)" archive HEAD:godot/reference/examplegame |
  tar -x -C "$target"
cd "$target"
git init --quiet --initial-branch=main
git lfs install --local >/dev/null

rm addons/.gitignore README.md
sed -i.bak "s/examplegame/$name/g" project.godot export_presets.cfg main.gd
rm ./*.bak
tools/install_gut.sh

mkdir -p .github/workflows docs decisions
touch docs/.gdignore decisions/.gdignore
cp "$templates/github-workflows-ci.yml" .github/workflows/ci.yml
cp "$templates/github-workflows-release.yml" .github/workflows/release.yml
cp "$templates/dependabot.yml" .github/dependabot.yml
cp "$templates/pull_request_template.md" .github/pull_request_template.md
cp "$templates/project-settings-conventions.md" docs/project-settings.md
cp "$templates/project-agents.md" AGENTS.md
cp "$templates/project-readme.md" README.md
cp "$templates/adr-template.md" decisions/0001-project-baseline.md
git add --all
echo "created $target. Next: run ./verify.sh there, then fill each <PLACEHOLDER>."
