# P-001 remaining tasks

The hub programme's implementation.md is legacy and untouched. This file is the live task list derived from it. Old task numbers map to hub-implementation-plan.md and must never appear in source, comments, tests, config, CI files, scripts or commit messages.

## Offline-first rework of the Windows and macOS tasks (2026-12-03)

Q-001 and Q-002 are answered: all Windows and macOS development and testing that does not need live hardware or a VM runs now. A Windows VM and a macOS VM (or real hosts) are provisioned only after the Linux hub is validated on the real dock, through a new gate task, P-001-T46. See decisions.md D-015. Every former Windows or Mac task that mixed a buildable, testable part with a hardware-dependent part is split below into an offline part (keeps its old ID) and a live part (a new ID, tagged [live-vm] or [dock], gated behind T46). Dependencies that used to run through a live task (most of them pointed at the old 5.1 probe) are rewired to the minimum real prerequisite, usually the link crate's existing adapter code or nothing at all, not the hub engine and not a live task.

Honest tiering of what "offline" means here, because the three levels are easy to blur. Tier A needs no Windows or macOS machine of any kind: mock or loopback HID transport, golden-byte framing tests of the wire format from R-015, and writing the vendor-driver runbook (T35) from the existing research notes. Tier B needs a real Windows or macOS machine, but GitHub supplies it for free as a windows-latest or macos-latest CI runner with no dock attached and no owner-provisioned VM: cross-target cargo check and clippy, the Windows and macOS ports of the Unix-only adapters, the Media Foundation and VideoToolbox encoders checked by decoding the output and computing PSNR against the source, the installer and the app bundle or dmg builds. Tier C is live and needs the real dock plus either the owner's own host or an owner-provisioned VM, and stays gated behind T46: the hidapi transport probe, the vendor-driver procedure verified in person, the encoder streams watched on the real panel, the end to end Windows install, and the macOS enumeration and privacy-prompt check.

