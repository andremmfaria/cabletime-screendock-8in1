# Multiplatform hub: workspace architecture plan

High level plan for turning the single `screendockd` crate into a cargo workspace and adding a native, multiplatform application (the hub) that drives the dock directly, with no virtual monitor and no screen capture. This is a proposal, not current state. Nothing here has been verified on Windows or macOS hardware. The tasks that implement it are in `hub-implementation-plan.md`, and the decisions the user made, with the few still open, are recorded in `hub-decisions-register.md`. Where this document and the plan differ on a crate or module name, this document has been brought in line with the plan.

## Goal

A dedicated screen on the dock that shows only what the user configures (CPU, memory, disk, network, GPU, now-playing, clock), rendered by our own application and sent to the dock over USB HID as H.264. The operating system never sees a monitor, because the vendor virtual display driver is not used. The existing Linux mirror daemon keeps working with unchanged behaviour apart from two deliberate changes: the `ctl` subcommand is removed in favour of the separate `screendockctl` binary, and opening the dock now takes an exclusive lock so a second process cannot write to it.

## Workspace layout

The workspace root is `src/Cargo.toml`. Every crate keeps the existing conventions: ports, adapters and core separation, a `types.rs` per source directory, and `utils/` holding `config.rs` and `logging.rs`.

```
src/
  Cargo.toml                          workspace
  screendock-link/                    lib, portable
    src/
      protocol/                       wire framing, messages, edid, heartbeat, inbound
      core/session/                   handshake, heartbeat, reader, state
      core/keyframe.rs, policy.rs, display_info.rs
      ports/                          transport.rs, encode.rs, frame_source.rs, control.rs
      adapters/transport/             hidraw.rs (Linux), hidapi.rs (Windows, macOS), discovery.rs, edid_cache.rs
      adapters/encode/                ffmpeg.rs, media_foundation.rs, videotoolbox.rs, prerecorded.rs
      adapters/control/               protocol types, client, server (unix socket or named pipe)
      pipeline/                       state.rs (pipeline state and knobs), dock.rs (video loop, session attach); the frame source and encoder are the ports in ports/, not pipeline files
      utils/                          config.rs, logging.rs, types.rs
  screendock-capture/                 lib, Linux only
    src/
      ports/                          capture.rs, display.rs
      adapters/capture/               x11_shm.rs, wayland_portal.rs, watch.rs (stream size decorator)
      adapters/display/               facts, randr, x11_randr, mutter, portal, sway_ipc, wlroots, follow, mirror, watch, recovery
      core/                           display_policy.rs, reconfig/
      app/                            supervisor.rs, monitor.rs, pipeline.rs (the encoder pipeline handle used by the supervisor)
  screendock-widgets/                 lib, portable, no UI toolkit
    src/
      model/                          layout schema, widget config, themes
      widgets/                        cpu, mem, disk, net, gpu, now_playing, clock
      render/                         offscreen canvas, implements the frame source port
      sources/                        trait plus per-OS data providers
      assets/                         bundled font, icons
      utils/                          config.rs, logging.rs, types.rs
  screendock-hub/                     bin, native application
    src/
      main.rs
      app/                            engine: link and widgets, dock session, reconnect, refresh loop, preview tap
      editor/                         toolkit-agnostic editor core: layout state, selection, drag and drop model, undo and redo, settings model, keyboard reorder
      ui/                             egui view over the editor core: settings window, layout editor canvas, live preview texture
      tray/                           tray icon and menu (tray-icon crate)
      platform/                       autostart, single-instance lock
      utils/                          config.rs, logging.rs, types.rs
    packaging/                        linux, windows, macos
  screendockd/                        bin, mirror daemon
    src/                              main.rs, cli/, app/daemon.rs, tools/, utils/
    packaging/                        systemd, udev, deb, rpm (moved from deploy/)
  screendockctl/                      bin, control client (ships inside the screendockd package, no package of its own)
    src/                              main.rs, commands/, utils/
  screendock-testkit/                 lib: fake_dock, shared test support
```

## Dependency rules

- `screendock-hub` depends on `screendock-link` and `screendock-widgets`.
- `screendockd` depends on `screendock-link` and `screendock-capture`.
- `screendockctl` depends on `screendock-link` for the control protocol and client.
- `screendock-capture` and `screendock-widgets` depend on `screendock-link` for the frame source port.
- `screendock-link`, `screendock-widgets` and `screendock-hub` contain no unconditional Linux-only dependencies. Target-gated dependencies are allowed, for example `libc` under `cfg(unix)` in link and `zbus` for MPRIS under `cfg(target_os = "linux")` in widgets, and the Windows dependency tree of each of the three crates must stay free of Linux-only crates (decision D3). `x11rb`, `rustix`, `memmap2`, `libc`, `signal-hook`, `zbus` and `pipewire` live only in `screendock-capture` and `screendockd`.
- Tests depend on `screendock-testkit`.

## Key seams

- The frame source port is the central seam. Capture backends implement it by grabbing a screen, and the widget renderer implements it by drawing widgets. The link pipeline consumes frames from either, encodes them and writes them to the dock.
- The encoder port allows a native encoder per OS instead of a bundled libx264, which matters for licensing: libx264 is GPL and this repository is MIT.
- The transport port keeps `hidraw` on Linux and adds a `hidapi` adapter for Windows and macOS. Hotplug is detected by polling enumeration, which works on every OS.
- The control port carries the same command set over a unix socket or a Windows named pipe, so `screendockctl` can drive both the daemon and the hub when both are installed (the binary ships in the `screendockd` package, and the hub package only recommends it).

