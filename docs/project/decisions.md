# Decisions

Lasting decisions, oldest first. IDs are sequential and never reused. Source for D-001 to D-014: the hub decisions register in plans/P-001-hub/decisions-register.md.

## D-001 Single owner of the dock via an advisory flock

Date: 2026-12-01 (UTC). Decided by: owner. Source: hub-decisions-register.md, round 2 J2/R31.

Decision: an advisory exclusive flock is taken inside link's hidraw open, by both the daemon and the hub. Whichever process opens the dock second fails with a clear message and exit status 69.

Why: it works across users and needs no runtime directory, unlike a socket-only check that fails when XDG_RUNTIME_DIR is unset (ssh, cron, containers). The alternative, checking only the daemon's control socket, was rejected because it leaves two writers possible when the daemon starts second.

Revisit when: never, unless real hardware shows the lock behaving differently from the test harness (observed in H2.1, not yet run).

## D-002 screendockd ctl removed outright (D1)

Date: 2026-12-01 (UTC). Decided by: owner. Source: hub-decisions-register.md D1.

Decision: remove screendockd ctl with no stub; ship screendockctl as a separate binary with identical subcommands and exit codes.

Why: the suggested default (a stub that prints a moved message) kept a deprecated surface for a release; the owner chose the clean break, accepting that existing scripts fail with an unrecognized subcommand error, a deliberate deviation from the "no behaviour change" goal.

Revisit when: never.

## D-003 screendockctl packaging (D7)

Date: 2026-12-01 (UTC). Decided by: owner. Source: hub-decisions-register.md D7.

Decision: /usr/bin/screendockctl ships inside the screendockd deb and rpm, with no separate screendockctl package. The hub package only Recommends screendockd (no hard dependency) and keeps its own udev rule file 99-screendock-hub.rules.

Why: the suggested default (a) kept packages minimal but forced installing two files together for one working control client; the owner's choice (b) avoids that at the cost of coupling screendockctl to the daemon package.

Revisit when: a third package needs the control client without the daemon.

## D-004 H2.1 panel smoke test is mandatory before stage 3

Date: 2026-12-01 (UTC). Decided by: owner. Source: hub-decisions-register.md, round 2.

Decision: the panel smoke test (H2.1) must pass before any stage 3 work starts.

Why: it is the only proof that the workspace split caused no behaviour change on the physical panel; without it a later H3.1 failure cannot be attributed to the split or to the new engine.

Revisit when: never.

## D-005 One workspace version for all crates (D2)

Date: 2026-12-01 (UTC). Decided by: owner. Source: hub-decisions-register.md D2.

Decision: a single [workspace.package] version applies to every crate, tag v<version> unchanged.

Why: keeps the existing rule that every commit bumps one version; per-crate versions would need new tag and release workflow logic.

Revisit when: a crate needs to be published independently to crates.io.

## D-006 Dependency rule: target-gated platform crates allowed (D3)

Date: 2026-12-01 (UTC). Decided by: owner. Source: hub-decisions-register.md D3.

Decision: no unconditional Linux-only dependencies in link, widgets or hub; target-gated ones (libc under cfg(unix), zbus for MPRIS) are allowed.

Why: the strict alternative needed two more crates (screendock-hidraw, screendock-sources-linux) and changed the workspace layout for no behavioural gain.

Revisit when: a platform split becomes necessary for licensing or build-time reasons.

## D-007 The .crate release asset (D9)

Date: 2026-12-01 (UTC). Decided by: owner. Source: hub-decisions-register.md D9.

Decision: keep cargo package --workspace --allow-dirty as a release asset if the installed cargo supports it, else drop the asset; do not publish the library crates.

Why: the repo is not ready for crates.io; publishing would expose unstable library APIs.

Revisit when: the project decides to publish a library crate.

## D-008 Packaging files move to src/screendockd/packaging/ (D10)

Date: 2026-12-01 (UTC). Decided by: owner. Source: hub-decisions-register.md D10.

