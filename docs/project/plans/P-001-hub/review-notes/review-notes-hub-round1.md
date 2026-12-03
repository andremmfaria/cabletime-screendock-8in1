# Round 1 review notes: technical accuracy of the hub implementation plan

Scope: every concrete claim of `hub-implementation-plan.md` checked against the repo at 1.6.0 (read only, plus one `cargo test --no-run` and `--list` into a scratch target directory, removed afterwards) and against primary external sources. Verdict: pass with fixes. Evidence paths are relative to `src/screendockd/` unless they start with `docs/`, `.github/` or `deploy/`.

## Judgment calls (not resolved by this round)

Dispositions after round 2: J1 and J4 were applied as gap fixes, J2 and J3 stay open as user decisions. All four are tracked in `hub-decisions-register.md`.

1. J1, undocumented capture coupling. `adapters/capture/mod.rs:61,71` define `create_backend(config: &Config, ...)` and `create_backend_at(...)`, reading `config.capture.x11_display`, `config.capture.fps`, `config.display.width` and `config.display.height`. When `adapters/capture` moves to `screendock-capture` (task 2.11) the aggregate `Config` stays in `screendockd`, so this does not compile. No cut C1 to C11 covers it. Suggested: add a cut in batch 2A or 2B that changes both functions to take `&CaptureConfig` and `&DisplayConfig` (or a small `CaptureSettings` value), and list it in the move plan of task 1.2; callers are `cli/run.rs`, `cli/bench.rs`, `cli/capture.rs`.
2. J2, coexistence is one directional. Task 3.6 makes the hub refuse to start when a daemon answers on its control socket, and keeps the daemon unchanged. The acceptance line "the second to start exits with a clear message" is therefore false when the hub starts first and the daemon second (the udev activated system terminal or the user unit can do that). `hidraw.rs` takes no exclusive lock (no `flock` or `O_EXCL` in it) and Linux allows several openers of one hidraw node, so nothing stops both writing. Suggested: have `screendockd run` probe the hub lock file path (a small additive check in `screendockd`, plus a documented path constant in link) or move the lock helper into link and use it from both.
3. J3, license list. Ground rule 10 allows MIT, Apache-2.0, BSD, Unlicense and OFL. `ffmpeg-next` (already a dependency) is WTFPL on crates.io and `ksni` is Unlicense. Not an error for the new crates (`tiny-skia` BSD-3-Clause, `ab_glyph` Apache-2.0, `hidapi` MIT, `tray-icon` MIT OR Apache-2.0, `eframe` MIT OR Apache-2.0), but the rule as written would reject a dependency the repo already ships. Suggested: add WTFPL and ISC to the allowed list or word the rule as "permissive licenses compatible with MIT".
4. J4, hub depends on ffmpeg at runtime. The hub deb and rpm (task 4.9) link libavcodec through `encode-ffmpeg` like the daemon, so `depends = "$auto"` covers it, but the hub rpm needs an explicit `[package.metadata.generate-rpm.requires] ffmpeg-libs = "*"` as the daemon has; the plan names only the deb `depends` string. Suggested: mirror the daemon's rpm requires table in the hub metadata and say so in task 4.9.

## Findings table