## Hub design

- One process: engine, tray icon and a settings window opened on demand. Closing the window keeps the engine and the panel running. Run modes: the default starts the engine and the window, `--background` starts with the window hidden and only the tray (the mode autostart uses), and `--headless` runs the engine alone with no UI and no tray. A second launch while one is running does not start a second engine: it asks the running instance to open the settings window over the hub control socket and exits 0 (decided). The hub also refuses to start while the mirror daemon answers on its control socket, because both would write to the same dock, and link's `hidraw` open takes an advisory exclusive `flock` on the device node (decided), so whichever process opens the dock second fails with a clear message.
- The settings UI is a native window built with egui (eframe), with the `tray-icon` crate for the tray. No browser, webview or local web server. The comparison behind the choice is in `hub-ui-toolkits.md`.
- All editor behaviour (layout state, selection, drag and drop model, undo and redo, settings validation, keyboard reorder) lives in `editor/`, which has no egui types. `ui/` is a thin view over it, so a later toolkit swap touches only `ui/`. Keyboard move up and move down is part of the editor core, which also covers the accessibility fallback for drag and drop.
- Close-to-tray is prototyped before the UI is built: hiding the egui window on Windows was reported to spin a CPU core (the upstream fix is merged but unmeasured on the pinned version), and winit may ignore a hide request on Wayland, so the engine must not depend on the window event loop being active and the prototype records the session type for every result. On Linux the tray uses the `ksni` feature of `tray-icon` to avoid a GTK3 dependency, and GNOME users need an AppIndicator extension. When no tray host exists the window is minimized instead of hidden, and `--background` without a tray shows the window, so the window can never become unreachable.
- The live preview shows the exact bitmap the renderer hands to the encoder, not a re-implementation, because the UI and the engine share `screendock-widgets`. The panel shows the lossy H.264 decode of that bitmap, so the two are close but not byte identical.
- Rendering is offscreen and deterministic in pure Rust (2D canvas plus bundled font), so golden image and PSNR tests run on every OS without hardware.
- Data sources sit behind a trait: `sysinfo` for CPU, memory, disk and network, the Windows media session API, MPRIS on Linux, and a fallback on macOS where no public now-playing API exists.
- Hub settings and layout live in one file, `$XDG_CONFIG_HOME/screendock-hub/hub_cfg.toml` on Linux, separate from the daemon's `screendock_cfg.toml` (decision D11). It carries a `format_version` integer, the layout and widget sections, and reuses the link sections `[display]`, `[encode]`, `[device]` and `[control]`. It is saved atomically, an unparsable file is kept aside and the built-in default layout is used.
- Autostart is a systemd user unit on Linux (an XDG autostart entry when no user systemd manager exists), both running the hub with `--background`, a per-user startup entry on Windows (not a service, because the media session needs the user session), and a LaunchAgent on macOS.

## Open risks

- Windows HID access without the vendor driver is unproven. Report buffer sizes, the report id prefix and the split between the control and video interfaces need testing on real hardware.
- The vendor virtual display driver must be disabled or removed on Windows so the application owns the device.
- Native encoders must produce a stream the dock accepts (Annex B, keyframe interval, bitrate, low latency). Each needs a check on the real panel.
- macOS has no public now-playing API and the hardware path is untested.
- `app/pipeline.rs` and `app/supervisor.rs` mix capture, encode and transport and must be split with care. An import audit comes before any move.
- Packaging, CI paths and the cargo-deb and generate-rpm metadata all change with the workspace move.
- The mirror daemon and the hub can both try to own the dock. The hub checks for the daemon, and the advisory exclusive `flock` taken in link's `hidraw` open by both daemon and hub (decided) makes the process that opens the dock second fail with a clear message. The udev rule still starts the installed system daemon on every plug, so the install docs tell hub users to mask the daemon units with `systemctl mask` (decided; no package level `Conflicts`).

## Staging

The stage numbers below match the stages of `hub-implementation-plan.md`, which also holds the task breakdown and the version ladder. Version numbers are deliberately not repeated here.

1. Import audit and move plan, with no code changes. Produces the exact file to crate mapping and the pipeline split.
2. Workspace split on Linux with every existing gate green and no behaviour change in `screendockd` apart from the control client moving (the `ctl` subcommand is removed outright, no stub) and the dock lock. This stage creates `screendock-link`, `screendock-testkit`, `screendockctl` and `screendock-capture`, moves the packaging next to the daemon, and sweeps the docs. The `screendockctl` binary is packaged inside `screendockd`.
3. `screendock-widgets` and a headless hub engine on Linux, verified on the real panel, including reconnect after unplug and the refusal to run next to the daemon.
4. Editor core, then native egui UI, tray icon and settings, with the live preview, plus Linux packaging and autostart for the hub. The close-to-tray prototype on Windows and Linux comes first.
5. Windows: `hidapi` transport probe on the real host, then a native encoder, then installer and autostart. This stage needs stage 3 and the close-to-tray prototype of stage 4, not the rest of stage 4.
6. macOS, only if hardware is available to test on.

Each stage that needs the real dock is run with the user watching the panel, and daemon-side counters are not treated as proof of what the panel displayed.