Decision: unit files, udev rules, launchers and debian/rpm scriptlets move to src/screendockd/packaging/; scripts stay in deploy/.

Why: keeps the daemon's packaging next to its crate without moving everything, which would complicate history for no benefit.

Revisit when: never; task 2.12 executes this and is still open.

## D-009 Hub config file is separate from the daemon's (D11)

Date: 2026-12-01 (UTC). Decided by: owner. Source: hub-decisions-register.md D11.

Decision: the hub reads and writes $XDG_CONFIG_HOME/screendock-hub/hub_cfg.toml, reusing link's [display]/[encode]/[device]/[control] sections; it never shares screendockd's screendock_cfg.toml.

Why: a shared file needs a merge policy and a lock; keeping them separate avoids the daemon and hub writing over each other.

Revisit when: never.

## D-010 Installed daemon units are masked, not conflicted, next to the hub

Date: 2026-12-01 (UTC). Decided by: owner. Source: hub-decisions-register.md, round 2 R32.

Decision: document systemctl mask of the three system units in docs/install.md and rely on the shared flock; no package-level Conflicts.

Why: Conflicts is too strong because the daemon stays a supported product on its own; the lock already prevents two writers on an unmasked machine.

Revisit when: a user reports data loss or confusion from an unmasked daemon racing the hub.

## D-011 Second hub launch opens settings over the control socket (round 2)

Date: 2026-12-01 (UTC). Decided by: owner. Source: hub-decisions-register.md, Group B.

Decision: a second hub launch asks the running instance to open its settings window over the hub control socket, then exits 0, instead of refusing to start.

Why: with close-to-tray, refusing would strand a user whose tray icon is missing with no way back into the window.

Revisit when: never.

## D-012 Version ladder with no final cap (Q1)

Date: 2026-12-01 (UTC). Decided by: owner. Source: hub-decisions-register.md Q1.

Decision: work starts at 2.0.0; minor per stage (2.0 design, 2.1 stage 2, 2.2 stage 3, 2.3 stage 4, 2.4 stage 5, 2.5 stage 6), patch per commit, no final version or cap. A fix forward always takes the next free patch; a version is never reused.

Why: ladder numbers are positions, not a release schedule; a cap would need renumbering every time a fix-forward patch shifts later tasks.

Revisit when: the owner decides to set a 1.0-style public release cap.

## D-013 License wording allows WTFPL and ISC (J3)

Date: 2026-12-01 (UTC). Decided by: owner. Source: hub-decisions-register.md J3.

Decision: the dependency license rule becomes "permissive license compatible with MIT", explicitly covering WTFPL and ISC, rather than a fixed list of MIT/Apache-2.0/BSD/Unlicense/OFL.

Why: the fixed list would reject ffmpeg-next (WTFPL), which the repo already ships.

Revisit when: a dependency appears under a license outside this wider definition.

## D-014 All development on main (D8)

Date: 2026-12-01 (UTC). Decided by: owner. Source: hub-decisions-register.md D8.

Decision: all stage 2 work (and by extension the rest of the programme) happens on main, one normal push per batch, no force push, no history rewrite; rollback is a revert of the commit range at a new, higher version.

Why: matches how the repo already works; a branch with a draft PR is safer for publishing but CI only runs on pushes and PRs to main, so a branch needs extra machinery for no clear benefit here.

Revisit when: never, unless CI policy changes to support branch builds cleanly.

## D-015 Offline-first Windows and macOS, VMs after Linux validation

Date: 2026-12-03 (UTC). Decided by: owner. Source: Q-001, Q-002.

Decision: execute all Windows and macOS development and testing that does not need live hardware or a VM now, through cross builds, mock or loopback transports, golden-byte encoder tests and the windows-latest and macos-latest CI runners; a Windows VM and a macOS VM (or real hosts) are provisioned only after the Linux hub is validated on the real dock, through the new gate task P-001-T46.

