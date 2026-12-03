#!/bin/bash
# Checks the layer rules of docs/project/reference/architecture/architecture.md with a search for forbidden `crate::` imports.
# usage: deploy/check-layers.sh [crate-dir...]
#   Without arguments every directory under src/ that holds a Cargo.toml and a src directory is checked.
# Test only imports are allowed in an explicit list of files, and only below the first `#[cfg(test)]`
# line of the file.
# Exit status 0 when no forbidden import is found, 1 with the offending lines otherwise.
set -uo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
repo=$(cd "$here/.." && pwd)
fail=0

if [ "$#" -gt 0 ]; then
    roots=("$@")
else
    roots=()
    for d in "$repo"/src/*/; do
        [ -f "$d/Cargo.toml" ] && [ -d "$d/src" ] && roots+=("${d%/}")
    done
fi

# test_only <file> <line> <allowed-file-suffix...>: succeeds when the match is an allowed test import.
test_only() {
    local file=$1 line=$2
    shift 2
    local allowed
    for allowed in "$@"; do
        case "$file" in
        *"/$allowed") ;;
        *) continue ;;
        esac
        local first
        first=$(grep -n '#\[cfg(test)\]' "$file" | head -1 | cut -d: -f1)
        if [ -n "$first" ] && [ "$line" -gt "$first" ]; then return 0; fi
    done
    return 1
}

# rule <root> <directory relative to src> <forbidden regex> [allowed test only files...]
rule() {
    local root=$1 dir=$2 pattern=$3
    shift 3
    [ -d "$root/src/$dir" ] || return 0
    local hit file rest line
    while IFS= read -r hit; do
        [ -n "$hit" ] || continue
        file=${hit%%:*}
        rest=${hit#*:}
        line=${rest%%:*}
        if [ "$#" -gt 0 ] && test_only "$file" "$line" "$@"; then continue; fi
        echo "layer violation: ${hit#"$repo"/}"
        fail=1
    done < <(grep -rnE "$pattern" "$root/src/$dir" --include='*.rs' 2>/dev/null)
}

for root in "${roots[@]}"; do
    # Layers, lowest first: utils, protocol, ports, core, adapters, app, cli. tools is a satellite.
    rule "$root" utils 'crate::(protocol|ports|core|adapters|app|cli|commands|tools)\b'
    rule "$root" protocol 'crate::(ports|core|adapters|app|cli|tools)\b'
    rule "$root" ports 'crate::(core|adapters|app|cli|tools)\b'
    rule "$root" core 'crate::(adapters|app|cli|tools)\b'
    rule "$root" adapters 'crate::(core|app|cli)\b'
    rule "$root" app 'crate::(adapters|cli)\b'
    rule "$root" tools 'crate::adapters\b' tools/bench.rs tools/heartbeat_loop.rs tools/validation.rs

    # Boundaries between the crates: the link crate and the control client hold nothing that only builds on Linux, so their
    # manifests must not name the capture side dependencies, the capture crate, the daemon or a later crate, and `libc`
    # may only appear in the `cfg(unix)` table.
    if [ "$(basename "$root")" = screendock-link ] || [ "$(basename "$root")" = screendockctl ]; then
        if grep -nE '^(x11rb|rustix|memmap2|signal-hook|zbus|pipewire|ashpd|tokio|screendockd|screendock-capture)[[:space:]]*=' "$root/Cargo.toml"; then
            echo "layer violation: ${root#"$repo"/}/Cargo.toml names a dependency the crate must not have"
            fail=1
        fi
        if awk '/^\[/ { unix = ($0 == "[target.\x27cfg(unix)\x27.dependencies]") } /^libc[[:space:]]*=/ && !unix { bad = 1 } END { exit !bad }' "$root/Cargo.toml"; then
            echo "layer violation: ${root#"$repo"/}/Cargo.toml lists libc outside the cfg(unix) table"
            fail=1
        fi
        if grep -rnE '\b(screendockd|screendock_capture)::' "$root/src" "$root/tests" --include='*.rs' >/dev/null 2>&1; then
            echo "layer violation: ${root#"$repo"/} names a crate above it"
            grep -rnE '\b(screendockd|screendock_capture)::' "$root/src" "$root/tests" --include='*.rs'
            fail=1
        fi
    fi
    # The capture crate sits on the link crate: it never names the daemon or the control client.
    if [ "$(basename "$root")" = screendock-capture ]; then
        if grep -nE '^(screendockd|screendockctl)[[:space:]]*=' "$root/Cargo.toml"; then
            echo "layer violation: ${root#"$repo"/}/Cargo.toml names a crate above the capture crate"
            fail=1
        fi
        if grep -rnE '\bscreendockd::' "$root/src" "$root/tests" --include='*.rs' >/dev/null 2>&1; then
            echo "layer violation: ${root#"$repo"/} names the daemon crate"
            grep -rnE '\bscreendockd::' "$root/src" "$root/tests" --include='*.rs'
            fail=1
        fi
    fi
    # The widget library and the hub draw their own frames: they never name the capture crate.
    if [ "$(basename "$root")" = screendock-widgets ] || [ "$(basename "$root")" = screendock-hub ]; then
        if grep -nE '^screendock-capture[[:space:]]*=' "$root/Cargo.toml" ||
            grep -rnE '\bscreendock_capture::' "$root/src" "$root/tests" --include='*.rs' 2>/dev/null; then
            echo "layer violation: ${root#"$repo"/} names the capture crate"
            fail=1
        fi
    fi
    # The test support crate sits beside the others: it names the link crate, and the capture crate
    # only as an optional dependency behind its `linux-display` feature. The Linux only crates it
    # uses for the display helpers stay inside a target table.
    if [ "$(basename "$root")" = screendock-testkit ]; then
        if grep -nE '^(screendockd|screendockctl)[[:space:]]*=' "$root/Cargo.toml"; then
            echo "layer violation: ${root#"$repo"/}/Cargo.toml names a crate the test support crate must not have"
            fail=1
        fi
        if grep -E '^screendock-capture[[:space:]]*=' "$root/Cargo.toml" | grep -qv 'optional = true'; then
            echo "layer violation: ${root#"$repo"/}/Cargo.toml names the capture crate without making it optional"
            fail=1
        fi
        if awk '/^\[/ { target = ($0 ~ /^\[target\./) } /^(x11rb|rustix|memmap2|signal-hook|zbus|pipewire|ashpd|tokio)[[:space:]]*=/ && !target { bad = 1 } END { exit !bad }' "$root/Cargo.toml"; then
            echo "layer violation: ${root#"$repo"/}/Cargo.toml lists a Linux only crate outside a target table"
            fail=1
        fi
    fi
    # The editor core of the hub stays free of the UI toolkit.
    if [ -d "$root/src/editor" ] && grep -rnE '\b(egui|eframe)\b' "$root/src/editor" --include='*.rs' >/dev/null; then
        echo "layer violation: UI toolkit named under ${root#"$repo"/}/src/editor"
        grep -rnE '\b(egui|eframe)\b' "$root/src/editor" --include='*.rs'
        fail=1
    fi
done

exit $fail