| ID | Old # | Task | Depends on | Deploy class | Tags |
|---|---|---|---|---|---|
| P-001-T1 | 2.12 | Move packaging into src/screendockd/packaging/ | 2.11 done | app-only | |
| P-001-T2 | 2.13 | Documentation sweep for the five crate workspace | T1 | none | |
| P-001-T3 | H2.1 | Panel smoke test before stage 3 | T1 | dock-needed | [dock] [parent] |
| P-001-T4 | H2.2 | Install/upgrade check in throwaway containers | T1 | app-only | [parent] |
| P-001-T5 | L1 | Port the widget renderer lane into the workspace | T3, T4 | app-only | |
| P-001-T6 | L3 | Port the data sources lane into the workspace | T3, T4 | app-only | |
| P-001-T7 | L2 | Port the editor core lane into the workspace | T3, T4 | app-only | |
| P-001-T8 | L4 | Hidapi transport adapter: mock loopback transport, golden-byte framing tests, first windows-latest CI job (offline) | none | app-only | [offline] [windows] [ci] |
| P-001-T9 | L5 | egui close-to-tray prototype (deferred) | desktop session | app-only | [parent] |
| P-001-T10 | 3.1 | screendock-widgets crate skeleton, layout model, themes | T5, T6 | app-only | |
| P-001-T11 | 3.2 | Offscreen renderer, frame source | T10 | app-only | |
| P-001-T12 | 3.3 | Data sources, clock/CPU/memory widgets | T11 | app-only | |
| P-001-T13 | 3.4 | Remaining widgets, MPRIS | T12 | app-only | |
| P-001-T14 | 3.5 | screendock-hub skeleton and engine | T7, T13 | app-only | |
| P-001-T15 | 3.6 | Reconnect, coexistence, platform locks | T14 | app-only | |
| P-001-T16 | 3.7 | Documents for widgets and the engine | T15 | none | |
| P-001-T17 | H3.1 | First widget frame on the panel | T15 | dock-needed | [dock] [parent] |
| P-001-T18 | H3.2 | Unplug, replug, restart | T17 | dock-needed | [dock] [parent] |
| P-001-T19 | H3.3 | Sustained run and CPU | T17 | dock-needed | [dock] [parent] |
| P-001-T20 | 3.8 | Record hardware results (stage 3) | T17, T18, T19 | none | |
| P-001-T21 | 4.1 | Close-to-tray prototype, Linux and Windows | T20 | app-only | [parent] |
| P-001-T22 | 4.2 | Editor core part one | T20 | app-only | |
| P-001-T23 | 4.3 | Editor core part two | T22 | app-only | |
| P-001-T24 | 4.4 | UI shell and window lifecycle | T21, T23 | app-only | |
| P-001-T25 | 4.5 | Layout editor canvas, palette, inspector | T24 | app-only | |
| P-001-T26 | 4.6 | Live preview texture | T24 | app-only | |
| P-001-T27 | 4.7 | Tray icon and menu | T21, T24 | app-only | |
| P-001-T28 | 4.8 | Autostart and single instance on Linux | T27 | app-only | |
| P-001-T29 | 4.9 | Linux packaging and CI for the hub | T28 | app-only | |
| P-001-T30 | H4.1 | Preview vs panel | T26 | dock-needed | [dock] [parent] |
| P-001-T31 | H4.2 | Live editing on the panel | T25, T30 | dock-needed | [dock] [parent] |
| P-001-T32 | H4.3 | Tray and close-to-tray on GNOME | T27 | app-only | [parent] |
| P-001-T33 | 4.10 | Record hardware and desktop results (stage 4), the Linux validation gate for T46 | T30, T31, T32 | none | |
| P-001-T34 | 5.1 | Live hidapi transport probe on the real Windows host and dock, screendock-hub --probe | T8, T46 | dock-needed | [live-vm] [dock] [parent] |
| P-001-T46 | new | Provision Windows and macOS VMs, after Linux validation | T33 | none | [owner-gate] |
| P-001-T35 | 5.2 | Vendor driver disable and restore procedure, written as a runbook now from R-013, R-010, R-015 (offline) | none | none | [offline] [windows] [runbook] |
| P-001-T47 | new | Verify the vendor driver runbook (T35) on the real Windows host during the live probe session | T34, T35, T46 | dock-needed | [live-vm] [windows] |
| P-001-T36 | 5.3 | Windows ports of the Unix-only adapters, extends the windows-latest CI job from T8 (offline) | T8 | app-only | [offline] [windows] [ci] |
| P-001-T37 | 5.4 | Media Foundation encoder, keyframe/parameter-set smoke test on windows-latest CI (offline) | none | app-only | [offline] [windows] [ci] |
| P-001-T52 | new | Decode the Media Foundation CI stream with ffmpeg or the MF H.264 decoder MFT and check PSNR against the source frames (T37's smoke test only checks message shape) | T37 | app-only | [offline] [windows] [ci] |
| P-001-T48 | new | Live verification that the real panel accepts the Media Foundation stream | T37, T46 | dock-needed | [live-vm] [dock] |
| P-001-T38 | 5.5 | Windows data sources, autostart, single instance (offline) | T36 | app-only | [offline] [windows] [ci] |
| P-001-T39 | 5.6 | Windows installer, built as a CI artifact (offline) | T36 | app-only | [offline] [windows] [ci] |
| P-001-T40 | 5.7 | Live end to end: install from the built installer on the real Windows host | T34, T38, T39, T48, T46 | dock-needed | [live-vm] [dock] [parent] |
| P-001-T41 | 6.1 | macOS build and HID enumeration code, reuses the hidapi adapter from T8 (offline) | T8 | app-only | [offline] [macos] [ci] |
| P-001-T49 | new | Live macOS probe: enumeration, report sizes, HID privacy permission check | T41, T46 | dock-needed | [live-vm] [dock] [parent] |
| P-001-T42 | 6.2 | macos-latest CI job for screendock-link, screendock-widgets, screendock-hub (offline) | T41 | none | [offline] [macos] [ci] |
| P-001-T43 | 6.3 | VideoToolbox encoder with an explicit flush, keyframe/parameter-set and decode/PSNR checks on macos-latest CI (offline) | T42 | app-only | [offline] [macos] [ci] |
| P-001-T50 | new | Live verification that the real panel accepts the VideoToolbox stream | T43, T46 | dock-needed | [live-vm] [dock] |
| P-001-T44 | 6.4 | macOS now-playing placeholder, LaunchAgent autostart, single instance lock file, tray on the main thread (offline) | T42 | app-only | [offline] [macos] [ci] |
| P-001-T45 | 6.5 | Unsigned app bundle or dmg, built as a CI artifact (offline) | T44 | app-only | [offline] [macos] [ci] |
| P-001-T51 | new | Restrict the Windows control named pipe to the current user's SID instead of the default security descriptor (D-019, D-023); done | T36 | app-only | [offline] [windows] |
| P-001-T55 | new | Document the runtime library requirement of the packages (`libavcodec62` from ffmpeg 8 on Debian family, RPM Fusion `ffmpeg-libs` on Fedora) in the install page and, if feasible, state the supported distribution releases | none | none | [offline] |
| P-001-T54 | new | Windows FakeDock for screendock-testkit, an in-memory duplex HidDevice, so screendock-link and a future screendock-hub's session-level tests can run on windows-latest (D-019's other deferred half, D-024); done | T36 | app-only | [offline] [windows] |

Work in progress limit applies: at most 5 items in a todo.md Now section, one dock-needed task actively in flight at a time, since H tasks are parent only and never delegated.

## Task detail: gate and rollback for T8, T34 to T50