Why: the previous default on both Q-001 and Q-002 waited for Windows host access or a Mac before any Windows or macOS code existed, which blocked work that never needed a dock in the first place; provisioning the VMs immediately instead was rejected because the real validation signal, the Linux hub proven on the real dock, had not happened yet, and parallelizing platform work ahead of that signal risks building against an unvalidated engine.

Revisit when: the Linux hub is validated on the real dock (P-001-T33 done), at which point P-001-T46 provisions the VMs.

## D-016 Idle CPU bar default confirmed

Date: 2026-12-03 (UTC). Decided by: owner. Source: Q-003.

Decision: the idle CPU bar for the hidden hub window stays at under 3 percent of one core above the same hub run with --headless, to be confirmed once real numbers exist.

Why: this was already the stated default in Q-003, and the owner's answer keeps it rather than tightening or loosening it ahead of any measurement.

Revisit when: a real measurement on the panel contradicts the bar.

## D-017 No version cap, confirms D-012

Date: 2026-12-03 (UTC). Decided by: owner. Source: Q-004.

Decision: there is no final version or cap on the version ladder; D-012 stands unchanged.

Why: D-012 already reasoned that ladder numbers are positions, not a release schedule, and the owner's answer repeats that default rather than setting a cap now.

Revisit when: the same condition as D-012, the owner decides to set a 1.0-style public release cap.

## D-018 Windows transport uses windows-sys, not the hidapi crate

Date: 2026-12-03 (UTC). Decided by: orchestrator. Source: P-001-T8.

Decision: the Windows HID transport is written against the `windows-sys` crate, enabled only on Windows by a target-gated dependency, behind the `transport-hidapi` feature.

Why: the `hidapi` crate compiles C unconditionally on macOS and depends on `libc` on every platform, which breaks the macOS cross check and the dependency rule that keeps `libc` out of non-Unix trees. The cost is a small amount of unsafe Win32 code of our own.

Revisit when: the live Windows probe shows the Win32 path misbehaving.

## D-019 Windows control named pipe ships with the default security descriptor for now

Date: 2026-12-03 (UTC). Decided by: orchestrator. Source: P-001-T36.

Decision: the Windows named pipe control adapter (`adapters/control/pipe.rs`) is created with `CreateNamedPipeW`'s default security descriptor (a null `SECURITY_ATTRIBUTES` pointer), not a descriptor restricted to the current user. The gap is tracked as a new task, P-001-T51, rather than closed in this commit, and a Windows `FakeDock` for `screendock-testkit` (an in-memory duplex `HidDevice`, so `screendock-link` and a future `screendock-hub`'s session-level tests could run on Windows CI) is deferred alongside it, since building one well needs the same session-protocol surface the Unix `FakeDock` already carries and is not a small addition on its own.

Why: Windows's default named pipe DACL still grants access only to interactively logged on users and the pipe's creator, not to "Everyone" or network clients, since `PIPE_REJECT_REMOTE_CLIENTS` is already set and a named pipe is unreachable over the network by its own namespace rules; but on a multi-user host with more than one interactive session, another local, unprivileged user could in principle open the pipe, which the Unix control socket's `0600` mode rules out entirely. Building a correct restricted-to-one-SID `SECURITY_DESCRIPTOR` through `windows-sys` (no safe builder, `ConvertStringSecurityDescriptorToSecurityDescriptorW` or manual SID/ACL construction) needs either a new `windows-sys` feature or hand-written SID/ACL code neither offline-tested nor verifiable without a live multi-user Windows host, and the control pipe's current blast radius is limited to a few get/set operations, not the dock's HID channels, so tightening it now was judged lower value than keeping this task narrowly scoped to the ports already listed in the plan (control pipe, `edid_cache`, discovery, the lock). A Windows `FakeDock` was judged a genuine but separable task: the compile risk it exists to catch (testkit failing to build on the Windows target) is already closed by the `#[cfg(unix)]` gate the Unix `FakeDock` carries, so nothing currently depends on the Windows variant existing.

