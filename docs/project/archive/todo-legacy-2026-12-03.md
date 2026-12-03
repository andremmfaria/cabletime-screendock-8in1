# Project todo

Everything left to do on the multiplatform hub work, in order, with what is already done ticked. The authoritative detail for every item is `docs/research/hub-implementation-plan.md` (task numbers below refer to it); the design is `docs/research/hub-architecture-plan.md`. This file is a planning aid and is the exception to the rule that pages under `docs/` carry no plan vocabulary; the stage and task numbers must never appear in source code, comments, tests, config, CI files, scripts, or commit messages. Versions are positions on the ladder (2.0.x stage 1, 2.1.x stage 2, 2.2.x stage 3, 2.3.x stage 4, 2.4.x stage 5, 2.5.x stage 6); a fix forward takes the next free patch and shifts the later numbers.

Legend: `[x]` done, `[ ]` to do, `[~]` started but not verified, `(DOCK)` needs the real panel and the user watching (parent only, never delegated), `(parent)` needs sudo or a desktop session (parent only).

## Standing rules for every task

- [ ] Every commit bumps the version in the Cargo manifest (after the workspace root exists, only `[workspace.package]` in `src/Cargo.toml`, via `deploy/set-version.sh`). Cargo.lock is gitignored, never commit it.
- [ ] Every commit passes the full gate set (`deploy/gate.sh` once it exists) and the test name parity check against the baseline; a pure move never renames or deletes a test.
- [ ] Commit messages are plain imperative sentences; no stage, task, batch, milestone, cut or decision wording anywhere in the repository.
- [ ] One normal push per batch, then verify CI, Tag Release and Package on the final sha. No force push, no history rewrite, all work on main.
- [ ] Heavy commands run on devel with `~/.local/bin/dv -C <dir> <cmd>`; files are edited and git and gh run on vermelho through the `~/workspace` mount.
- [ ] Disk rule: `df -h /` at the start of each task; `rm -rf target/debug/incremental` after each gate set; `rm -rf target/debug` when free space drops under 6 to 8 GB.
- [ ] Delegated batches are 3 to 4 commits at most; moves of a whole crate and new adapters get their own batch; children keep shell commands short and do multi-file edits through a python3 script.
- [ ] Children never run sudo, never touch the dock, never write `re/`; the parent runs those and any DOCK task.

## Done (2026-12-02, second session, versions 2.1.2 to 2.1.14)

- [x] Baseline parity re-checked on devel: the gate with the vermelho baseline is green on faef31d.
- [x] Batch 2A: frame source port (ce3668a, 2.1.2), control sink (815d3a3, 2.1.3), config decoupling (56e8ae7, 2.1.4).
- [x] Batch 2B: pipeline module (4758902, 2.1.5), stream watch wrapper (8c9aefc, 2.1.6), orphan file removal (cf8fa92, 2.1.7). `deploy/check-test-names.sh` now sorts with the C locale.
- [x] Task 2.7: cargo workspace root and CI (ececb78, 2.1.8). CI, Tag Release and Package green.
- [x] Task 2.8: `screendock-link` crate with the dock `flock`, exit status 69 and `RestartPreventExitStatus=69` (391d68d, 2.1.9). Green.
- [x] Tasks 2.9 and 2.10: `screendock-testkit` (140148d, 2.1.10) and `screendockctl` with `screendockd ctl` removed (668a56d, 2.1.11); orphan removal (89dcffc, 2.1.12); fix for the test binary lookup under the split build directory layout (1a8e728, 2.1.13). Green.
- [x] Task 2.11: `screendock-capture` crate (ecaa659, 2.1.14). Gate green locally with parity against the baseline; Tag Release green; CI result not yet seen.
- [x] Parallel lanes L1 to L3 built as standalone crates on devel under `~/workspace/hub-lanes/` (widgets 45 tests, editor 67, sources 14), each committed locally in its own git repo, fmt, clippy and tests green. Not yet in the workspace.
- Versions: later versions in this file shift by the patches used for fixes; the next free patch is 2.1.15. Stage 3 still starts at 2.2.0.

## Done (2026-12-02)

