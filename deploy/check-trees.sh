#!/bin/bash
# Checks the normal dependency trees of the workspace crates.
# usage: deploy/check-trees.sh   (run from the workspace root, or let it change into src/)
#   The test support crate is a dev-dependency only: no shipped crate may list it in its normal tree.
#   The link crate and the control client hold none of the Linux only crates, and libc only through
#   the unix tables.
# Exit status 0 when every tree is clean, 1 with the offending lines otherwise.
set -uo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
cd "$here/../src" || exit 1
fail=0

for crate in screendock-link screendockd screendockctl; do
    [ -d "$crate" ] || continue
    if cargo tree -p "$crate" -e normal --all-features -f '{p}' | grep -E 'screendock-testkit v'; then
        echo "the normal tree of $crate lists the test support crate"
        fail=1
    fi
done

for crate in screendock-link screendockctl; do
    [ -d "$crate" ] || continue
    for target in x86_64-unknown-linux-gnu x86_64-pc-windows-msvc; do
        if cargo tree -p "$crate" -e normal --all-features --target "$target" -f '{p}' |
            grep -E '(x11rb|rustix|memmap2|signal-hook|zbus|pipewire|ashpd) v'; then
            echo "$crate pulls a Linux only crate for $target"
            fail=1
        fi
    done
    if cargo tree -p "$crate" -e normal --target x86_64-pc-windows-msvc -f '{p}' | grep -E '(^| )libc v'; then
        echo "$crate pulls libc for Windows"
        fail=1
    fi
done

# The test support crate keeps the Linux only crates behind its Linux target table.
if cargo tree -p screendock-testkit -e normal --target x86_64-pc-windows-msvc -f '{p}' |
    grep -E '(x11rb|rustix|memmap2|signal-hook|zbus|pipewire|ashpd) v'; then
    echo "the test support crate pulls a Linux only crate for Windows"
    fail=1
fi
exit $fail