- P-001-T8: gate is cargo test -p screendock-link --features transport-hidapi on Linux plus a green windows-latest CI job (fmt, clippy -D warnings, cargo check or build) for the same crate; a devel cargo check against a Windows target needs rustup target add and a linker or cargo-xwin installed locally, which is an assumption to verify, not a requirement of the CI gate. Rollback: the feature is off by default; revert the commit range; the Linux gate stays green throughout.
- P-001-T34: gate is the owner watching the real panel during the probe and the recorded heartbeat jitter in docs/hardware-validation.md. Rollback: no source change belongs to this task alone; a bad result reopens T8 with a fix-forward commit.
- P-001-T46: gate is the owner confirming that VM or host access for Windows and for macOS now exists. Rollback: none needed, this task only removes a block from the tasks that depend on it.
- P-001-T35: gate is a review of the written runbook against R-013, R-010 and R-015 for completeness; it is marked unverified in docs/install.md until T47 runs. Rollback: documentation only, revert the commit.
- P-001-T47: gate is the owner confirming each runbook step worked on the real host, with corrections folded back into docs/install.md. Rollback: documentation only, revert the commit.
- P-001-T36: gate is the extended windows-latest CI job (fmt, clippy -D warnings, cargo test) for the named crates plus the usual Windows dependency tree check staying clean. Rollback: every item is cfg(windows) gated; revert the commit range; the Linux gate is unaffected.
- P-001-T37: gate is the windows-latest CI job building and testing the encode-mf feature (fmt, clippy -D warnings, cargo test) plus the smoke test asserting the first message is a keyframe bundle carrying SPS and PPS and every message is non-empty Annex-B; the CI runner has no guaranteed hardware encoder, so this only proves the software Media Foundation path, an assumption to flag. A full decode-and-PSNR check against the source frames is not in this gate, see P-001-T52. Rollback: the feature is off by default; revert the commit range.
- P-001-T52: gate is the windows-latest CI job decoding the produced Annex B stream (ffmpeg or the MF H.264 decoder MFT) and checking PSNR against a stated threshold. Rollback: the feature is off by default; revert the commit range.
- P-001-T48: gate is the owner watching the real panel and recording the result in docs/hardware-validation.md. Rollback: no source change; a bad result reopens T37.
- P-001-T38: gate is the windows-latest CI job plus unit tests of the autostart key and the named mutex logic. Rollback: cfg(windows) gated; revert the commit range.
- P-001-T39: gate is the windows-latest CI job producing the installer as a build artifact; no live install is needed for this gate. Rollback: revert the commit range; the CI step is removable on its own.
- P-001-T40: gate is the owner's reboot, autostart and replug observation plus the 30 minute CPU figure, both recorded in docs/hardware-validation.md. Rollback: uninstall and fall back to the previous installer artifact.
- P-001-T41: gate is the macos-latest CI job (fmt, clippy -D warnings, cargo check or test) plus a unit test of the enumeration logic against a mock device list. Rollback: cfg(target_os = "macos") gated; revert the commit range.
- P-001-T49: gate is the owner's observation of enumeration, report sizes and any privacy prompt, recorded in docs/hardware-validation.md. Rollback: no source change; a bad result reopens T41.
- P-001-T42: gate is the CI job itself running green on every push. Rollback: revert the workflow change.
- P-001-T43: gate is the macos-latest CI job (fmt, clippy -D warnings, cargo test) for the encode-vt feature plus the smoke test asserting the first message is a keyframe bundle carrying SPS and PPS and every message is non-empty Annex-B, and a decode/PSNR test (encode 30 frames, explicit flush, decode the Annex-B stream with ffmpeg, PSNR against the source frames on the Y plane); the CI runner has no guaranteed hardware encoder, so this only proves the software VideoToolbox path, an assumption to flag. Rollback: the feature is off by default; revert the commit range.
- P-001-T50: gate is the owner watching the real panel and recording the result in docs/hardware-validation.md. Rollback: no source change; a bad result reopens T43.
- P-001-T44: gate is the macos-latest CI job plus unit tests of the lock file and the placeholder source; interactive tray display is not exercised headlessly on the CI runner, an assumption to flag. Rollback: cfg(target_os = "macos") gated; revert the commit range.
- P-001-T45: gate is the macos-latest CI job producing the bundle or dmg as a build artifact; notarization stays out of scope unless the owner asks. Rollback: revert the commit range; the CI step is removable on its own.
- P-001-T51: gate is the windows-latest CI job building and testing screendock-link with the pipe security descriptor in place (fmt, clippy -D warnings, cargo test), including the two new tests: one builds the real per-user descriptor and confirms a request still round-trips, one confirms a second server cannot squat an already running pipe name; connecting as a different simulated principal and being refused is not directly exercised, since the CI runner has no second interactive user, an assumption to flag. Rollback: revert the commit range; the pipe falls back to CreateNamedPipeW's default security descriptor, which stays functionally correct on a single-user host.
- P-001-T54: gate is the windows-latest CI job building and testing screendock-testkit and the screendock-link session integration tests (fmt, clippy -D warnings, cargo test), both with the transport-hidapi feature on, plus the Linux and macOS jobs staying green with the Unix FakeDock unchanged (D-024). Rollback: revert the commit range; nothing currently depends on this FakeDock existing.