- [x] Devel toolchain checked: rustc, cargo, clippy and rustfmt 1.89 are enough for the gate (no update needed).
- [x] Devel gets what the gate needs: installed `grim`, `gnome-shell`, `pipewire`, `wireplumber`, `dbus-daemon` and `gstreamer1.0-tools` (the sway and Mutter tests fail under the `SCREENDOCK_REQUIRE_*` variables without them).
- [x] Task 2.1 (2.1.0) verified: `deploy/gate.sh` is green on devel (11 steps, about 3 minutes warm) and committed as e5a4dde, "Add a gate script, a layer check and a test name check".
- [x] This todo and `docs/handovers/2026-12-02.md` committed as a docs-only commit at 2.1.1. Version shift: every later version in this file is one higher than written (task 2.2 is 2.1.2, task 2.3 is 2.1.3, and so on, stage 3 starts at 2.2.0 unchanged).

## Done (2026-12-01)

- [x] Researched how to use the dock without a virtual monitor on Windows; concluded that the vendor driver cannot hide it and a custom app speaking the HID protocol directly is the route.
- [x] Chose the architecture: workspace with `screendock-link`, `screendock-capture`, `screendock-widgets`, `screendock-hub`, `screendockd`, `screendockctl`, `screendock-testkit`.
- [x] Researched UI toolkits (`docs/research/hub-ui-toolkits.md`); chose egui (eframe) plus `tray-icon`.
- [x] Wrote the design (`hub-architecture-plan.md`) and updated it for the toolkit and the decisions.
- [x] Wrote the implementation plan (`hub-implementation-plan.md`, about 980 lines) and the decisions register.
- [x] Review round 1, technical accuracy: 51 claims verified, 16 fixed.
- [x] Review round 2, completeness and soundness: 2 blockers, 12 majors, 13 minors, clear ones fixed.
- [x] Review round 3, cohesion: 25 findings fixed, synthesis file written.
- [x] Recorded user decisions: dock lock by `flock`, `screendockd ctl` removed outright, `screendockctl` inside the `screendockd` package, smoke test mandatory, all on main, other defaults accepted.
- [x] Task 1.0 (2.0.0): committed and pushed the design, plan, reviews, register and toolkit notes.
- [x] Task 1.1: baseline recorded on vermelho at 1.6.0 (367, 381 and 351 tests per feature set, help output, two identical wire dry runs, gate green).
- [x] Tasks 1.2 and 1.3 (2.0.1): move plan covering all 127 `.rs` files, with the decisions section; pushed, CI green.
- [x] Decisions on the open points (2.0.2): frame source seam, `write_png` stays in link, `screendockctl` default socket, exit status 69 for a held lock, test stand-in placement, `PipelineKnobs::from_live` cut; pushed, CI and Tag Release green on 9d3535a.
- [x] Moved the repo to `~/workspace/cabletime-screendock-8in1` and removed the old copy.
- [x] Installed the display servers, clang and the ffmpeg and pipewire dev libraries on devel.
- [x] Updated the `cabletime-screendock-dev` skill with the new repo location and the devel build rule.
- [x] Wrote the handover `docs/handovers/2026-12-01.md` and this file.

## Immediate next steps (start here)

- [ ] Check that CI is green on ecaa659 (the run was still queued when the session ended; Tag Release and the release assets for 2.1.14 were fine). If it failed, fix forward with the next patch version.
- [ ] Batch 2G: task 2.12 (2.1.15, packaging move into `src/screendockd/packaging/`) and task 2.13 (2.1.16, documentation sweep). Then verify CI, Tag Release and Package on the final sha and record sha and run ids.
- [ ] H2.1 (DOCK, user watching) before stage 3, and H2.2 (parent, containers).
- [ ] Port the three lane crates from `~/workspace/hub-lanes/{widgets,sources,editor}` (devel) into the workspace as `screendock-widgets` (L1 plus L3 sources, tasks 3.1 to 3.4) and the hub editor module (L2, tasks 4.2 and 4.3). Decisions to settle on the port: the Windows tree check must allow `libc` coming from `sysinfo` (or drop `sysinfo` there); `sysinfo` is pinned to 0.37 for Rust 1.89; the editor's dock limits (snap grid 8 px, fps 1 to 60, bitrate 500 to 20000 kbps, panel sides 64 to 4096) are guesses and must be checked against the real dock; the widgets golden PNGs were only tested on x86_64 Linux.
- [ ] Decide whether `docs/handovers/` and `docs/todo.md` are linked from `docs/README.md`.
- [ ] Run each batch with the commit helper: the file-only child snapshots are applied per commit; verify that no moved or deleted file survives (two batches left orphan files that needed a fix forward commit).