Revisit when: P-001-T51 is scheduled, or a live Windows host shows another local user actually reaching the pipe.

Update (2026-12-03): the security descriptor half of this gap is closed by D-023; the Windows `FakeDock` half stays open as P-001-T54.

## D-020 Media Foundation encoder uses the `windows` crate, not `windows-sys`

Date: 2026-12-03 (UTC). Decided by: orchestrator. Source: P-001-T37.

Decision: the Media Foundation H.264 encoder adapter (`adapters/encode/media_foundation/encoder.rs`, feature `encode-mf`) is written against the `windows` crate rather than the `windows-sys` crate the HID transport and the control pipe use. It is added as a second `[target.'cfg(windows)'.dependencies]` entry in `screendock-link`'s manifest, so it is just as target-gated as `windows-sys` and never reaches a non-Windows build's dependency tree; its own dependency tree is pure Rust bindings crates (`windows-core`, `windows-link`, ...) with no C compiler step and no `libc`, so `deploy/check-trees.sh`'s Windows-tree checks (no `libc`, no Linux-only crates) stay green with it present.

Why: `windows-sys` 0.61 ships no Media Foundation bindings at all (checked directly: its `Cargo.toml` has no `Win32_Media_MediaFoundation` feature, and no `IMFTransform` or `MFTEnumEx` symbol exists anywhere in its source), so D-018's choice does not extend here; writing `MFTEnumEx`, `IMFTransform`, `IMFMediaType`, `IMFSample`, `IMFMediaBuffer` and `ICodecAPI` by hand as raw COM vtables, with their GUIDs and layouts copied out of the Windows SDK headers, carries a much higher risk of a subtle ABI mistake than using the one crate that already generates and tests those bindings; the plan this task comes from already named the `windows` crate for this encoder before any of D-018's `windows-sys` reasoning existed, so this is not a reversal of that decision, only a narrower one scoped to Media Foundation. The pure config/NV12/parameter-set logic stays in `cfg`-free modules with no Media Foundation import at all, so it is still built and unit tested on Linux; only the real `MediaFoundationEncoder` behind `cfg(windows)` depends on `windows`, and it was cross-checked with `cargo check`/`cargo clippy --all-targets -D warnings` for both `x86_64-pc-windows-msvc` and `x86_64-pc-windows-gnu` before this commit, which caught two real bugs (an invalid private re-export and writing through a `ManuallyDrop` union field, which the compiler refuses because it would run the destructor of whatever was there before).

Revisit when: a live Windows host or the `windows-encode-mf` CI job shows the encoder itself misbehaving, or a future `windows-sys` release adds Media Foundation bindings and the crate count is worth collapsing back to one.

## D-021 macOS HID transport uses `io-kit-sys`, which pulls `libc` the same way every other Unix target already allows

Date: 2026-12-03 (UTC). Decided by: orchestrator. Source: P-001-T41.

Decision: the macOS HID transport adapter (`adapters/transport/hidapi/device_macos.rs`, `discovery_macos.rs`, feature `transport-hidapi`) is written against the `io-kit-sys` crate (raw IOKit bindings: `IOHIDManager`, `IOHIDDevice`, the `IORegistryEntry`/`IOService` calls the interface-number walk needs) plus its own `core-foundation-sys` and `mach2` dependencies for the CoreFoundation types and the run loop wait, all three added only under `[target.'cfg(target_os = "macos")'.dependencies]`, never reaching a non-macOS build's dependency tree. `mach2` 0.5 depends on `libc`, so this target's tree carries `libc` the same way `screendock-link`'s existing `[target.'cfg(unix)'.dependencies]` table already does for every other Unix target, macOS included: `deploy/check-trees.sh` only ever asserted the absence of `libc` on the Windows target (`cargo tree ... --target x86_64-pc-windows-msvc | grep libc`), a check this decision leaves untouched, and extends the script's existing Linux-only crate check to also run against `aarch64-apple-darwin`, confirming none of `x11rb`, `rustix`, `memmap2`, `signal-hook`, `zbus`, `pipewire` or `ashpd` ever reach that target either.

