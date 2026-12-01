# Round 2 review notes: completeness and soundness of the hub implementation plan

Scope: whether the plan, if followed, delivers the goal safely: gaps, ordering, internal contradictions, soundness of the risky approaches. Round 1 facts are not re-verified. Line references are to `hub-implementation-plan.md` after this round's edits; round 3 added no lines before the traceability table, so every reference below line 747 is unchanged. Verdict: pass with fixes.

## Disposition of round 1 judgment calls

| Call | Disposition | Recommendation |
|---|---|---|
| J1 undocumented capture coupling (`create_backend` takes `&Config`) | Applied as a gap fix: only one resolution is workable (the factory cannot see the aggregate config after the move), the signature variant is left to task 2.4 | Accept. Cut C12 added (line 99), task 2.4 files and grep extended (lines 271 to 277) |
| J2 coexistence is one directional | Not resolved, acceptance wording made truthful and R31 opened | Accept the gap as real. Recommend one advisory exclusive `flock` taken inside link's hidraw open (both daemon and hub get it, works across users, no runtime dir needed). Alternative: a daemon side probe of a hub lock path; weaker, because it needs `XDG_RUNTIME_DIR` and fails across users. Cost of the recommendation: a small daemon behaviour change (a second opener fails with a clear message), which must be shown to the user as a deviation from "no behaviour change" |
| J3 license list rejects `ffmpeg-next` (WTFPL) | Not resolved (policy choice) | Accept: reword rule 10 to "permissive license compatible with MIT" and list WTFPL and ISC as seen |
| J4 hub rpm needs the ffmpeg requires table | Applied (single sensible answer), task 4.9 line 687 | Accept |

## Findings

| # | Finding | Severity | Action |
|---|---|---|---|
| 1 | No proof of "no behaviour change" beyond test names: nothing compared wire output, `--help` surface or passed counts; parity script spec contradicted itself (module path "last segment pair" in rule 5, "ignores module paths" in 2.5) | blocker | Rule 5 rewritten (multiset of function names plus passed totals, line 40); task 1.1 step 5 records `--help` and a dry run wire record (line 155); stage 2 acceptance extended (line 208) |
| 2 | Cut for `create_backend(&Config)` missing, so task 2.11 cannot compile (J1) | blocker | C12 added, 2.4 extended |
| 3 | Existing installs: no upgrade or install check of the split packages (conffile kept, units, `ExecReload` change, ctl dependency) | major | Parent only task H2.2 added (line 470), in stage 2 acceptance |
| 4 | `screendockd ctl` removal sweep listed only some files; libexec launchers, package scripts, config comments, workflows could still call it | major | Task 2.10 grep sweep (line 410) and 2.13 verify extended |
| 5 | Hub only refuses when daemon is first, acceptance said "second to start exits" | major | Acceptance and 3.6 objective reworded, R31 added (J2) |
| 6 | H3.1 only stopped the daemon units; `98-screendock-system.rules` restarts them on the H3.2 replug, so the test could run two owners and the units were never restored | major | H3.1 masks, H3.3 unmasks (lines 576, 590), R32 |
| 7 | Idle CPU bar of 3 percent cannot hold for the real hub: the encoder alone is tens of percent. Prototype measures a stand-in engine | major | Bar defined as difference from the `--headless` hub (lines 629, 600ff, H4.3) |
| 8 | Preview version counter bumped per rendered frame would repaint forever, defeating the idle bar | major | 4.6 counter advances only on changed bytes (line 667) |
| 9 | Hide on Wayland may be ignored by winit; tray absent leaves the hidden window unreachable; autostart would pop the window at login and start before the graphical session | major | 4.1 session type matrix (625), 4.7 minimize fallback (675), `--background` flag in 4.4 (653) and 4.8 unit ordering (681); R33, R34 |
| 10 | No persistence task: nothing saves, loads, defaults or protects the hub file | major | 3.5 default layout (546), 4.3 `persist.rs` and tests (645), R35 |
| 11 | Reconnect loop opened `HidrawHandle` directly, untestable with the fake dock and Linux bound; permission denied policy referenced by H3.2 but not defined | major | 3.6 opener closure and retry policy (558) |
| 12 | hidapi on Windows: one handle shared by a blocked reader and the heartbeat writer | major | 5.1 requirement and jitter measurement (721), R37 |
| 13 | Native encoder parameters unknown: nothing records what stream the dock accepts | minor | H3.1 ffprobe record (576); 5.4 matches it and checks Media Foundation on the runner (724) |
| 14 | Task 4.1 marked craftsman but needs the user's desktop session and Windows host; blocks batch 4A | major | Owner set to parent, batch header reworded (631, 615) |
| 15 | Ladder has no spare slot but 2.7 says fix forward with 1.7.7, which 2.8 already owns | major | Rule 2 states ladder numbers shift on a fix forward (line 20) |
| 16 | C1 text used `SourceArea` and `SourceTarget` while D4 default keeps `CaptureArea` and `CaptureTarget` | minor | C1 reworded |
| 17 | 5.1 needs 5.2's by hand procedure while 5.2 depends on 5.1 | minor | 5.2 dependency clarified (722) |
| 18 | Stage 3 never says which task grows `gate.sh` and CI for the new crates | minor | 3.1 and 3.5 modify lists (500, 550) |
| 19 | 2.8 did not say the layer script follows moved directories into each crate | minor | 2.8 check-layers text (362) |
| 20 | R27 retirement (cargo tree per feature set) not in task 2.1 | minor | 2.1 step 4 (227) |
| 21 | Tray icon asset arrives in 4.9 but 4.7 needs it | minor | 4.7 embeds `assets/icon.png` |
| 22 | Log target names change with crate names | minor | 1.2 step 6, 2.13, R36 |
| 23 | 3.5 held an unfinished sentence (`HubPipeline: PipelineHandle`?) | minor | Reworded (546) |
| 24 | `core/types.rs` split timing is implicit: 2.4 does not say KeyframeClock and DisplayInfo stay in the one file until 2.8 copies it | minor | None, the 1.2 audit and Appendix A cover it; implementer note |
| 25 | Tasks sized for the batch limit: 2.8, 2.11, 3.2 (renderer, font, goldens, testkit helpers, encode round trip), 4.4 are each heavy; 4.4 to 4.6 already flagged | minor | None; 3.2 is the one without an own batch, suggest the parent watch for truncation |
| 26 | Hub rpm requires (J4), hub deb depends | minor | Applied (687) |
| 27 | Intermediate releases publish per batch; suspend and resume untested | minor | R38, R39 only |