## Stage 2: workspace split on Linux (versions 2.1.x)

Goal: five crates plus testkit and `screendockctl`, every gate green, no behaviour change in `screendockd` except two deliberate changes (the `ctl` removal and the dock lock). Rollback per batch: revert the range with a new, higher version.

### Batch 2A: in-crate decoupling, part one (4 commits, 2.1.0 to 2.1.3)

- [x] Task 2.1 (2.1.0, e5a4dde, local, pushed with the docs commit), gate script, layer check, test name check: `deploy/gate.sh` runs the whole gate set with the five variables and prints one line per command with seconds; `deploy/check-test-names.sh <baseline-dir> [added-name...]` reports missing and added test function names per feature set with the module path dropped; `deploy/check-layers.sh` searches for forbidden `crate::` imports per layer and exits 1 with the offending lines (allowed: the `#[cfg(test)]` imports in `tools/bench.rs`, `tools/heartbeat_loop.rs`, `tools/validation.rs`, `app/daemon.rs`, `core/session/tests.rs`); a version helper `deploy/set-version.sh` may follow with the workspace root. Verified green on devel. Commit: "Add a gate script, a layer check and a test name check".
- [x] Task 2.2 (2.1.1), frame source port: new `ports::frame_source` with `FrameSource` (`name`, `next_frame`, `retarget` default `Unsupported`), `Frame`, `PixelFormat` (incl. `Rgba8888`), `FrameError` (display strings identical to `CaptureError`, "capture backend" for `Unsupported`), `Rect`, `CaptureArea`, `CaptureTarget`, `DEFAULT_MONITOR_NAME`; `CaptureBackend` stays unchanged in the capture side; add the non-generic `CaptureSource` adapter that owns a `Box<dyn CaptureBackend>` and implements `FrameSource`; `From<CaptureError> for FrameError` and the reverse; only `cli/run.rs` calls the loop through the new port; `bench` stays on `CaptureBackend`; `ports::display` re-exports `Rect`; new tests for the adapter and the error conversion. Commit: "Add a frame source port that the video loop reads from".
- [x] Task 2.3 (2.1.2), control sink: link defines `ControlCall { request, reply }`; `ControlServer::start` takes a sink closure `Fn(ControlCall) -> Result<(), ControlCall>`; the daemon wraps it into `Command::Request`; `Command` moves to a new `ports/command.rs` (not a second `ports/control.rs`) so one module path never sits in two crates. Commit: "Give the control server a sink for requests instead of the daemon's command type".
- [x] Task 2.4 (2.1.3), config and core coupling (cuts for `EncoderSettings::from_parts`, `init_logging(level)`, `LiveSettings::from_sources`, capture factory taking `&CaptureConfig` and `&DisplayConfig`): link owns `DisplayConfig`, `EncodeConfig`, `DeviceConfig`, `ControlConfig`, `X264Preset`, `EdidSource`, `PixelWidth`, `PixelHeight`, `PictureSize` with their inherent impls; `EncoderSettings::from_parts(&EncodeConfig, fps, geometry)`; `LiveSettings::from_sources(LiveSources { .. })` with `TryFrom<&Config>` staying in `screendockd`; the shipped `LiveSources` is one expression file `tests/fixtures/shipped_sources.expr` pulled in with `include!`; add the drift test `the_repo_config_file_builds_the_sources_the_capture_tests_assume`; session constants move into `core/session/types.rs`, `core::display_info` stays on the link side; `create_backend` and `create_backend_at` stop reading the aggregate `Config`; partial unix gating (`#[cfg(unix)]`, portable `host_name()`). Commit: "Stop passing the whole config to the layers that only need a section". Push after the batch; verify CI.

### Batch 2B: in-crate decoupling, part two (2 heavy commits, 2.1.4 and 2.1.5)