Why: the `hidapi` crate was already ruled out for this crate by D-018 (it compiles its bundled C library unconditionally on macOS, needing a macOS SDK and a C compiler this repo's build hosts don't carry) and depends on `libc` unconditionally on every target regardless of platform, which is a different and wider problem than this decision's `cfg`-gated one. `io-kit-sys` ships no build script beyond emitting `cargo:rustc-link-lib=framework=...` directives for the system IOKit and CoreFoundation frameworks, so `cargo check` for `aarch64-apple-darwin` and `x86_64-apple-darwin` needs neither a macOS SDK nor a C compiler (confirmed directly: both checked clean on a Linux build host with the two targets installed through `rustup` and no SDK present); only an actual link step, building a runnable binary rather than checking a library, would need the real frameworks, and that step waits for the live macOS host (P-001-T49). `libc` itself was never the problem D-006 and D-018 were guarding against; the problem was always `hidapi`'s unconditional, not-`cfg`-gated spread of it onto every target including ones that should never carry it. This target-gated use carries none of that risk.

Revisit when: the live macOS probe (P-001-T49) shows the IOKit calls themselves misbehaving, or a future `io-kit-sys` release drops its `mach2` dependency and the `libc` pull goes away on its own.

## D-022 macOS VideoToolbox encoder uses the `objc2-video-toolbox` family, not hand-written extern blocks

Date: 2026-12-03 (UTC). Decided by: orchestrator. Source: P-001-T43.

Decision: the VideoToolbox H.264 encoder adapter (`adapters/encode/videotoolbox/encoder.rs`, feature `encode-vt`) is written against `objc2-video-toolbox`, `objc2-core-media`, `objc2-core-video` and `objc2-core-foundation`, all added only under `[target.'cfg(target_os = "macos")'.dependencies]`, never reaching a non-macOS build's dependency tree. None of them ship a build script beyond the same kind of `cargo:rustc-link-lib=framework=...` directives `io-kit-sys` already emits for the HID transport (see D-021), so `cargo check` and `cargo clippy` for both `aarch64-apple-darwin` and `x86_64-apple-darwin` need neither a macOS SDK nor a C compiler; this was checked directly on a Linux build host with the two targets installed through `rustup` and no SDK present, and both came back clean. The `encoder.rs` module itself bridges two independent bindings for the same C ABI where needed: it builds matching dictionaries, booleans and numbers with the same raw `core-foundation-sys` calls `adapters::transport::hidapi::device_macos` already uses (see D-021), then casts the resulting pointers to `objc2_core_foundation::CFType`/`CFDictionary` references, since `objc2-video-toolbox`'s own function signatures are written against that crate's types rather than `core-foundation-sys`'s. Every cast is documented inline as the standard "two bindings over one opaque `CFTypeRef`" pattern, not a type punning risk specific to this code.

Why: hand-writing the `VTCompressionSessionCreate`/`VTSessionSetProperty`/`VTCompressionSessionEncodeFrame`/`CMSampleBuffer`/`CVPixelBufferCreateWithPlanarBytes` surface as raw `extern "C"` blocks (the approach D-018 and D-020 took for Media Foundation, before settling on the `windows` crate for the one module `windows-sys` could not cover) would mean getting several structs' exact field layouts and a page of parameter set/plane-pointer semantics right by hand, with no existing high-level Rust binding for VideoToolbox's C API shape to check against; `objc2-video-toolbox` and its sibling crates are machine-generated from Apple's own headers by the same `header-translator` tool the wider `objc2` project uses for every other Apple framework, so the risk of a transcription mistake in a struct layout or a calling convention is materially lower than writing it all by hand, the same reasoning D-021 already applied to IOKit. The alternative of a safer, higher-level video encoding crate (e.g. one of the handful of hobby VideoToolbox wrapper crates on crates.io) was rejected because none of them expose the specific low-latency, no-frame-reordering, forced-keyframe, synchronous-drain control this crate's protocol needs without being rewritten anyway, and would add a second maintenance surface for the same APIs `objc2-video-toolbox` already binds directly.

