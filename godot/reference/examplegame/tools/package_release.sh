#!/usr/bin/env bash
# Turn a verified build/ into release files in dist/: one zip for each platform, SBOM, checksums.
#   GODOT=/path/to/godot tools/package_release.sh 1.2.3
set -euo pipefail

version="${1:?usage: package_release.sh <version without v>}"
cd "$(dirname "${BASH_SOURCE[0]}")/.."
GODOT="${GODOT:-godot}"
setting() { awk -F'"' -v key="$1" '$1 == key "=" { print $2 }' project.godot; }

name="$(setting config/name)"
if [[ "$(setting config/version)" != "$version" ]]; then
  echo "tag $version does not match config/version in project.godot" >&2
  exit 1
fi

rm -rf dist
mkdir dist
for platform in build/*/; do
  python3 -I -c 'import shutil, sys; shutil.make_archive(sys.argv[1], "zip", sys.argv[2])' \
    "dist/$name-$version-$(basename "$platform")" "$platform"
done
"$GODOT" --headless -s res://tools/write_sbom.gd </dev/null | sed -n '/^{/,$p' >"dist/sbom.cdx.json"
grep -q '"bomFormat"' "dist/sbom.cdx.json"
(cd dist && sha256sum -- * >SHA256SUMS)
cat dist/SHA256SUMS