- [x] Task 2.5 (2.1.4), the `pipeline` module: new in-crate `pipeline/` with `types.rs`, `state.rs` (`PipelineState`, `PipelineKnobs`, `EncoderBuilder`, `probe_build`) and `dock.rs` (`run`, `video_loop`, `apply_knobs`, `rebuild_pipeline`, `force_keyframe`); `app/` keeps `EncoderPipeline`, `Supervisor`, `NullPipeline`, `MonitorManager`, `MonitorPipeline`; rename `DaemonParams`, `DaemonReport`, `DaemonError` to `PipelineParams`, `PipelineReport`, `PipelineError`; `PipelineState::session()` and `written()` become `pub`; `From<&LiveSettings> for PipelineKnobs` goes next to `EncoderPipeline`; split the 9 tests of `app/pipeline.rs` (2 to link, 3 stay, 4 to the decorator). Commit: "Move the video loop and the pipeline state into their own module".
- [x] Task 2.6 (2.1.5), stream watch decorator: `WatchedSource<S: FrameSource>` with `new(inner, area, events)` in `adapters/capture/`; owns the area, settle time and events sender; the loop no longer calls `note_frame_size`; settle clock starts at the successful `retarget` (recorded in the commit body); existing tests move with it and keep their names. Commit: "Report a renegotiated stream size from a wrapper around the capture backend". Push after the batch; verify CI.

### Batch 2C: workspace root (1 commit, 2.1.6)

- [x] Task 2.7: create `src/Cargo.toml` with `[workspace.package]` version, `[workspace.dependencies]` path entries, `version.workspace = true` in members; `deploy/set-version.sh X.Y.Z` rewrites all version strings; delete the old `src/screendockd/target` and stale `Cargo.lock`; update `ci.yml`, `package.yml`, `tag-release.yml` (`working-directory`, `Swatinem/rust-cache` workspaces, replace `jq '.packages[0].version'` with a lookup by package name, `cargo package` handling of unpublished path dependencies or drop the `.crate` asset per D9); this cannot be tested locally, so it is its own batch and CI must be watched. Commit: "Make the source tree a cargo workspace and point CI and the release at it".

### Batch 2D: extract `screendock-link` (own batch, 2.1.7)

- [x] Task 2.8: move `protocol/`, `core/session`, `core/keyframe`, `core/display_info`, `ports/{transport,encode,frame_source,control}`, `adapters/{transport,encode,control}`, the `pipeline/` module, `utils/{config sections,logging,types}`, `testing/fake_dock` still in place; `libc` as a `[target.'cfg(unix)'.dependencies]` entry (it also arrives through `dirs-sys`, so the Windows tree check must look at the whole tree); take the advisory `flock` inside the hidraw open and add `TransportError::Busy`; map `Busy` to exit status 69 in `cli::run`; add `RestartPreventExitStatus=69` to both shipped units and a test pinning the constant against both unit files; an end-to-end test that holds the lock and expects 69; check that `FakeDock` and the regular-file dry run work with the lock or bypass it explicitly; record visibility changes and the lock in the commit body. Commit: "Move the dock protocol, session, transport, encoder and pipeline code into the screendock-link crate".

### Batch 2E: `screendock-testkit` and `screendockctl` (2 commits, 2.1.8 and 2.1.9)

- [x] Task 2.9 (2.1.8): extract `screendock-testkit` (the simulated dock, renamed `dock.rs` on arrival to avoid the module_inception lint); session tests become an integration target in link (`tests/session/handshake.rs`) so one copy of link is built; sway and mutter test helpers move in task 2.11, not here; `tools/validation.rs` stays in `screendockd` and dev-depends on testkit. Commit: "Move the simulated dock and the display test helpers into the screendock-testkit crate".
- [x] Task 2.10 (2.1.9): `screendockctl` binary with identical subcommands and exit codes 0, 2, 3, 4; `--config PATH` moves after the binary name; no config and no `--socket` falls back to the default control socket (only `ConfigError::NotFound` triggers it); `screendockd ctl` removed outright; fix `ExecReload=` in both systemd units, `check-packages.sh` line 67, two docs and `tests/e2e/control_socket.rs` and `vdisplay_xorg.rs`; the `CARGO_BIN_EXE_*` limitation means tests that cross crates locate the binary another way; `screendockctl` is an asset inside the `screendockd` deb and rpm; add the rejection test for `screendockd ctl` and three new test names. Commit: "Add the screendockctl binary and remove the ctl subcommand from screendockd".

