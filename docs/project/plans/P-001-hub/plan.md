# P-001 Multiplatform hub

Status: approved, legacy
Approved by owner: 2026-12-02 (UTC), approval predates this plan.md; recorded here as part of the 2026-12-03 docs migration
Related: implementation.md (the approved task plan), hub-architecture-plan.md, hub-move-plan.md, hub-ui-toolkits.md, decisions-register.md, review-notes/

## Why

The dock only mirrors the host desktop today through a virtual monitor and screen capture. The owner wants a dedicated screen on the dock driven by a native multiplatform application (the hub) with user-configured widgets, so the dock stops depending on a virtual display at all, and the daemon can eventually run on Windows and macOS.

## What

Turn the single `screendockd` crate into a cargo workspace (`screendock-link`, `screendock-capture`, `screendock-widgets`, `screendock-hub`), then build a headless hub engine, an editor core, an egui view and a tray on Linux, and only then port to Windows and macOS. The existing Linux mirror daemon keeps its behaviour apart from two deliberate changes recorded in decisions-register.md: removing the `ctl` subcommand in favour of the separate `screendockctl` binary, and taking an exclusive lock on the dock device so daemon and hub cannot both write to it. The full task breakdown, stages, gates and risk list live in implementation.md, written and reviewed before this plan.md existed; this file summarizes the plan for the new docs layout and does not restate its tasks.

## Scope: offline-first Windows and macOS

Since 2026-12-03 (D-015), Windows and macOS work is offline-first: everything that compiles, lints or tests without live hardware or a VM runs now, including on the windows-latest and macos-latest hosted CI runners, and a Windows VM and a macOS VM (or real hosts) are provisioned only after the Linux hub is validated on the real dock in stage 4. This does not add or remove work, it only resequences stage 5 (2.4.x) and stage 6 (2.5.x) so the parts that never needed a dock stop waiting on one; the task breakdown for this resequencing lives in remaining-tasks.md, not here.

## How we know it worked

Each stage closes only when its gate set is green (fmt, clippy sets, both test runs, no-default-features and release builds, the layer check) and the test-name parity check in implementation.md passes against the stage 1 baseline. The implementation plan's own acceptance text per stage is the source of truth; this plan does not duplicate it. Remaining open tasks, if any, belong in remaining-tasks.md next to this plan, not in this file.

## Monitoring

None needed. The hub and the daemon are desktop applications a user runs locally; there is no server, no alert pipeline and no dashboard to wire up. Operational health is observed by running the application and by the gate set above, not by a monitoring panel.

## Links

- implementation.md: the approved, detailed task plan (stages, tasks, gates, risks R1 to R45, traceability, appendices). Kept unmodified from its original authoring.
- hub-architecture-plan.md: the workspace and crate design this plan targets.
- hub-move-plan.md: the file-by-file move plan for splitting the existing crate.
- hub-ui-toolkits.md: the UI toolkit research behind the egui plus tray-icon choice.
- decisions-register.md: every owner decision for this work, with options and consequences.
- review-notes/: the two implementation plan review rounds and their synthesis.