| Claim | Verdict | Evidence | Action |
|---|---|---|---|
| Single crate `src/screendockd`, about 25k lines | verified | 25651 lines in `src` and `tests`, 20682 in `src` | none |
| 273 `#[test]` under `src/`, 106 under `tests/` | verified | grep count 273 and 106 | none |
| 127 `.rs` files under `src` and `tests` | verified | `find` gives 127 | none |
| `wc -l tests-default.txt` is at least 379 | fixed | `cargo test --offline -- --list --format terse` lists 367 tests on default features (272 in the lib) | rewritten to about 367 with the reason (plan line 158) |
| Crate version 1.6.0, `[lib]` plus one `[[bin]]`, features `tools`, `testing`, `capture-wayland`, `encode-ffmpeg`, self dev-dependency, five `[[test]]` targets, `encode` with `required-features` | verified | `src/screendockd/Cargo.toml` | none |
| deb and rpm asset paths `../../deploy/...` and `target/release/screendockd` | verified | `Cargo.toml` deb and rpm sections | none |
| CI files, `working-directory: src/screendockd`, cache `workspaces: src/screendockd`, `.packages[0].version` in package.yml and tag-release.yml, `cargo package --allow-dirty` | verified | `.github/workflows/*.yml` | none |
| `docs/testing.md` says layer rules are a search for forbidden `crate::` imports | verified | `docs/testing.md:29` | none |
| No layers script in the repo; scratch dir `csd` did not exist | verified | `deploy/` listing; `~/.hermes/cache/scratch/csd` missing | none |
| Appendix B names `deploy/layers.sh` | fixed | the skill places `layers.sh` under the scratch directory (`SKILL.md:35,46`) | reworded (Appendix B) |
| `CARGO_BIN_EXE_screendockd` used in `e2e/control_socket.rs`, `daemon_xvfb.rs`, `vdisplay_xorg.rs`, `capture/x11.rs` | verified | grep: `vdisplay_xorg.rs:16`, `control_socket.rs:19,237`, `daemon_xvfb.rs:49`, `capture/x11.rs:88` | none |
| `CARGO_BIN_EXE_*` exists only for binaries of the same package | verified | Cargo book (cargo-test, binary targets of the package under test); Rust forum thread 48785 reports sibling package use fails | none |
| `dock_edid.bin` read by `tests/protocol/edid.rs`, `tests/session/dock.rs`, `core/display_info.rs` via `include_bytes!` | verified | `edid.rs:6`, `dock.rs:239`, `display_info.rs:101` | none |
| `sample.h264` read through `CARGO_MANIFEST_DIR` by `control_socket.rs`, `daemon_xvfb.rs` | verified | `control_socket.rs:241`, `daemon_xvfb.rs:22` | none |
| Four step config resolution, step 4 `CARGO_MANIFEST_DIR/../../config/screendock_cfg.toml` | verified | `src/utils/config.rs:23 to 50, 185 to 188` | none |
| C1 `CaptureBackend` has `name`, `next_frame`, `retarget`; `Frame`, `PixelFormat`, `CaptureError`, `CaptureArea`, `CaptureTarget` exist | verified | `src/ports/types.rs:19 to 116` | none |
| Trait upcasting stable since 1.86, local rustc 1.100.0 | verified | `rustc --version`; Rust 1.86 release | none |
| C2 `CaptureArea::Region(Rect)`, `Rect` reached through `ports::display` | verified | `types.rs:102`, `ports/display.rs:8,68` (type defined in `ports/types.rs:294`) | none |
| C3 `Command` variants `Request`, `Reload`, `Display`, `Shutdown`; `ControlServer::start(path, Sender<Command>)` | verified | `types.rs:342 to 355`, `adapters/control/server.rs:27` | none |
| C4 `EncoderSettings::from_config(&Config, geometry)`, `protocol::display` imports `DisplayConfig`, `discovery` imports `DeviceConfig`, control mod imports `ControlConfig`, `init_logging(&Config)` | verified | `ports/encode.rs:32`, `protocol/display.rs:11`, `discovery.rs:75`, `adapters/control/mod.rs:18`, `utils/logging.rs:42` | none |
| C5 `LiveSettings::try_from(&Config)`; tests in `keys.rs`, `settings.rs`, `transaction.rs` call `load_from_path` | verified | `reconfig/settings.rs:11,208`, `transaction.rs:148`, `keys.rs:239` | none |
| C6 session constants, `KeyframeClock`, display policy types and `DisplayInfo` all in `core/types.rs`; `POLL_SLICE`, `DOCK_ALIVE_WINDOW` exist | verified | `core/types.rs:13 to 94` | none |
| C7 `app/pipeline.rs` 722 lines, `app/daemon.rs` 579 lines, `app/types.rs` holds `PipelineKnobs`, `PipelineState`, `EncoderBuilder`, `Supervisor`, `MonitorManager`; `LoopParts`, `PipelineShared`, `DisplayState`, `EncoderSlot`, `BuildFn`, the listed constants, `force_keyframe`, `apply_knobs`, `rebuild_pipeline`, `video_loop`, `probe_build` | verified | `wc -l`; `app/types.rs`, `app/daemon.rs`, `app/pipeline.rs` greps | none |
| C8 `StreamWatch`, `STREAM_MISMATCH_FRAMES`, `STREAM_SETTLE`, `note_frame_size`, `set_events`, `set_stream_settle` in `PipelineState` | verified | `app/types.rs:231 to 239`, `app/pipeline.rs:139 to 152` | none |
| Task 2.6: `PipelineState::set_stream_settle` is used by `tests/e2e/follow_*` and `follow_rig.rs` | fixed | only `src/app/pipeline.rs:656,716` call it | corrected (task 2.6 files) |
| C9 unix only code: `hidraw` (`libc::poll`), control server and client (`Unix*`, `std::os::unix::fs`), `edid_cache`, `gethostname`, `fake_dock` (`UnixDatagram`) | verified | grep of `std::os::unix` and `libc::` in `src` | none |
| C10 `core/session/tests.rs` 382 lines uses `testing::fake_dock`; `tools/validation.rs` uses it | verified | `wc -l`; `core/session/tests.rs:4,8`; `tools` imports | none |
| C11 `cli/ctl.rs`, `CtlArgs`, `CtlAction`, `EXIT_REJECTED`, `EXIT_UNREACHABLE`, `EXIT_INVALID` (2, 3, 4) | verified | `cli/types.rs:70,80,270 to 276` | none |
| Import facts: `protocol` imports only `utils`; `ports` import `protocol` and `utils::config`; `app/daemon.rs` imports adapters only in `#[cfg(test)]` (line 349 on) | verified | import matrix run in this review | none |
| Import facts: `adapters/capture/*` import only `ports` and self | fixed | `adapters/capture/mod.rs:15` imports `utils::config::{CaptureBackendChoice, Config}` | reworded, logged as J1 |
| Import facts: `adapters/encode/*` import only `ports`, `protocol`, `utils` | verified, clarified | also `ports::capture::{Frame, PixelFormat}` (`ffmpeg.rs:21`, `prerecorded.rs:11`), a port, so true; noted that it becomes `frame_source` | clarified in the same sentence |
| Task 2.1 step 1: current tree matches only `tools` test imports | fixed | naive layer grep also matches `core/session/tests.rs:4,8` and `app/daemon.rs:352,353` (test code) | rewritten with the exact allowed locations |
| Task 2.2 verify: `grep CaptureBackend src/app` prints nothing | fixed | `app/daemon.rs:369` `impl CaptureBackend for Solid` stays by the plan's own text | verify line corrected |
| `deploy/` file list, `check-packages.sh` `ctl --help` check at line 74 | verified | `deploy/check-packages.sh:74` | none |
| Removing `screendockd ctl` touches only listed files | fixed | `deploy/screendockd.service:15` and `deploy/screendockd-system.service:21` run `ExecReload=/usr/bin/screendockd ctl reload`; `check-packages.sh:67` expects it; `docs/configuration.md:71,89`, `docs/architecture.md:149` list `ctl` | added to the task 2.10 modify list |
| Existing ctl unit test `ctl_renders_a_single_value_for_get_of_one_key` | fixed | real names: `response_kinds_map_to_the_documented_exit_codes`, `get_of_one_key_prints_the_bare_value`, `rejections_and_invalid_requests_print_to_stderr` (`cli/ctl.rs:104 to 136`) | corrected |
| `ctl_without_a_daemon_exits_with_code_3` exists | verified | `tests/e2e/control_socket.rs:220` | none |
| `tests/support` helpers `XorgDummy`, `SwayHeadless`, `MutterHeadless`, `require_*`, `COMPOSITOR`, `Xvfb` | verified | `tests/support/mod.rs:10 to 18,115` | none |
| `tests/session/dock.rs` uses only the loop, prerecorded encoder, fake dock; `reconfig.rs` uses the supervisor | verified | imports at `dock.rs:9 to 18`, `reconfig.rs:9 to 26` | none |
| D4 rename touches about 40 call sites | fixed | 101 lines in 17 files mention `CaptureArea` or `CaptureTarget` | corrected to about 100 lines in 17 files |
| Stage 4 has 9 commits plus 3 DOCK | fixed | tasks 4.1 to 4.10 give 10 commits, versions 1.9.0 to 1.9.9 | corrected to 10 |
| Version ladder per task (1.7.0 to 1.7.12, 1.8.0 to 1.8.7, 1.9.0 to 1.9.9) | verified | counted against the task list | none |
| Stage 2 has 13 commits and 7 batches; stage 3 has 8 commits and 4 batches | verified | counted | none |
| Frame returned by the widget source is `Bgra8888` | fixed | tiny-skia `Pixmap` is premultiplied RGBA (docs.rs tiny-skia 0.12.0); `PixelFormat::Rgba8888` exists and ffmpeg maps it to `Pixel::RGBA` (`ffmpeg.rs:35`) | changed to `Rgba8888` |
| `screendockd status` fields include a pid | verified | `docs/control.md:46` lists `pid` | none |
| `screendockd` already fails when hidraw is held by another process | fixed | no exclusive open in `hidraw.rs`; Linux hidraw allows several openers | reworded as an assumption checked in H3.1, logged as J2 |
| Hub commands `--mi00`, `--mi01` dry run technique; `create_encoder`, `discover_configured`, `open_mi00`, `open_mi01` exist | verified | `cli/types.rs:139,142`, `adapters/encode/mod.rs:30`, `discovery.rs:184`, `hidraw.rs:34,39` | none |
| `libc` used only by `bench`; `x11rb`, `rustix`, `memmap2` only in capture and display adapters | verified | grep | none |
| Disk 73 GB free; stale `src/screendockd/Cargo.lock` and `target` exist | verified | `df -h /`; directory listing | none |
| Commit message style example | verified | `git log` shows "Add a login terminal on the dock that starts when the dock is plugged in" | none |
| 45 percent of one core at 1280x720, N5105 | verified | `docs/hardware-validation.md` and skill notes (41 to 45 percent) | none |
| Plan contains no dates, em or en dashes | fixed | one date at task 4.1 step 1 | removed |
| `cargo package --workspace` packages path dependencies in order from 1.90 | verified | Cargo book cargo-package (path deps need a `version`, `--workspace` exists); Cargo unstable page "package-workspace: stabilized in 1.90.0" | none |
| `cargo package` of a crate with unpublished path dependencies fails (R8) | verified | cargo-package docs: path deps need a version key and are resolved from the registry when packaged alone | none |
| cargo-deb replaces `target/release/` with the real target dir in workspaces; `-p` selects the crate; `$auto` in `depends` | verified | cargo-deb README (assets, Workspaces, depends) | none |
| cargo-generate-rpm `-p` in a workspace and asset source resolution (R30, task 2.7 step 2) | fixed | cargo-generate-rpm README "Workspace": `-p` takes the package directory; `source` tried relative to the current directory then the package directory | step rewritten, R30 now resolved by documentation (still confirm in CI) |
| cargo-generate-rpm accepts `depends = "$auto"` (task 2.10) | fixed | rpm uses `auto-req` (default on) and a `requires` table; `$auto` is deb only | reworded |
| `tray-icon` feature `ksni`, default `libappindicator`, macOS main thread, Windows needs an event loop | verified | tray-icon `Cargo.toml` and README (dev branch, 0.27.0) | none |
| eframe 0.38.0 and tray-icon 0.27.0 are current | verified | crates.io API: eframe 0.38.0, tray-icon 0.27.0, egui 0.38.0 | none |
| eframe Linux packages libxcb, libxkbcommon, openssl dev | verified | eframe README apt line (libxcb-render0-dev, libxcb-shape0-dev, libxcb-xfixes0-dev, libxkbcommon-dev, libssl-dev) | none |
| eframe defaults to wgpu with glow opt in | verified | eframe README | none |
| `Ui::dnd_drag_source` and `dnd_drop_zone` exist | verified | docs.rs egui 0.38.0 `Ui` | none |
| `egui_dnd` exists | verified | crates.io egui_dnd 0.18.0, MIT | none |
| egui#7776 and PR #7905 (toolkit note: fix unverified) | fixed | GitHub API: issue closed, PR merged; eframe changelog lists "Improve behavior of invisible windows #7905" after 0.33.3 | `hub-ui-toolkits.md` hide to tray bullet updated; plan wording left as is |
| `tiny-skia` pure Rust `Pixmap`, BSD-3-Clause; `ab_glyph` outline draw callback, Apache-2.0 | verified | crates.io, docs.rs tiny-skia 0.12.0 and ab_glyph 0.2.32 | none |
| `hidapi` crate has `DeviceInfo::interface_number`, MIT | verified | docs.rs hidapi 2.6.7 | none |
| `sysinfo` has no GPU API (task 3.4 assumption) | unverifiable | not checked against docs this round | left marked as assumption in the plan |
| Report id prefix and 4096 byte reports on Windows hidapi (5.1) | unverifiable | needs the Windows host | plan already marks it a probe |
| `Windows.Media.Control`, Media Foundation `ICodecAPI`, VideoToolbox AVCC output, macOS Input Monitoring prompt | unverifiable | not checked; marked as assumptions in the plan | none |
| Installer candidates cargo-packager, WiX, Inno Setup | verified (existence) | cargo-packager 0.11.8 on crates.io | none |
| Hardware and CI behaviours (CI sway EAGAIN flake, `gh run rerun`) | unverifiable | skill notes only | none |

## Counts

Rows: 71. Verified: 51. Fixed: 16. Unverifiable: 4. Some rows bundle several items. Judgment calls logged: 4.

## For round 2 and round 3

- Round 2: J1 and J2 are completeness gaps (a missing cut, a one directional lock). The `adapters/encode` imports of `ports::capture` need a line in the task 2.8 regex rewrite once `frame_source` exists. Check that `core/session/tests.rs` moving to an integration test can reach `pub(super)` items it uses today (`POLL_SLICE`, `DOCK_ALIVE_WINDOW` are `pub(super)`).
- Round 3 (resolved in round 3, see `review-synthesis-hub.md`; only the design doc, not the toolkit doc, carried the "no Linux only dependencies" wording): the design doc said "no Linux only dependencies" for link, widgets and hub while D3 and the cuts allow target gated ones; the traceability table mentions `hidapi`, `media_foundation` and `videotoolbox` adapters by design names that the plan reaches only in stages 5 and 6.