### Batch 2F: extract `screendock-capture` (own batch, 2.1.10)

- [x] Task 2.11: move `ports/{capture,display,command}`, `adapters/{capture,display}`, `core/{display_policy,reconfig}`, `app/{supervisor,monitor,pipeline (EncoderPipeline)}`; move the sway and mutter test helpers; testkit gets the optional `linux-display` feature that depends on capture; move the drift test to `screendockd`; fix the two `compile_fail` doc tests in `core/reconfig/transaction.rs` that name `screendockd::`; copy the stand-in video loop helper into both crates (do not share). Commit: "Move screen capture, virtual monitors, live settings and the supervisor into the screendock-capture crate".

### Batch 2G: packaging move and documentation sweep (2 commits, 2.1.11 and 2.1.12)

- [ ] Task 2.12 (2.1.11): move unit files, udev rules, launchers and debian and rpm scriptlets to `src/screendockd/packaging/`; scripts stay in `deploy/`; update `check-deploy.sh`, `check-packages.sh`, deb and rpm metadata paths. Commit: "Move the unit files, udev rules and package scripts into the screendockd package directory".
- [ ] Task 2.13 (2.1.12): documentation sweep (architecture, testing, install, configuration, control, virtual-display pages; tracing target and `RUST_LOG` strings); grep that nothing still says `screendockd ctl`; layer-rule docs. Commit: "Describe the five crate workspace in the architecture, testing and install pages". Push; verify all three workflows on the final sha; record the sha and run ids.

### Stage 2 DOCK and parent tasks

- [ ] H2.1 (DOCK, mandatory before stage 3): `sudo setfacl -m u:andremmfaria:rw /dev/hidraw*`, copy the release binary to the scratch directory, start the Xvfb test desktop and `screendockd run --backend x11`, ask the user whether the test pattern is visible and stable for 60 seconds, `screendockctl set bitrate 2000`, `screendockctl set resolution 900x720` (known: one black flash), start a second daemon and record the lock message and exit 69 while the panel stays up.
- [ ] H2.2 (parent): upgrade check in throwaway Debian or Ubuntu and Fedora containers: install the 1.6.0 asset, edit the config, install the new single `screendockd` asset; config kept, units and rules at packaged paths, `ExecReload` names `screendockctl`, `/usr/bin/screendockctl` owned by `screendockd`, `screendockctl --version` runs; do not touch the host's installed daemon.
- [ ] Stage 2 acceptance: every gate green on every commit, parity vs baseline holds, `--help` and the wire dry run match the baseline apart from the deliberate changes, CI, Tag Release and Package green with deb, rpm assets, and the `.crate` asset or its documented removal.

## Parallel lanes (agreed: run L1 to L3 on devel)

- [~] L1 (built standalone, port pending): widget renderer prototype as a standalone crate on devel: `tiny-skia` canvas, `ab_glyph` text with a bundled OFL or Apache font (license file and notice), `fill_rect`, `stroke_rect`, `draw_text`, `draw_bar`, `draw_sparkline`, opaque pixels only, `Rgba8888` frame, widget model (`Layout`, `Cell`, `WidgetKind`, `Theme`, validation errors for overlap and out of bounds), golden PNG tests that match after a clean build, determinism tests, PSNR check through the encoder when `encode-ffmpeg` is available (measure the value, set the threshold 3 dB under it).
- [~] L2 (built standalone, port pending): `editor/` core as a standalone crate with no egui types: layout state, selection, drag and drop model, undo and redo (cap 200), keyboard move up and move down, settings model and validation, tests named for behaviour.
- [~] L3 (built standalone, port pending): data sources as a standalone crate: `DataSource` trait (`cpu`, `memory`, `disks`, `network`, `now_playing`, `gpu`), `SysinfoSource`, scripted `FakeSource`, MPRIS source behind a Linux target gate (`zbus`), placeholder source elsewhere, GPU through `/sys/class/drm` where a counter exists, live D-Bus test on a private session bus (skips without `dbus-daemon`, `SCREENDOCK_REQUIRE_DBUS` makes it fail). Agree the trait stub in the briefs so L1 and L3 never edit one crate.
- [ ] Port L1 to L3 into the workspace after stage 2 (paths, `workspace.package`, the real link port, `types.rs` per directory, tests grouped under `tests/<area>/main.rs`).
- [ ] L4 (deferred): Windows hidapi probe (needs the Windows host, parent runs it).
- [ ] L5 (deferred): egui close-to-tray prototype on Linux X11 and Wayland (needs the user at the desktop).

