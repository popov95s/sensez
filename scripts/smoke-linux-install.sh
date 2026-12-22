#!/usr/bin/env bash
#
# Install the release wheel in a container and scan one file per language.
#
# Usage: scripts/smoke-linux-install.sh <python image> <wheel dir>

set -euo pipefail

usage="usage: smoke-linux-install.sh <python image> <wheel dir>"
image="${1:?$usage}"
wheels="$(cd "${2:?$usage}" && pwd)"

docker run --rm -i -v "$wheels:/wheels:ro" "$image" sh -eu <<'CONTAINER'
pip install --quiet --root-user-action=ignore --no-index --find-links /wheels sensez
mkdir /project
printf 'export const double = (x: number) => x * 2;\n' > /project/a.ts
printf 'export function triple(x) { return x * 3; }\n' > /project/b.js
printf 'def half(x):\n    return x / 2\n' > /project/c.py
printf 'pub fn negate(x: i32) -> i32 { -x }\n' > /project/d.rs
sensez noze /project --json --fail-on must_fix > /tmp/report.json
python -c 'import json; n = json.load(open("/tmp/report.json"))["meta"]["analyzed_files"]; assert n == 4, n'
CONTAINER
echo "ok: $image"
