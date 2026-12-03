# Hub work: review synthesis

This note stands alone. It summarises three review rounds over the plan to split the `screendockd` crate into a cargo workspace and add a native multiplatform hub application that drives the dock directly. Overall verdict: pass with fixes, all clear-cut fixes applied. The user has since decided every item of the register except three that stay open: Q2 (how the Windows host is reached), Q3 (whether a Mac with the dock is available) and Q4 (the idle CPU bar for the hidden hub window, to be confirmed by measurement). The plan can start at stage 1 now and stage 2 is no longer waiting on answers.

## What was reviewed

- `hub-architecture-plan.md`: the design (crate layout, dependency rules, seams, hub design, risks, staging).
- `hub-ui-toolkits.md`: toolkit research behind the choice of egui with tray-icon.
- `hub-implementation-plan.md`: the plan (ground rules, decisions D1 to D11, stages 1 to 6, risks R1 to R39, file to crate mapping).
- Review notes: `review-notes-hub-round1.md` and `review-notes-hub-round2.md`.
- Companion file: `hub-decisions-register.md` records every decision with options, the suggested default, the user's answer and the tasks that change.

No source code was touched by any round. Nothing about Windows or macOS hardware is verified.

## Round by round

| Round | Aspect | Verdict | Counts | Major outcome |
|---|---|---|---|---|
| 1 | Technical accuracy: every claim checked against the repo and external sources | pass with fixes | 71 rows: 51 verified, 16 fixed, 4 unverifiable; 4 judgment calls | Wrong test count (379 became about 367), wrong test names, wrong frame pixel format (Bgra8888 became Rgba8888), wrong claim about which tests use a function, wrong cargo-generate-rpm workflow, missing files in the ctl removal sweep, a date in the plan |
| 2 | Completeness and soundness: gaps, ordering, risky approaches | pass with fixes | 27 findings: 2 blocker, 12 major, 13 minor; 7 judgment calls | Added the missing capture factory cut (C12), a real proof of no behaviour change (wire record, `--help`, parity rule), an install and upgrade check, the persistence task, the close-to-tray session matrix and `--background`, a fix to the idle CPU bar, masking of daemon units during hardware tests |
| 3 | Cohesion across the three documents and the notes | pass with fixes | 25 fixed, 4 left (below) | Design brought in line with the plan, defaults marked as proposed, decisions consolidated, stale numbers and line references corrected |

## Round 3 cohesion fixes

Design (`hub-architecture-plan.md`):
- Pipeline part names now match the plan (`state.rs`, `dock.rs`; the frame source and encoder are ports, not pipeline files).
- `display_info` moved from the capture column to the link column (matches decision D5).
- The "no Linux-only dependencies" rule now reads "no unconditional Linux-only dependencies" with target gated ones allowed (matches decision D3).
- Close-to-tray now carries the run modes `--background` and `--headless`, the Wayland hide caveat, the no-tray fallback, the merged but unmeasured upstream fix, and the refusal to run next to the daemon.
- Hub config file location, `format_version` and sections added.
- GPU added to the goal list; capture `watch.rs`, display `facts`, capture `app/pipeline.rs`, daemon `cli/` and `utils/`, ctl `utils/` and widgets `utils/` files added to the tree.
- The preview claim now says "the bitmap handed to the encoder" with the lossy decode caveat.
- A risk about two owners of the dock added; the Staging section now matches the six plan stages and says version numbers live only in the plan.

Toolkit note (`hub-ui-toolkits.md`):
- Summary, tradeoffs and confidence lines updated for the Wayland hide caveat, the no-tray fallback and `--background`.
- "Core crate" changed to the `editor/` module of the hub, matching the design.
- The medium confidence line now names what was read (PR text, issue and PR state, changelog), not just the PR text.

Plan (`hub-implementation-plan.md`):
- Defaults marked as proposed and pending user confirmation (decisions table and rule 10 license wording); the user has since decided them and the plan now reads "decided".
- Stage overview batch counts corrected for stages 4, 5 and 6.
- The editor core tasks depended on the widgets task but live in the hub crate created later; the dependency is now the hub skeleton task.
- Traceability rows added or corrected for D5, D3, pipeline parts, run modes, coexistence and config; the `display_info` row no longer contradicts D5.
- A new section collects the open questions and judgment calls with one proposed default each; the question numbers Q1, Q2 and Q4 did not exist in the plan text and were collected from assumptions already stated there (Q3 was already present).
- The decision recording task and the handoff now point at the decisions register.

Review notes:
- Round 1: a plan line reference that had gone stale (156 became 158), a pointer to later dispositions, and a correction that only the design (not the toolkit note) used the Linux-only wording.
- Round 2: the severity counts did not match its own table (11 and 14 became 12 and 13), one line range was one line short, and the hand-off list is now marked resolved.
- Round 2 line references to the plan were re-checked against the current text and are all still correct; round 3 added no lines above the traceability table.