## Stage 3: widgets library and headless hub engine on Linux (2.2.x)

Depends on stage 2 and on H2.1 having passed.

- [ ] Task 3.1 (2.2.0): `screendock-widgets` crate skeleton, serde layout model (`Layout`, `Cell { id, widget, rect, config }`, `WidgetKind` = Cpu, Memory, Disk, Network, Gpu, NowPlaying, Clock, `Theme`), validation against the panel size from link's `DisplayGeometry`, `utils/` files; tests `layout_with_overlapping_cells_is_rejected`, `layout_round_trips_through_toml_unchanged`, `cell_outside_the_panel_is_rejected`; add the crate to the workspace and extend `deploy/gate.sh` and the CI workflow; the Windows target tree must show no `x11rb`, `libc` or `zbus`. Commit: "Add the screendock-widgets crate with the layout and theme model".
- [ ] Task 3.2 (2.2.1): offscreen renderer and `WidgetFrameSource` implementing `FrameSource` (sleeps to the target fps, renders through a `SourceData` snapshot, `retarget` changes fps only); bundled font with license; determinism tests first, then a golden PNG test; test `a_rendered_frame_survives_the_h264_encoder_with_a_high_psnr` (needs `encode-ffmpeg`; threshold measured, then set 3 dB under). Commit: "Add the offscreen widget renderer and make it a frame source".
- [ ] Task 3.3 (2.2.2): `sources/` (`DataSource`, `SysinfoSource`, `FakeSource`) and the clock, CPU and memory widgets (`Widget::draw(canvas, cell, snapshot, theme)`); tests `cpu_widget_shows_the_sampled_percentage_as_text_and_bar_length`, `memory_widget_formats_used_and_total_in_gibibytes`, `clock_widget_draws_the_time_it_is_given_not_the_wall_clock`. Commit: "Add data sources and the clock, CPU and memory widgets". Push; CI.
- [ ] Task 3.4 (2.2.3, own batch): disk, network, GPU and now playing widgets; `sources/mpris.rs` (Linux only, `zbus` target gated), placeholder source elsewhere, GPU from `/sys/class/drm` or "no data"; live D-Bus test `mpris_source_reads_the_title_of_a_player_on_a_private_session_bus`; add `SCREENDOCK_REQUIRE_DBUS` to `docs/testing.md` and the gate env list; Windows tree must still show no `zbus`. Commit: "Add the disk, network, GPU and now playing widgets".
- [ ] Task 3.5 (2.2.4): `screendock-hub` crate with the headless engine (link plus widgets, dock session, refresh loop), run modes `--background` and `--headless`, `hub_cfg.toml` at `$XDG_CONFIG_HOME/screendock-hub/` with `format_version`, `[display]`, `[encode]`, `[device]`, `[control]`, default layout, control request kinds including the new `open-settings`. Commit: "Add the hub binary with an engine that sends widget frames to the dock".
- [ ] Task 3.6 (2.2.5): reconnect loop with an injected opener (testable with the fake dock), retry with backoff on permission denied and never exit, refuse to run next to the daemon (socket probe for the message plus the shared `flock`), platform lock files and tests, second launch sends `open-settings` over the hub control socket and exits 0. Commit: "Reconnect to the dock after an unplug and refuse to run next to the daemon". Push; CI.
- [ ] Task 3.7 (2.2.6): documents for widgets and the engine (`docs/hub.md`, configuration, control, install notes including the `systemctl mask` procedure). Commit: "Document the widgets crate and the headless hub". Push; CI.
- [ ] H3.1 (DOCK): ACL, mask and stop the installed daemon units (`screendockd-system`, `screendock-terminal`, `screendock-xorg`, user `screendockd`), start the hub headless, ask the user to confirm clock text and layout on the panel; record PSNR; also check starting the daemon second fails with the lock message.
- [ ] H3.2 (DOCK): physical unplug and replug, re-run the ACL, panel returns by itself within 15 seconds; then SIGTERM and restart without replug (blind handshake path).
- [ ] H3.3 (DOCK): 30 minute run, sample `ps` every 10 seconds, compare with the daemon figure (about 45 percent of one core at 1280x720); ask the user once at the end; unmask and restart the installed units afterwards and check the dock returns to the daemon.
- [ ] Task 3.8 (2.2.7): record hardware results in `docs/hardware-validation.md` and `docs/hub.md`. Commit: "Record the hub results on the real panel".