Revisit when: the `macos-encode-vt` CI job or a live Mac host shows the encoder itself misbehaving, or a future `objc2-video-toolbox` release adds a safe wrapper for property dictionaries that removes the need for the `core-foundation-sys` bridging casts.

## D-023 Windows control named pipe is restricted to the current user's SID via an SDDL string, closing D-019

Date: 2026-12-03 (UTC). Decided by: orchestrator. Source: P-001-T51.

Decision: every instance of the Windows named pipe control adapter (`adapters/control/pipe.rs`) is created with an explicit `SECURITY_ATTRIBUTES` whose DACL grants `GENERIC_ALL` to the current process token's user SID only, built from an SDDL string (`D:P(A;;GA;;;<sid>)`) fed to `ConvertStringSecurityDescriptorToSecurityDescriptorW`, rather than a hand built ACL (`InitializeAcl`/`AddAccessAllowedAce`/`SetSecurityDescriptorDacl`). The SID itself comes from `OpenProcessToken` plus `GetTokenInformation(TokenUser)` plus `ConvertSidToStringSidW`. SYSTEM and the built-in Administrators group are not added, since the daemon and its control clients always run as the same desktop user and this is not a service. The very first instance also sets `FILE_FLAG_FIRST_PIPE_INSTANCE`, so `PipeControlServer::start` fails with a clear error (mapped from `ERROR_ACCESS_DENIED`) if a pipe instance under the name already exists, instead of silently joining one this process does not control the descriptor of. The SDDL string formatting itself lives in a new, non-`cfg(windows)` module, `adapters/control/pipe_security.rs`, so it is unit tested on every platform including this repo's Linux build hosts; only the real SID lookup and the two conversion calls stay `cfg(windows)`. Two new Windows-only tests were added to `pipe.rs`: one builds the real descriptor end to end and confirms a request still round-trips through a restricted pipe, and one confirms a second `PipeControlServer::start` for the same name is rejected (the squatting case `FILE_FLAG_FIRST_PIPE_INSTANCE` exists to catch). A Windows `FakeDock` for `screendock-testkit`, D-019's other deferred half, stays deferred as P-001-T54; it needs the same session-protocol surface the Unix `FakeDock` already carries and is not a small addition on its own, unlike this descriptor work.

Why: D-019 left the pipe on `CreateNamedPipeW`'s default security descriptor because building a correct restricted-to-one-SID descriptor through `windows-sys` looked, at the time, like it needed either a new `windows-sys` feature or hand-written SID/ACL code neither offline-tested nor verifiable without a live multi-user Windows host. The feature gap was real but narrow (`Win32_Security_Authorization`, already present in `windows-sys` 0.61 for `ConvertStringSecurityDescriptorToSecurityDescriptorW` and `SDDL_REVISION_1`) and the SDDL-string approach turns the one part of this chain that is worth testing offline, the SID-to-DACL-string formatting, into a pure function with no Windows dependency at all, leaving only the SID lookup and the two conversion calls as `cfg(windows)` code that `cargo check`/`cargo clippy --all-targets -D warnings` for both `x86_64-pc-windows-msvc` and `x86_64-pc-windows-gnu` already cross-check on every commit. `ConvertStringSecurityDescriptorToSecurityDescriptorW` was chosen over a hand built ACL because it is a single documented call with a well known deallocation rule (`LocalFree`, not `CloseHandle`), rather than several `windows-sys` calls (`InitializeAcl`, `AddAccessAllowedAce`, `SetSecurityDescriptorDacl`) whose buffer-sizing and ACE-layout details carry more chances for a subtle mistake with the same offline-verification limits D-019 already flagged; the actual `CreateNamedPipeW`/`ConnectNamedPipe`/`CreateFileW` behavior this descriptor feeds into can still only be exercised on the `windows-latest` CI runner, not locally, the same caveat D-019 and every other Windows adapter decision in this file already carries.