Left (needs the user or is acceptable as is):
- Dates: `hub-ui-toolkits.md` still carries 54 release and research dates as evidence (register item X2).
- The `--probe` hub subcommand (Windows probe task) and the reduced hub control key set (`bitrate`, `keyframe-interval`, `fps`) have no line in the design. They are small and tied to approved goals, so they were flagged, not removed.
- The hub plan's helper scripts and research notes (`gate.sh`, `check-layers.sh`, move plan, close-to-tray note) are infrastructure with no design element; judged acceptable scope, not creep.
- Toolkit claim that a glow renderer is lighter than wgpu rests on one anecdote; task 4.1 measures it.

## Systemic problems (recurred across rounds)

1. Documents drift when one is edited. The design, plan and toolkit note each changed after being written, and the others were not updated: pipeline names, where `display_info` lives, the dependency rule wording, close-to-tray details, GPU in the widget list. Rounds 1, 2 and 3 each found a new instance. Lesson: any later plan edit needs a same commit pass over the design and the traceability table.
2. Numbers and references go stale after edits: test counts, commit and batch counts, severity counts, line references. Found in rounds 1, 2 and 3. Lesson: derive counts from the table in code and re-check references after the last edit.
3. Claims stronger than evidence: "the second to start exits", "exact bitmap sent to the dock", "optional" proof of no behaviour change, tool behaviours assumed from memory. Found in rounds 1 and 2. Lesson: each acceptance line should name the observation that proves it.
4. Defaults presented as decisions: choices that belong to the user (lock mechanism, package split, ctl removal) were written as plan text. Found in rounds 2 and 3. They were marked as proposed, gathered in the register and have since been decided by the user.

Isolated problems (single occurrences): wrong test names and counts, the pixel format, the missing capture factory cut, the date in the plan, the stale hidapi handle sharing concern, the dependency between the editor tasks and the hub crate.

## Still unverified or needing real hardware

- The panel result of the split daemon (task H2.1) and of the hub (H3.1 to H3.3, H4.1, H4.2).
- Windows: `hidapi` report sizes and id prefix, the split between control and video interfaces, handle sharing between the reader and the heartbeat writer, removal of the vendor driver, Media Foundation encoder availability and output, hide to tray CPU use, media session API.
- macOS: hardware path, VideoToolbox output conversion, HID permission prompts, now playing.
- Tooling assumptions checked only by CI or the first run: `cargo-deb` and `cargo-generate-rpm` workspace asset paths, `cargo package --workspace` on the installed cargo, feature flags combined with `--workspace`.
- Upstream: eframe hide behaviour and Wayland hide on the pinned versions, `sysinfo` having no GPU API, egui per frame texture cost, real screen reader quality, Slint license compatibility (a legal question).
- Behaviour of a daemon started after the hub with the decided exclusive lock in link's `hidraw` open (H3.1 records what is observed), suspend and resume survival, and the effect of every pushed batch creating a public release.

## Prioritised actions

1. Commit the documents (version 2.0.0) and record the decided answers in the move plan (tasks 1.2 and 1.3 are one commit, version 2.0.1).
2. Run stage 1 (read only audit, two markdown commits), confirming cuts C1 to C12 with file and line evidence.
3. Run stage 2 batch by batch on main; the dock smoke test (H2.1) is mandatory before stage 3 (decided).
4. Run the close-to-tray prototype early in stage 4 (it needs the user's desktop session and the Windows host) because it fixes the window design.
5. Treat all Windows and macOS work as probes first; replan stage 5 after its first task.
6. Keep the design, plan and traceability table in step after every later edit.

## Decisions recorded (full detail in `hub-decisions-register.md`)

Decided by the user, answers in conversation:
1. Single owner of the dock: one advisory exclusive `flock` inside link's hidraw open, shared by daemon and hub. A small deliberate daemon behaviour change, shown to the user as a deviation from "no behaviour change".
2. D1: `screendockd ctl` is removed outright with no stub. Existing scripts fail with an unrecognized subcommand error, a deliberate deviation.
3. D7: `/usr/bin/screendockctl` ships inside the `screendockd` package (deb and rpm), no separate `screendockctl` package. The hub only Recommends `screendockd`, keeps its own rule file `99-screendock-hub.rules`, and `screendockctl` can drive the hub through the hub control socket when both are installed.
4. H2.1: the panel smoke test of the split daemon is mandatory before stage 3.
5. D8: all development on main, one normal push per batch, rollback by reverting the range with a higher version.
6. The rest take the register's suggested defaults: D2 to D6, D9 to D11, `systemctl mask` documented for installed daemon units, second launch opens settings over the hub control socket, Q1 (no cap, ladder starting at 2.0.0), J3 wording (a), X1 (a), X2 (a).

Version ladder: 2.0.0 adds the documents, 2.0.1 is the move plan commit, stage 2 runs 2.1.0 to 2.1.12, stage 3 2.2.x, stage 4 2.3.x, stage 5 2.4.x, stage 6 2.5.x.

Still open:
1. Q2: how the Windows host is reached (default: the method in `windows-host-access-session.md`, falling back to the user running the probe).
2. Q3: whether a Mac with the dock is available (default: no, stage 6 stays unstarted).
3. Q4: the idle CPU bar for the hidden hub window (default: under 3 percent of one core above the same hub run `--headless`, to be confirmed by measurement on the prototype).