## Stage 4: editor core, egui UI, tray, live preview (2.3.x)

- [ ] Task 4.1 (parent, desktop session): close-to-tray prototype on Linux (X11 and Wayland, session type recorded per row) and Windows; measure the CPU of the hidden state against the same hub `--headless`; check the reported egui hide-to-tray CPU spin (issue 7776, PR 7905 merged, effect on eframe 0.38.0 unmeasured); decide hide versus minimize; write `docs/research/hub-close-to-tray.md`. Retires the hide-to-tray risk.
- [ ] Task 4.2 (2.3.1): `editor/` part one: model, selection, history (undo and redo). Commit: "Add the editor core with layout state, selection and undo history".
- [ ] Task 4.3 (2.3.2): `editor/` part two: drag model, keyboard reorder, settings model, `persist.rs` (atomic save, keep a bad file aside as `.bad`, `format_version`).
- [ ] Task 4.4 (2.3.3): egui UI shell and window lifecycle; the engine must not depend on the window event loop; handler for the `open-settings` request. Commit: "Add the settings window shell and keep the engine independent of it".
- [ ] Task 4.5 (2.3.4): layout editor canvas, widget palette, inspector (drag and drop through `dnd_drag_source` and `dnd_drop_zone`, keyboard reorder as the accessibility fallback).
- [ ] Task 4.6 (2.3.5): live preview texture (the bitmap handed to the encoder; the version counter advances only on changed bytes so the window does not repaint forever); idle measurement against `--headless`.
- [ ] Task 4.7 (2.3.6): tray icon with open, pause, quit through `tray-icon` (ksni feature on Linux, tray created on the main thread); no-tray fallback (minimize, second launch opens settings). Commit: "Add the tray icon with open, pause and quit".
- [ ] Task 4.8 (2.3.7): autostart (systemd user unit ordered after the graphical session) and single instance on Linux. Commit: "Add autostart on Linux and wire it to the settings".
- [ ] Task 4.9 (2.3.8): Linux packaging and CI for the hub: deb and rpm (hub `Recommends` `screendockd`, own rule file `99-screendock-hub.rules`, rpm requires `ffmpeg-libs` like the daemon), desktop file, config template, `check-packages.sh` hub lines, `docs/install.md` mask procedure.
- [ ] H4.1 (DOCK): compare the preview with the panel for the clock, a CPU bar and a text block; PSNR of preview versus decoded stream frame.
- [ ] H4.2 (DOCK): live editing (drag, undo, redo, theme, keyboard reorder); the panel follows within about 2 seconds with no black flash and no `app-launched` after startup.
- [ ] H4.3 (desktop, user watches): tray and close to tray on the GNOME session with the AppIndicator extension; record hidden-state CPU minus headless CPU.
- [ ] Task 4.10 (2.3.9): record hardware and desktop results. Commit: "Record the hub preview, editing and tray observations".

## Stage 5: Windows (2.4.x, re-plan after 5.1)

