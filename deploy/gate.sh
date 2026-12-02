#!/bin/bash
# Runs the gate set: format, clippy per feature set, tests, the two builds and the layer check.
# usage: deploy/gate.sh
#   GATE_ROOT   directory that holds the workspace manifest or the crate manifest
#               (default: src/Cargo.toml when it is a workspace, otherwise src/screendockd)
#   GATE_LOGS   directory for the full output of every command (default: a temporary directory)
#   BASELINE    when set, deploy/check-test-names.sh runs against this directory after the tests
# Prints one line per command with the elapsed seconds, stops at the first failure and prints the
# tail of its output. Ends with `gate ok` when everything passed.
set -uo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
repo=$(cd "$here/.." && pwd)

if [ -n "${GATE_ROOT:-}" ]; then
    root=$GATE_ROOT
elif grep -qs '^\[workspace\]' "$repo/src/Cargo.toml"; then
    root=$repo/src
else
    root=$repo/src/screendockd
fi
cd "$root" || exit 1

export SCREENDOCK_REQUIRE_XVFB=1 SCREENDOCK_REQUIRE_XORG=1 SCREENDOCK_REQUIRE_SWAY=1
export SCREENDOCK_REQUIRE_MUTTER=1 SCREENDOCK_REQUIRE_FFMPEG=1

logs=${GATE_LOGS:-$(mktemp -d)}
mkdir -p "$logs"
n=0

step() { # step <command...>
    n=$((n + 1))
    local log="$logs/$n.log" start rc
    start=$(date +%s)
    "$@" >"$log" 2>&1
    rc=$?
    printf '%2d | rc=%d | %4ds | %s\n' "$n" "$rc" "$(($(date +%s) - start))" "$*"
    if [ "$rc" -ne 0 ]; then
        tail -n 40 "$log"
        rm -rf target/debug/incremental
        echo "gate failed at step $n, full output in $log"
        exit 1
    fi
}

if grep -qs '^\[workspace\]' Cargo.toml; then
    pkg=(-p screendockd)
    link=(-p screendock-link)
    cap=(-p screendock-capture)
    kit=(-p screendock-testkit)
    ctl=(-p screendockctl)
    all=(--workspace)
    both=(--features screendockd/encode-ffmpeg,screendockd/capture-wayland,screendock-link/encode-ffmpeg)
else
    pkg=()
    link=()
    cap=()
    kit=()
    ctl=()
    all=()
    both=(--features encode-ffmpeg,capture-wayland)
fi

step cargo fmt --all --check
step cargo clippy "${all[@]}" --all-targets -- -D warnings
step cargo clippy "${link[@]}" --all-targets --features encode-ffmpeg -- -D warnings
step cargo clippy "${cap[@]}" --all-targets --features capture-wayland -- -D warnings
step cargo clippy "${pkg[@]}" --all-targets --no-default-features -- -D warnings
step cargo clippy "${pkg[@]}" --all-targets --features encode-ffmpeg -- -D warnings
step cargo clippy "${pkg[@]}" --all-targets --features capture-wayland -- -D warnings
step cargo clippy "${pkg[@]}" --all-targets --features encode-ffmpeg,capture-wayland -- -D warnings
step cargo test "${all[@]}"
step cargo test "${all[@]}" "${both[@]}"
step cargo build "${link[@]}"
step cargo build "${cap[@]}"
step cargo build "${kit[@]}"
step cargo build "${ctl[@]}"
step cargo build "${pkg[@]}" --no-default-features
step cargo build --release "${pkg[@]}" --features encode-ffmpeg,capture-wayland
step cargo build --release "${ctl[@]}"
step "$here/check-layers.sh"
if grep -qs '^\[workspace\]' Cargo.toml; then
    step "$here/check-trees.sh"
fi
if [ -n "${BASELINE:-}" ]; then
    step "$here/check-test-names.sh" "$BASELINE"
fi

rm -rf target/debug/incremental
echo "gate ok"
