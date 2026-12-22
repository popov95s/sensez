#!/usr/bin/env bash
#
# Fill the native npm packages with the binaries from the release wheels.
# Linux packages take the static musl binary, which runs on every distribution.
#
# Usage: scripts/stage-npm-packages.sh <wheel dir> <output dir>

set -euo pipefail

usage="usage: stage-npm-packages.sh <wheel dir> <output dir>"
wheels="${1:?$usage}"
out="${2:?$usage}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

wheel_tag() {
  case "$1" in
    sensez-darwin-arm64) echo "macosx_*_arm64" ;;
    sensez-darwin-x64) echo "macosx_*_x86_64" ;;
    sensez-linux-arm64-gnu) echo "musllinux_*_aarch64" ;;
    sensez-linux-x64-gnu) echo "musllinux_*_x86_64" ;;
    *) echo "no wheel mapped to npm package $1" >&2; return 1 ;;
  esac
}

for package in $(node -p "Object.keys(require('$root/npm/package.json').optionalDependencies).join(' ')"); do
  tag="$(wheel_tag "$package")"
  wheel="$(find "$wheels" -name "sensez-*-$tag.whl")"
  [ -f "$wheel" ] || { echo "expected one wheel for $tag, found: ${wheel:-none}" >&2; exit 1; }
  mkdir -p "$out/$package/bin"
  cp "$root/npm/platform/$package/package.json" "$root/LICENSE" "$out/$package/"
  unzip -p "$wheel" '*.data/scripts/sensez' > "$out/$package/bin/sensez"
  chmod 755 "$out/$package/bin/sensez"
done
