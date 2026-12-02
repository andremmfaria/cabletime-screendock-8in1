#!/bin/bash
# Sets the workspace version in one place.
# usage: deploy/set-version.sh X.Y.Z
# Rewrites `version` under [workspace.package] and the `version` of every path entry under
# [workspace.dependencies] in src/Cargo.toml, so members (which use `version.workspace = true`) and
# path dependencies stay equal. Prints the manifest lines it changed. Cargo.lock is not committed.
set -euo pipefail

version=${1:?usage: set-version.sh X.Y.Z}
if ! [[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "not a plain X.Y.Z version: $version" >&2
    exit 2
fi

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
manifest=$root/src/Cargo.toml
[ -f "$manifest" ] || { echo "missing $manifest" >&2; exit 1; }

before=$(cat "$manifest")
python3 - "$manifest" "$version" <<'PY'
import re
import sys

path, version = sys.argv[1], sys.argv[2]
out, section, seen = [], None, False
for line in open(path).read().split("\n"):
    header = re.match(r"^\[(.+)\]\s*$", line)
    if header:
        section = header.group(1)
    elif section == "workspace.package" and re.match(r'^version\s*=\s*"', line):
        line = re.sub(r'"[^"]*"', f'"{version}"', line, count=1)
        seen = True
    elif section == "workspace.dependencies" and re.search(r"\bpath\s*=", line):
        line = re.sub(r'(\bversion\s*=\s*)"[^"]*"', rf'\1"{version}"', line, count=1)
    out.append(line)
if not seen:
    sys.exit("no version under [workspace.package] in " + path)
open(path, "w").write("\n".join(out))
PY
after=$(cat "$manifest")
if [ "$before" = "$after" ]; then
    echo "version already $version"
else
    diff <(printf '%s\n' "$before") <(printf '%s\n' "$after") | grep '^[<>]' || true
fi