- [ ] Task 5.1 (DOCK, Windows host, parent; 2.4.0 and 2.4.1): `adapters/transport/hidapi.rs` behind `transport-hidapi` (report id prefix, 4096 byte reports, MI_00 and MI_01 split by `interface_number`, separate read and write handles for MI_00 or short timeouts under a lock, measure heartbeat jitter) and `screendock-hub --probe`; run it on the real host with the vendor virtual display driver disabled, the user watching; fallback is the raw `windows` crate HID APIs; record in `docs/hardware-validation.md`. Retires R1 and part of R2.
- [ ] Task 5.2: written, verified procedure to disable or remove the vendor driver and restore it, in the Windows section of `docs/install.md`; vendor files and `re/` never committed.
- [ ] Task 5.3: Windows ports of the Unix-only adapters: named pipe control server and client limited to the current user, `edid_cache` under `%LOCALAPPDATA%`, discovery through hidapi enumeration, a Windows `FakeDock` over an in-memory duplex channel; add a `windows-latest` CI job (fmt, clippy `-D warnings`, tests for link, widgets, hub). Own batch.
- [ ] Task 5.4 (DOCK, own batch): Media Foundation encoder behind `encode-mf` (Annex B with SPS and PPS before every IDR, stream parameters matched to those recorded in H3.1, no B frames, keyframe interval and low latency from `EncoderSettings`, live rate change if `ICodecAPI` allows); decode with ffmpeg and compute PSNR first, then the user watches the panel; check the encoder exists on the runner.
- [ ] Task 5.5: Windows data sources (system media transport controls), per-user Run key autostart (not a service), single instance by named mutex, apply the close-to-tray strategy from 4.1, finish the Windows rows of the close-to-tray note (H4.3 Windows part).
- [ ] Task 5.6: installer: first a one-hour comparison note (cargo-packager, WiX MSI, Inno Setup), then a per-user installer with start menu entry, optional autostart, clean uninstall; CI builds it on `windows-latest` and attaches it to the release; code signing out of scope unless asked.
- [ ] Task 5.7 (DOCK, Windows host): install from the built installer, reboot, autostart brings the panel up, replug survival, 30 minute CPU figure; record in `docs/hardware-validation.md`.
- [ ] Stage 5 acceptance: hub runs on the Windows host with the vendor driver disabled and shows widgets; Media Foundation stream accepted by the panel; installer installs, autostarts and uninstalls; `windows-latest` job green; the Windows `cargo tree` shows none of the Linux-only crates.

## Stage 6: macOS (2.5.x, only if a Mac with the dock exists)

- [ ] Gate: the user confirms a Mac with the dock is available (Q3); otherwise stage 6 stays unstarted and its risks stay open.
- [ ] Task 6.1 (DOCK, Mac): build the hub for macOS with `transport-hidapi`, probe enumeration and report sizes, check HID privacy prompts; record results.
- [ ] Task 6.2: `macos-latest` CI job with fmt, clippy, tests for link, widgets, hub; tree check for `aarch64-apple-darwin`.
- [ ] Task 6.3 (DOCK): VideoToolbox encoder behind `encode-vt` (Annex B from AVCC), validated by decoding and on the panel.
- [ ] Task 6.4: now playing placeholder (no public API; private MediaRemote not recommended), LaunchAgent autostart, lock-file single instance, tray on the main thread.
- [ ] Task 6.5: unsigned app bundle or `.dmg`; notarization out of scope unless asked.

## Open questions and decisions still pending

- [ ] Q2: how the Windows host is reached (the parent uses `docs/research/windows-host-access-session.md`, fall back to the user running a probe and reporting numbers).
- [ ] Q3: is a Mac with the dock available.
- [ ] Q4: confirm the idle CPU bar (3 percent of one core above the same hub run `--headless`) after 4.1 measures real numbers.
- [ ] Decide the final version or cap, if the user wants one (none set; the ladder applies).

## Risks that need a task to retire them (summary; full register in the plan)

- [ ] Windows HID access without the vendor driver (R1, R2): task 5.1.
- [ ] Native encoder output accepted by the dock (R3): tasks 5.4 and 6.3, plus the Linux parameters recorded in H3.1.
- [ ] egui hide-to-tray CPU spin and Wayland hide behaviour: task 4.1.
- [ ] Two owners of the dock (R16, R31, R32): `flock` in task 2.8, the hub refusal in 3.6, masking documented in 4.9, observed in H3.1 and H2.1.
- [ ] `flock` behaviour on a real `/dev/hidraw*` node: not run yet; observed in H2.1.
- [ ] CI and packaging in a workspace (`cargo package` with unpublished path dependencies, `packages[0]` version reads, cargo-deb and cargo-generate-rpm asset paths): task 2.7 and the final sha of batch 2G.
- [ ] The testkit optional dependency on capture, `include!` of the expression file, the module_inception lint and the orphan rule cases: derived, not compiled; confirmed in tasks 2.4, 2.9 and 2.11.
- [ ] Every published batch creates a public release (R39): accepted; supersede a bad release with the next version, never delete.
