# Architecture

The cargo workspace rooted at `src/Cargo.toml` holds the crates below and the one version of the workspace and the shared dependency versions. `screendock-link` (`src/screendock-link`) is the dock side: protocol, session, transport, encode, control, pipeline and the shared config sections. `screendock-capture` (`src/screendock-capture`) is the screen side and builds on Linux only: capture backends, virtual monitors, the display policy, the live settings model and the supervisor. `screendockd` (`src/screendockd`) has a library and a binary and holds the command line, the hardware validation tools and the config file loading, and composes the two libraries into the daemon; the binary (`src/main.rs`) only calls `cli::run`, which holds the command line. The daemon is one process: a video loop for capture, encode and framing on the calling thread, a dock session (heartbeat, MI_00 reader and handshake controller threads) on MI_00, all talking to the dock through hidraw, and a supervisor thread that owns the live settings and serves the control socket and SIGHUP.

## Data flow

```text
capture -> encode -> framing -> DockTransport (MI_01, Report ID 2)   [only while the session is armed]
core::session: heartbeat thread  -> framing -> DockTransport (MI_00, Report ID 1, writes)
               reader thread     <- DockTransport (MI_00, reads the dock's JSON, answers the EDID passthrough)
               controller thread    handshake, silent-dock arming (`AssumedActive`), loss detection, redo
adapters::transport::discovery resolves the two /dev/hidrawN paths once at startup
adapters::transport::hidraw implements DockTransport on those nodes
```

Session arming rule: video is allowed in `Active` (every reply seen) and in `AssumedActive`. `AssumedActive` is entered when the ready wait or a reply wait times out, including when the dock sent no MI_00 message at all; the full handshake message sequence is sent in that case too, because a silent dock still processes it. Heartbeats continue and the reader keeps draining while armed. A later ready announcement, repeated heartbeat write failures or repeated video write failures send the controller back through the full handshake.

The dock exposes two HID interfaces under one VID/PID. MI_00 is the JSON-RPC control channel (Report ID 1) and MI_01 is the video channel (Report ID 2). `/dev/hidrawN` numbering is not stable, so nodes are resolved by sysfs interface number.

## Modules