Counts: blocker 2, major 12, minor 13 (27 rows; the counts first written here as 11 and 14 were corrected in round 3 against the table).

## Judgment calls logged (not resolved)

1. Single owner enforcement (J2 plus R31). Suggested: take one advisory exclusive `flock` in link's hidraw open (or on a root-writable `/run/lock` file keyed by the device) so daemon and hub share one mechanism across users. The hub flock in `XDG_RUNTIME_DIR` plus a socket probe is weaker: unset `XDG_RUNTIME_DIR` (ssh, cron, containers), a system daemon socket unreadable by the user, and no protection when the daemon starts second.
2. Installed daemon units versus the hub (R32). The udev rule starts `screendockd-system` on every plug, so a machine with both installed gets two owners on each replug. Suggested: document `systemctl mask` of the three system units in `docs/install.md` and add the shared lock from call 1 so the loser exits instead of corrupting the picture; a package level `Conflicts` is too strong because the daemon stays a supported product.
3. D7 packaging. With `screendockctl` as a separate package that `screendockd` depends on, installing the release asset `screendockd.deb` alone fails (the assets are not in an apt repository). Suggested: ship `/usr/bin/screendockctl` inside the `screendockd` package and let the hub package depend on `screendockd` or bundle its own copy under a different path; fallback is to keep D7 and document installing both files in one command (what H2.2 checks).
4. Hard removal of `screendockd ctl` (D1). Existing scripts and muscle memory break with an "unrecognized subcommand" error. Suggested: keep a stub `ctl` subcommand that prints "moved to screendockctl" and exits 2, removed one ladder minor later; costs one small function and a test.
5. H2.1 mandatory or optional. The goal says no behaviour change in the daemon, and the only panel proof is optional. Suggested: make it required before stage 3 starts (one 10 minute run with the user), because H3.1 failures would otherwise be unattributable between the split and the engine.
6. Reopening the window when the tray is absent or the app is launched twice. The plan's single instance rule makes a second launch refuse; with hide to tray that strands the user. Suggested: the second launch sends "open settings" to the running instance over the hub control socket (a new request in link's control protocol) and then exits 0.
7. License rule (J3) and D3 wording stay as round 1 proposed.

## Soundness notes (no change needed)

- Preview as the pre-encode frame: sound and honestly documented (R14); H4.1 measures the gap.
- Dock owns no virtual monitor: the widgets path avoids capture entirely; the reuse of `core::session` blind handshake is the right call.
- Native encoders: the plan correctly gates on a panel check; the added requirement is only to match the recorded stream parameters.

## Hand-off for round 3 (cross-document; all six items resolved in round 3, see `review-synthesis-hub.md`)

- The architecture doc tree names pipeline parts `frame_source`, `encode`, `dock`; the plan uses `state.rs` and `dock.rs` (the plan states the deviation, the design doc does not).
- Design says `core::display_info` belongs to capture; the plan puts it in link (D5). Check the design text and traceability rows agree.
- The rule wording "no Linux only dependencies" (design, toolkit doc) versus D3 target gated dependencies (already noted in round 1).
- The toolkit doc must carry the `--background` start mode, the Wayland hide caveat and the no-tray fallback if it describes the close to tray design.
- The hub config keys (`format_version`, `[display]`, `[encode]`, `[device]`, `[control]`) should be mirrored wherever the architecture doc describes the hub file.
- Version ladder numbers appear in the architecture doc staging section if at all; they now shift on fix forward commits.
