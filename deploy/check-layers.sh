#!/bin/bash
# Checks the layer rules of docs/architecture.md with a search for forbidden `crate::` imports.
# usage: deploy/check-layers.sh [crate-dir...]
#   Without arguments every directory under src/ that holds a Cargo.toml and a src directory is checked.
# Test only imports are allowed in an explicit list of files, and only below the first `#[cfg(test)]`
# line of the file (the whole file for the session unit tests, which are a test module of their own).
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
        case "$allowed" in
        core/session/tests.rs) return 0 ;;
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
    # Layers, lowest first: utils, protocol, ports, core, adapters, app, cli. tools and testing are satellites.
    rule "$root" utils 'crate::(protocol|ports|core|adapters|app|cli|tools|testing)\b'
    rule "$root" protocol 'crate::(ports|core|adapters|app|cli|tools|testing)\b'
    rule "$root" ports 'crate::(core|adapters|app|cli|tools|testing)\b'
    rule "$root" core 'crate::(adapters|app|cli|tools|testing)\b' core/session/tests.rs
    rule "$root" adapters 'crate::(core|app|cli)\b'
    rule "$root" app 'crate::(adapters|cli)\b'
    rule "$root" tools 'crate::adapters\b' tools/bench.rs tools/heartbeat_loop.rs tools/validation.rs
    rule "$root" testing 'crate::(core|app|cli)\b'

    # Boundaries of the crates that are cut out of the daemon: the link side directories must not reach
    # the capture side. Every rule is a no-op until its directory exists.
    # The rules start once the frame source port exists, because the encoders read frames through it.
    [ -f "$root/src/ports/frame_source.rs" ] || continue
    link_bound='crate::(adapters::(capture|display)|ports::(capture|display|command)|core::(reconfig|display_policy)|app)\b'
    rule "$root" protocol "$link_bound"
    rule "$root" core/session "$link_bound"
    rule "$root" adapters/transport "$link_bound"
    rule "$root" adapters/encode "$link_bound"
    rule "$root" adapters/control "$link_bound"
    # The stream size watch still reports through the command channel, so the pipeline may name
    # `ports::command` and `ports::display` until the watch leaves it.
    pipeline_bound='crate::(adapters::(capture|display)|ports::(capture)|core::(reconfig|display_policy)|app)\b'
    rule "$root" pipeline "$pipeline_bound"
    for f in transport encode control frame_source; do
        [ -f "$root/src/ports/$f.rs" ] || continue
        if grep -nE "$link_bound" "$root/src/ports/$f.rs" >/dev/null; then
            echo "layer violation: ${root#"$repo"/}/src/ports/$f.rs"
            grep -nE "$link_bound" "$root/src/ports/$f.rs"
            fail=1
        fi
    done
    if [ -f "$root/src/core/keyframe.rs" ] && grep -nE "$link_bound" "$root/src/core/keyframe.rs" >/dev/null; then
        echo "layer violation: ${root#"$repo"/}/src/core/keyframe.rs"
        fail=1
    fi
    if [ -d "$root/src/adapters/capture" ]; then
        for f in source watch; do
            [ -f "$root/src/adapters/capture/$f.rs" ] || continue
            if grep -nE 'crate::(app|cli)\b' "$root/src/adapters/capture/$f.rs" >/dev/null; then
                echo "layer violation: ${root#"$repo"/}/src/adapters/capture/$f.rs"
                fail=1
            fi
        done
    fi
    # The editor core of the hub stays free of the UI toolkit.
    if [ -d "$root/src/editor" ] && grep -rnE '\b(egui|eframe)\b' "$root/src/editor" --include='*.rs' >/dev/null; then
        echo "layer violation: UI toolkit named under ${root#"$repo"/}/src/editor"
        grep -rnE '\b(egui|eframe)\b' "$root/src/editor" --include='*.rs'
        fail=1
    fi
done

exit $fail