| Module | Role | Status |
|---|---|---|
| `adapters::transport::discovery` | Resolves MI_00 and MI_01 hidraw paths from sysfs into the `Mi00Path` and `Mi01Path` newtypes, matching the vendor and product IDs in `DeviceIds` (the dock's by default, overridable from the `[device]` config) | Implemented, unit tested against a synthetic sysfs tree |
| `protocol::framing` | Pure functions and types for the 16-byte header, chunking and parsing: `ReportId`, `PixelWidth`, `PixelHeight`, `PictureSize`, `FrameHeader`, `MessageBuilder`, `frame_message`, `parse_chunks` | Implemented, unit and integration tested |
| `ports::transport` | `DockTransport` trait (channel, `write_chunks`, `read_report`, `read_message`, `wait_readable`, `try_clone`), `TransportError` and `WriteTimings`; the `EdidStore` trait for the cached dock EDID | Implemented |
| `protocol::edid` | `Edid::parse`: the dock's EDID base block, name, timings and per block checksums, with `EdidMode`, `DisplayName` and `EdidError` | Implemented, unit tested with the dock's own bytes |
| `core::display_info` | `DisplayInfo::resolve`: the panel facts from the dock's EDID, the cache or the configured size, and the read-only `edid-*` keys | Implemented, unit tested |
| `adapters::transport::edid_cache` | `FileEdidStore`, the `EdidStore` implementation over one file in the state directory | Implemented, unit tested |
| `adapters::transport::hidraw` | `HidrawHandle`, the `DockTransport` implementation: owns one open node, writes chunks with `write(2)`, reads and parses messages, duplicates the descriptor (`try_clone`) and waits for readability with `poll(2)` (`wait_readable`) | Implemented, loopback tested. Requires on-device validation |
| `protocol::heartbeat` | The `SessionId` newtype and the exact heartbeat text | Implemented, unit tested |
| `tools::heartbeat_loop` | `run_heartbeat_loop`: a paced send loop on MI_00 used by the validation tools | Implemented, loopback tested |
| `protocol::messages` | Exact bytes of every host message on MI_00 other than the heartbeat | Implemented, unit tested |
| `protocol::inbound` | `InboundAssembler` and `parse_dock_message`: reassembly and classification of the dock's MI_00 messages | Implemented, unit tested |
| `core::session` | The MI_00 dock session over any `DockTransport`: `Session`, `SessionHandle`, `SessionState`, `SessionSettings` and the handshake state machine, split into `settings`, `state`, `events`, `reader`, `heartbeat` and `controller` modules. See [protocol-implementation.md](protocol-implementation.md#session-handshake) |
| `screendock_testkit::fake_dock` | A simulated dock over Unix datagram socket pairs, in the `screendock-testkit` crate, used by session, daemon and validation tests. Not used by the daemon | Implemented, loopback tested. Requires on-device validation |
| `protocol::annexb` | Splits an Annex-B H.264 stream into dock messages (keyframe bundle, single inter-frame NALs) | Implemented, unit tested |
| `tools::validation` | Replay timing and heartbeat isolation routines used by the CLI. They run the dock session first when video is sent with an MI_00 handle | Implemented, loopback tested. Requires on-device validation |
| `cli` | Argument definitions (`args`), shared helpers (`support`), `vdisplay` (`probe`, `cleanup`) and one handler per subcommand (`discover`, `capture`, `run`, and with feature `tools` `replay`, `isolate`, `bench`). It is the composition root: it builds the adapters and passes them to the app, the core and the tools | Implemented |
| `utils::config` | Loads the TOML config through a four step path resolution | Implemented |
| `utils::logging` | Initializes `tracing` from the config level or `RUST_LOG` | Implemented |
| `utils::types` | The configuration structs and enums and `ConfigError`, plus the plain value types shared by several layers: `PixelWidth`, `PixelHeight` and `PictureSize` | Implemented |
| `ports::encode` | `Encoder` trait, `VideoMessage`, `EncoderSettings` and `EncodeError`. See [encoding.md](encoding.md) | Implemented |
| `adapters::encode` | Message policy (`messages_from_packet`), `create_encoder`, libx264 encoder (`adapters::encode::ffmpeg`, feature `encode-ffmpeg`), prerecorded test encoder (`adapters::encode::prerecorded`). See [encoding.md](encoding.md) | Implemented. libx264 verified in CI against the ffmpeg decoder; not compilable on hosts without libav development files. Requires on-device validation |
| `protocol::display` | `DisplayGeometry`: validated width, height and orientation, header size | Implemented, unit tested |
| `core::policy` | Session timing defaults and polling constants | Implemented |
| `protocol::control` | The control wire format: `ControlRequest` and `ControlResponse` as one JSON object per line, with a 4096 byte request cap. See [control.md](../ops/control.md) | Implemented, unit tested |
| `ports::command` | `Command` (a request with its reply sender, a reload, a display event from a watcher, or a stop), the work the supervisor takes | Implemented |
| `ports::control` | `ControlCall` (a request with its reply sender), the `ControlSink` the server hands each call to, `ControlClient` and `ControlError` | Implemented |
| `adapters::control` | `ControlServer` (the 0600 Unix socket and its accept thread, removed on drop) and `UnixControlClient`; `socket_path` resolves the path from the config | Implemented, unit tested, tested against the daemon binary |
| `app::supervisor` | `Supervisor`, the single owner of the live settings: handles `Command`s, validates and classifies each change with `plan_change_with`, applies it through a `PipelineHandle` or rejects it, and answers `status` and `get`. Config reload and SIGHUP use the same path. See [control.md](../ops/control.md#changing-settings) | Implemented, unit tested |
| `core::reconfig::transaction` | The `Reconfig` transaction over a `ReconfigTarget`: prepare, commit, verify and rollback as typestates | Implemented, unit tested |
| `core::reconfig::keys` | The names of the live settings on the control interface: `SettingKey`, `setting_values`, `changed_keys` and `answer_read`, which answers `status` and `get` | Implemented, unit tested |
| `core::keyframe` | `KeyframeClock`: which frames the encoder is asked to make keyframes, with an interval that can change while it runs | Implemented, unit tested |
| `pipeline::state` | `PipelineState` (hand-over of bit rate and keyframe interval from the supervisor to the video loop), `PipelineKnobs`, `EncoderBuilder` and `probe_build` | Implemented, unit tested |
| `app::pipeline` | `EncoderPipeline`, the `PipelineHandle` of a running daemon, and the conversion from `LiveSettings` to `PipelineKnobs` | Implemented, unit tested |
| `core::display_policy` | Pure display policy: `decide` chooses mirror or a virtual monitor mechanism (`X11Randr` with its tier, `Mutter`, `Portal`, `Wlroots`) from `DisplayFacts` and the `[virtual_display]` section, `virtual_support` reports `Supported`, `Unsupported` with a reason or `Unknown`, and `place_monitor` computes the monitor rectangle from the placement, anchor and size | Implemented, unit tested |
| `ports::display` | `DisplayFacts` (display server, desktop, outputs, RandR version, spare output, Mutter ScreenCast, portal source types, sway socket), `OutputFacts`, `OutputId` and `Rect`, plus the virtual monitor interfaces: `VirtualDisplay` (creates a monitor from a `MonitorSpec`), `VirtualMonitor` (a handle that removes the monitor when dropped), `DisplayProvider` (gathers facts and builds the display for a policy decision), `MonitorName` (printable ASCII, at most 32 characters) and `VdisplayError` | Implemented, unit tested |
| `core::reconfig` | The live settings model: `LiveSettings` (every setting that can change while the daemon runs), `SettingsPatch` (a validated partial change), `ChangeClass`, `ReconfigAction`, `ReconfigPlan` and the pure `plan_change`. See [Live settings and change classes](#live-settings-and-change-classes) | Implemented, unit tested |
| `app::monitor` | `MonitorManager` (creates, moves, resizes and removes the virtual monitor as the live settings change, and reports the capture area) and `MonitorPipeline` (an `EncoderPipeline` that runs the monitor steps of each change first). See [virtual-display.md](virtual-display.md) | Implemented, unit tested; verified on Xorg with the dummy driver |
| `pipeline::dock` | The dock session plus the capture, encode, frame and write loop with the error policy; video is written only while the session is armed. See [daemon.md](../ops/daemon.md) | Implemented, tested against Xvfb and loopback files. Requires on-device validation |
| `tools::bench` | CPU time measurement of capture plus encode | Implemented, unit tested. Measurement on the target host is pending |
| `ports::frame_source` | `FrameSource` trait the video loop reads from, `Frame`, `PixelFormat`, `FrameError`, `Rect`, `CaptureArea`, `CaptureTarget` and `DEFAULT_MONITOR_NAME` | Implemented, unit tested |
| `ports::capture` | `CaptureBackend` trait and `CaptureError`; the frame types stay reachable at this path. `adapters::capture::source::CaptureSource` serves a backend as a `FrameSource`, and `adapters::capture::watch::WatchedSource` wraps any `FrameSource` and reports a stream that renegotiates its size. See [capture.md](capture.md) | Implemented, unit tested |
| `adapters::capture` | `create_backend` and session detection, XShm X11 backend (`x11_shm`), portal and PipeWire Wayland backend (`wayland_portal`, feature `capture-wayland`), which also attaches to a monitor's PipeWire node | Implemented. X11 verified against Xvfb. The node attach is verified on headless GNOME Shell. The portal path requires on-session validation. See [capture.md](capture.md) |
| `adapters::display` | `SystemDisplayProvider` gathers `DisplayFacts` from the X server through RandR (outputs and their rectangles, RandR version, a free output) and from the environment on Wayland, and builds `MirrorDisplay`, which hands out the rectangle of an existing output, `PortalVirtualDisplay`, which asks the desktop portal for a virtual source and reads the portal's source types, `WlrootsHeadlessDisplay`, which makes headless sway outputs over the sway IPC socket, `MutterVirtualDisplay`, which makes monitors through `org.gnome.Mutter.ScreenCast` and hands out their PipeWire node, and `X11RandrDisplay`, which makes monitors through RandR as a real output or a bare monitor and undoes them on drop, with the recovery file in `recovery`. The files are `facts` (the facts of the X server and of the session), `mirror`, `x11_randr` with `randr` (the `XRandr` connection), `recovery`, `portal`, `mutter`, `wlroots` with `sway_ipc` (the sway IPC client), and `watch` with `follow` (the sources a watcher reads: RandR for X11, sway `output` events for sway). `MonitorWatcher` in `watch` reports changes made to the monitor from outside the daemon as `DisplayEvent`s, with the daemon's own changes announced through a shared expected rectangle. See [virtual-display.md](virtual-display.md) | Implemented. Facts verified on Xorg with the dummy driver, see [hardware-validation.md](../dev/hardware-validation.md) |

## Types per directory

Every source directory has a `types.rs` that holds the declarations of that directory: structs, enums, traits (the port interfaces), type aliases, constants, `thiserror` error enums and their trivial `Default`, `From`, `Deref` and `AsRef` implementations. Behaviour stays in the logic files of the directory: inherent `impl` blocks with logic, functions, state machines and threads. A logic file re-exports the public types it used to declare, so `protocol::framing::ReportId`, `ports::capture::Frame` and every other public path are unchanged. Fields that only the logic files of the same directory touch are `pub(super)` in `types.rs`. Types are placed in the lowest layer that can hold them: `utils/types.rs` holds the newtypes and the picture size that `protocol`, `core`, `adapters`, `tools` and `cli` all use, and `protocol::framing` re-exports them.

| Directory | `types.rs` holds |
|---|---|
| `utils` | `Config` and its section structs (in `screendockd`), `CaptureBackendChoice`, `DisplayMode`, `Placement`, `WaylandBackend`, `FallbackPolicy`, `VirtualDisplayConfig` (in `screendock-capture`), `X264Preset`, `EdidSource`, `ControlConfig`, `ConfigError`, the config path constants, the logging environment variable name, `PixelWidth`, `PixelHeight`, `PictureSize` |
| `protocol` | `ControlRequest`, `ControlResponse`, `ControlWireError`, the control line caps, `ReportId`, `FrameHeader`, `ParsedMessage`, `MessageBuilder`, `FramingError`, the report size constants, `AnnexBError`, the NAL type constants, `Orientation`, `DisplayGeometry`, `DisplayError`, `SessionId`, `SessionIdError`, `DockMessage`, `InboundAssembler`, the host message constants |
| `ports` | `Command`, `ControlClient`, `ControlError`, `OutputId`, `Rect`, `DisplayServer`, `OutputFacts`, `DisplayFacts`, `X11Tier`, `ExtendBackend`, `MonitorName`, `MonitorSpec`, `VdisplayError`, `VirtualMonitor`, `VirtualDisplay`, `DisplayProvider`, `Frame`, `PixelFormat`, `CaptureBackend`, `CaptureError`, `Encoder`, `VideoMessage`, `EncoderSettings`, `RateSettings`, `EncodeError`, `DockTransport`, `TransportError`, `WriteTimings`, `EdidStore` |
| `core` | `KeyframeClock`, the session timing defaults and polling constants, and the display policy types `DisplayDecision`, `VirtualSupport` and `DisplayPolicyError` (`ExtendBackend` and `X11Tier` are re-exported from the display port) |
| `core::reconfig` | `SettingKey`, `LiveSettings`, `SettingsPatch`, `SettingsError`, `ChangeClass`, `ReconfigAction`, `ReconfigPlan`, `PlanOptions`, `ReconfigTarget`, `Reconfig`, `Planned`, `Prepared`, `Committed`, `Verified`, `ReconfigError` and the range limits |
| `core::session` | `Session`, `SessionState`, `SessionHandle`, `SessionStats`, `SessionSettings`, `SessionError`, the shared state, `Controller`, `ControllerCommand`, `DockEvent` and the other controller and reader event types |
| `adapters` | nothing of its own; the subdirectories hold the adapter types |
| `adapters::control` | `ControlServer`, `UnixControlClient`, the socket path, timeout and size constants |
| `adapters::display` | `SystemDisplayProvider`, `MirrorDisplay`, `MirrorMonitor`, `X11RandrDisplay`, `X11MonitorGuard`, `XRandr`, `RandrBackend`, `ScreenSize`, `RecoveryStore`, `RecoveryState`, `RecoveryOutcome`, `MonitorWatcher`, `ExpectedRect`, `RectSource`, `WatchTarget`, `PortalVirtualDisplay`, `PortalMonitor`, `PortalSource`, `PortalRequest`, `PortalStream`, `TokenStore`, `SwayIpc`, `SwayOutput`, `SwayOutputEvents`, `WlrootsHeadlessDisplay`, `WlrootsMonitor`, `MutterVirtualDisplay`, `MutterMonitor`, `MutterConnector`, `MutterCalls`, the sway reply structs, and the watch, recovery, portal, sway IPC, Mutter and RandR constants |
| `adapters::capture` | `SessionType`, `BackendKind`, `X11ShmCapture`, `WaylandPortalCapture`, the Wayland stream state, `WatchedSource` and its stream watch state |
| `adapters::encode` | `EncoderKind`, `FfmpegEncoder`, `PrerecordedEncoder` |
| `adapters::transport` | `HidrawHandle`, `Mi00Path`, `Mi01Path`, `DeviceIds`, `DockHidrawPaths`, `DiscoveryError`, the discovery constants |
| `pipeline` | `PipelineParams`, `PipelineReport`, `PipelineError`, the loop constants, `PipelineKnobs`, `EncoderBuilder` and `PipelineState` |
| `app` | `Supervisor`, the `PipelineHandle` trait, `NullPipeline`, `ReloadFn`, `EncoderPipeline`, `MonitorManager`, `MonitorPipeline` and the apply and verify timeouts |
| `cli` | the clap argument structs and enums, the parsed command and `Services` (the supervisor, SIGHUP and control socket of a running daemon) |
| `tools` | the replay, isolate, heartbeat and bench parameter, report and statistics types and their errors |
| `screendock-testkit` `fake_dock` | `FakeDock`, `FakeDockConfig`, `StartedReply`, `VideoStats` and the fake dock state |

## Live settings and change classes

`core::reconfig::LiveSettings` holds the validated values that can change while the daemon runs: picture size and orientation, frame rate, preset, tune, bit rate, VBV buffer, keyframe interval, display mode, monitor placement, anchor, position, name, Wayland backend and the follow setting. `LiveSettings::try_from(&Config)` builds it from the config, and `SettingsPatch::apply_to` yields a new validated value from a partial change without touching the old one. `SettingsPatch::between` turns two settings into the patch of their differences.

`plan_change(old, new)` is pure and returns a `ReconfigPlan`: a `ChangeClass` and the ordered `ReconfigAction` list. The class is the highest class among the changed settings.

| Change | Class | Actions |
|---|---|---|
| bit rate, VBV buffer | live when the encoder changes its rate in place, else rebuild | `SetRate`, or `RebuildEncoder` |
| keyframe interval | live | `SetKeyframeInterval` |
| frame rate, preset, tune | rebuild | `RebuildEncoder` |
| width, height, orientation | dock cycle | `RebuildEncoder`, `RetargetCapture` and `ResizeMonitor` in extend mode, `RunDockCycle` |
| mirror to extend or back | rebuild, dock cycle when the picture size changes too | `CreateMonitor` or `DestroyMonitor`, `RebuildEncoder`, `RetargetCapture` |
| placement, anchor, position in extend mode | live | `RetargetCapture` |
| monitor name or Wayland backend in extend mode | rebuild | `RecreateMonitor`, `RetargetCapture`, `RebuildEncoder` |
| follow system changes | live | `SetFollow` |

`core::reconfig::Reconfig` applies a change as a transaction over a `ReconfigTarget`: `Reconfig<Planned>` is prepared into `Reconfig<Prepared>`, committed into `Reconfig<Committed>` and verified into `Verified`. Each step consumes the transaction, so a stage cannot be skipped. A failure before the commit changes nothing, a failure at the commit or at verify of a change that is more than live restores the previous settings through the target, and a `Committed` transaction dropped without verification restores them as well. The supervisor in `app/` runs every change this way and implements `ReconfigTarget` for its `PipelineHandle`; if the restore fails, the supervisor reports the daemon as degraded.

Placement, name and backend changes in mirror mode need no action; the new values are kept for the next switch to extend. A plan with no actions is a no-op.

## Cargo features

| Feature | Default | Effect |
|---|---|---|
| `tools` | yes | Compiles the `tools` module and the `replay`, `isolate` and `bench` subcommands. Without it the library and the `discover`, `capture` and `run` commands still build, which shows that the screen side and the dock side do not depend on the tools |
| `capture-wayland` | no | Wayland capture backend and the portal display, built into the packages. Declared by `screendock-capture`; `screendockd` forwards it |
| `encode-ffmpeg` | no | libx264 encoder |

## Layering rules

Layers, lowest first: `utils`, `protocol`, `ports`, `core`, `adapters`, `app`, `cli`. `utils` is the cross-cutting base layer: configuration loading, logging setup and the plain value types shared by several layers (`utils::types`), no domain logic, and it imports nothing else from the crate. `pipeline` is the video loop and the state it shares with the supervisor: it imports `ports`, `protocol`, `core::session`, `core::keyframe`, `core::display_info` and `utils`, and never `app`, `core::reconfig` or the capture and display adapters. `tools` is a satellite.

The layers are split over several crates. `screendock-testkit` holds the simulated dock, the binary locator and the display helpers for tests, depends on `screendock-link`, names `screendock-capture` only as an optional dependency behind its `linux-display` feature (which carries the sway and Mutter helpers, and which only `screendock-capture` and `screendockd` enable), and is a dev-dependency of the crates that test with it, so `deploy/check-trees.sh` fails when it shows up in a normal tree. `screendockctl` is the control client, described with the command line below. `screendock-link` holds `utils`, `protocol`, `ports`, `core`, `adapters` and `pipeline`: the wire protocol, the dock session, the hidraw transport, the encoders, the control socket protocol, the video pipeline and the configuration sections the protocol and pipeline read. It holds no capture side or Linux only dependencies; its only platform dependency is `libc` under `cfg(unix)`, and `deploy/check-layers.sh` fails when its manifest names `x11rb`, `rustix`, `memmap2`, `signal-hook`, `zbus`, `pipewire`, `ashpd`, `tokio` or `screendockd`, when `libc` sits outside the `cfg(unix)` table, or when its sources name a crate above it; the manifest and source rules apply to `screendockctl` as well. `screendock-capture` depends on `screendock-link` and holds `utils` (the capture and virtual monitor config sections), `ports` (the capture backend, display and command ports), `core::reconfig` and `core::display_policy`, the capture and display `adapters` and `app` (the supervisor, the monitor manager and the pipeline hand-over); `deploy/check-layers.sh` fails when its manifest or sources name `screendockd` or `screendockctl`, when the link crate names it, and when a widget or hub crate names it. `screendockd` depends on `screendock-link` and `screendock-capture` and holds `cli`, `tools` and `utils` (the aggregate config and the conversion from it to the live settings). The layer rules apply inside each crate, and `deploy/check-layers.sh` checks every crate under `src/`.

| Layer | May import | Must not import |
|---|---|---|
| `utils` | std and external crates | any crate module |
| `protocol` | `utils::config` (only `protocol::display`), `utils::types` | ports, core, adapters, app, cli, tools |
| `ports` | protocol, utils | core, adapters, app, cli, tools |
| `core` | protocol, ports, utils | adapters, app, cli, tools (outside unit tests) |
| `adapters` | ports, protocol, utils | core, app, cli |
| `app` | core, ports, protocol, utils | adapters, cli (outside unit tests) |
| `tools` | core, ports, protocol, utils | adapters (outside unit tests) |
| `cli` | everything | nothing |

`mod.rs` files declare submodules and use no glob re-exports. Every directory declares `pub mod types;`, and the modules re-export their public types from `types` at the paths they have always had.

- Ports are the traits and data types the daemon depends on (`ports::capture::CaptureBackend`, `ports::encode::Encoder`, `ports::transport::DockTransport`). The implementations live in `adapters` and are chosen once at startup by `adapters::capture::create_backend` and `adapters::encode::create_encoder`, so the daemon never names a concrete backend or encoder.
- Mechanism and policy are separate. `adapters::transport::hidraw` moves framed buffers and checks only that each chunk's Report ID matches the channel the handle was opened for. `protocol::framing`, `protocol::heartbeat` and `protocol::messages` define what messages mean and never touch a file descriptor.
- Domain values are newtypes: the two node paths cannot be swapped, a pixel width cannot be passed where a height is expected, and Report IDs are a closed enum.
- Library modules return typed `thiserror` enums. `cli` is the application boundary and uses `anyhow` with context, so failures print a readable chain and exit nonzero.
- Reads are parsed at the I/O boundary: `HidrawHandle::read_message` returns a `ParsedMessage`, never raw buffers.
- `HidrawHandle` owns a `std::fs::File`, so the descriptor closes on drop. No method exposes the raw fd.

## System terminal

The packages ship three system units, a udev rule and two launchers that put a login prompt on the dock; the files are in `deploy/` and the user steps are in [install.md](../ops/install.md#system-terminal). The rule `98-screendock-system.rules` matches the hidraw node of USB interface 0 of `1de1:f201`, tags it `systemd`, aliases it to `/dev/screendock` and sets `SYSTEMD_WANTS`. `screendock-xorg.service` (bound to `dev-screendock.device`) runs Xorg with the dummy driver on display `:70` as the `screendock` user, `screendock-terminal.service` runs `xterm` with `login` as root on that display, and `screendockd-system.service` runs `screendockd run --backend x11` as `screendock` on the same display with `XAUTHORITY` set to `/run/screendock/Xauthority`. The daemon needs no code path of its own for this: it captures an X display and mirrors it like on any X11 desktop. The launchers `xorg-start` and `terminal-start` in `/usr/libexec/screendockd/` find the Xorg binary and the X clients in the places each distribution uses.

## Command line

The command line lives in `src/screendockd/src/cli/`. The binary provides `discover`, `replay`, `isolate`, `capture`, `run`, `bench` and `vdisplay`. `replay` and `isolate` are the hardware validation tools described in [hardware-validation.md](../dev/hardware-validation.md). `capture` grabs frames from the desktop and writes them as PNG files, and needs no dock; see [capture.md](capture.md). `run` is the daemon, see [daemon.md](../ops/daemon.md). `bench` measures capture plus encode CPU time, see [encoding.md](encoding.md#cpu-measurement). The control client is the separate `screendockctl` binary in `src/screendockctl/`: it talks to a running daemon through its control socket, see [control.md](../ops/control.md). It holds `commands` (the command line, the request, the printed answer and the exit codes) and `utils` (the `[control]` section of the config file), depends on `screendock-link` only, and ships in the `screendockd` packages.

## Tests

`cargo test --workspace` in `src` runs unit tests and the integration tests in `tests/`, grouped by area: `protocol` (framing, the EDID parser and the control wire format; in `screendock-link`), `session` (the session and the daemon loop against a simulated dock in `screendock-link`, the live reconfiguration and the shipped config file check in `screendockd`), `capture` (X11 capture, virtual monitors on Xorg, sway and headless GNOME Shell, and the watcher sources; in `screendock-capture`) and `e2e` (the daemon, its control socket and its reaction to outside display changes against Xvfb, Xorg and sway) and, with `--features encode-ffmpeg`, `encode` (the libx264 encoder; in `screendock-link`). The `protocol`, `session` (handshake and dock) and `encode` groups live in `src/screendock-link/tests/`, `capture` in `src/screendock-capture/tests/`, the others in `src/screendockd/tests/`. Shared server and painting helpers are in the `screendock-testkit` crate (Xvfb, the X11 painter, the dummy Xorg server and, with `linux-display`, the sway and Mutter helpers), with `tests/support/` in `screendock-capture` and `screendockd` re-exporting them. Hardware access is replaced by a regular file, pipe or socket through `HidrawHandle::from_file`, and the dock's conversation by `screendock_testkit::fake_dock`. No default test needs a dock or a hidraw node. Tests that start a display server or compositor skip when it is not installed, unless the matching `SCREENDOCK_REQUIRE_*` variable is set. See [testing.md](../dev/testing.md).