Revisit when: a live Windows host with more than one interactive session shows another local user still reaching the pipe (which would mean this descriptor is wrong, not merely untested further), or P-001-T54 (the Windows `FakeDock`) is scheduled.

## D-024 Windows FakeDock is an in-memory duplex over HidapiHandle, sharing a platform neutral scripted core with the Unix FakeDock

Date: 2026-12-03 (UTC). Decided by: orchestrator. Source: P-001-T54.

Decision: `screendock-testkit`'s simulated dock is split into three modules: `fake_dock/common.rs`, platform neutral, carrying the scripted protocol behaviour (`run`/`handle_host_report`/`tick`/`drain_video`) and the non-OS-specific half of `FakeDock`'s API, generic over a small `DockLink` trait (`recv`/`send` on one whole report at a time); `fake_dock/unix.rs` (`cfg(unix)`, unchanged behaviour), implementing `DockLink` for `UnixDatagram` and returning `HidrawHandle`s; and a new `fake_dock/windows.rs` (`cfg(windows)`, behind this crate's own `transport-hidapi` feature, which forwards to `screendock-link/transport-hidapi`), implementing `DockLink` over a `std::sync::mpsc` channel pair per interface and returning `HidapiHandle<InMemoryOpener>`s through a new `InMemoryHidDevice`/`InMemoryOpener` pair of `HidDevice`/`HidDeviceOpener` impls. The dock thread itself still runs exactly as before, just driven by whichever `DockLink` its backend supplies. The session integration tests in `screendock-link/tests/session` (`dock.rs`, `handshake.rs`) needed no changes beyond cfg-gating the three tests that open the Unix-only `hidraw` adapter directly rather than through `FakeDock`; every test that goes through `FakeDock::spawn`/`spawn_with_video` now runs on both platforms unchanged, since both backends' handles already implement `DockTransport`. The `windows-latest` CI job now builds and tests `screendock-testkit` and the session tests with the testkit's `transport-hidapi` feature on, and lints both crates with it.

Why: the two platforms' real transports (a Unix socketpair wrapped in `HidrawHandle`, an in-memory duplex wrapped in `HidapiHandle`) are different enough at the OS level that sharing code at that layer was not attempted; what both backends actually need identically is the dock's *script* (what it announces, replies and heartbeats, and when), which has nothing OS-specific in it and was already a single, carefully worked out state machine in the old `dock.rs`. Factoring that script out behind a two-method `DockLink` trait (rather than, say, generic byte streams or a full duplex `Read`/`Write` abstraction) keeps the shared core's contract exactly as narrow as both backends can trivially satisfy: a datagram socket's `recv`/`send` and an `mpsc` channel pair's `recv_timeout`/`try_recv`/`send` both map onto it with no adapter logic of their own needed. `mpsc::Sender`/`Receiver` were chosen over a hand rolled `Mutex`+`Condvar` queue (mentioned as an alternative) because they already give exactly the blocking-with-timeout (`recv_timeout`) and nonblocking (`try_recv`) primitives `unix.rs`'s `set_read_timeout`/nonblocking socket configuration needed matched, with no custom wait/notify logic to get right or verify; the one gap, `Receiver` not being `Clone`, is closed with an `Arc<Mutex<Receiver<_>>>` on the host side only, so `HidapiHandle::try_clone`'s reader/writer split still shares one real queue, the same thing two `CreateFileW` handles to the same real device path would give the genuine Windows device.

Revisit when: the `windows-latest` CI job's session tests show a race the Unix backend never had (the two backends' exact blocking semantics are not bit-for-bit identical, only equivalent enough for every existing scripted behaviour), or a future `screendock-hub` session-level test needs something from `FakeDock` this split does not yet expose identically on both platforms.

