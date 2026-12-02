#!/bin/bash
# Compares the test function names of the current tree with a recorded baseline.
# usage: deploy/check-test-names.sh <baseline-dir> [added-name...]
#   The baseline directory holds tests-default.txt, tests-features.txt and tests-nodefault.txt: sorted
#   test function names with the module path dropped, duplicates kept (a multiset), one per line.
#   Names given after the directory are the additions the change is expected to make.
# Prints every missing name and every added name per feature set. Exit status 1 when a name is missing
# or when the added names differ from the expected ones.
set -uo pipefail
export LC_ALL=C
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
repo=$(cd "$here/.." && pwd)
base=${1:?usage: check-test-names.sh <baseline-dir> [added-name...]}
shift

if [ -n "${GATE_ROOT:-}" ]; then
    root=$GATE_ROOT
elif grep -qs '^\[workspace\]' "$repo/src/Cargo.toml"; then
    root=$repo/src
else
    root=$repo/src/screendockd
fi
cd "$root" || exit 1

expected=$(printf '%s\n' "$@" | sed '/^$/d' | sort)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fail=0

if grep -qs '^\[workspace\]' Cargo.toml; then
    all=(--workspace)
    both=(--features screendockd/encode-ffmpeg,screendockd/capture-wayland,screendock-link/encode-ffmpeg)
    none=(--no-default-features)
else
    all=()
    both=(--features encode-ffmpeg,capture-wayland)
    none=(--no-default-features)
fi

names() { grep -E ': test$' | sed -E 's/: test$//; s/^.*:://' | sort; }

check() { # check <label> <baseline-file> <cargo test args...>
    local label=$1 file=$2
    shift 2
    cargo test "$@" -- --list --format terse 2>/dev/null | names >"$tmp/$label.now"
    comm -23 "$base/$file" "$tmp/$label.now" >"$tmp/$label.missing"
    comm -13 "$base/$file" "$tmp/$label.now" >"$tmp/$label.added"
    echo "$label: $(wc -l <"$tmp/$label.now") tests, baseline $(wc -l <"$base/$file")"
    sed "s/^/  missing: /" "$tmp/$label.missing"
    sed "s/^/  added: /" "$tmp/$label.added"
    if [ -s "$tmp/$label.missing" ]; then fail=1; fi
    printf '%s\n' "$expected" | sed '/^$/d' >"$tmp/$label.expected"
    if ! diff -q "$tmp/$label.added" "$tmp/$label.expected" >/dev/null; then
        echo "  added names differ from the expected ones for $label"
        fail=1
    fi
}

check default tests-default.txt "${all[@]}"
check features tests-features.txt "${all[@]}" "${both[@]}"
check nodefault tests-nodefault.txt "${all[@]}" "${none[@]}"

if [ "$fail" -eq 0 ]; then echo "test names ok"; fi
exit $fail
