# screendockd documentation

Documentation for `screendockd`, an independent, unofficial Linux userspace driver for the CABLETIME ScreenDock (CB09W, USB 1de1:f201). It is not affiliated with or endorsed by CableTime. These pages describe the current state of the project; `research/` holds the protocol research.

## Project pages

| Page | Contents |
|---|---|
| [design.md](architecture/design.md) | What the project is, scope, the design patterns the code follows, technology, validation status and known limits |
| [architecture.md](architecture/architecture.md) | Modules, data flow, and implementation status of each one |
| [protocol-implementation.md](architecture/protocol-implementation.md) | How the wire protocol is implemented: framing, hidraw I/O, heartbeat, session handshake, Annex-B splitting |
| [configuration.md](dev/configuration.md) | Config file resolution, fields, command line, environment variables |
| [capture.md](architecture/capture.md) | Capture layer: frame types, backend selection, X11 XShm and Wayland portal backends, the `capture` command |
| [encoding.md](architecture/encoding.md) | Encoder trait, libx264 and prerecorded encoders, message policy, the `bench` CPU measurement |
| [control.md](ops/control.md) | The control socket of a running daemon: wire format, `screendockctl` commands, exit codes and the setting names |
| [virtual-display.md](architecture/virtual-display.md) | The virtual monitor: display port, X11 tiers, placement and crash recovery |
| [daemon.md](ops/daemon.md) | The `run` daemon: startup, loops, error policy, shutdown, resolution picker, device section |
| [testing.md](dev/testing.md) | Test layers, how to run them, and what each one covers |
| [install.md](ops/install.md) | Installing from packages or source, permissions, the system terminal on the dock, the systemd user unit, running and troubleshooting |
| [hardware-validation.md](dev/hardware-validation.md) | Procedures to run on the dock for write timing, heartbeat isolation, the streaming daemon and the resolution picker, and what to record |

## Device and research pages

| Page | Contents |
|---|---|
| [overview.md](device/overview.md) | What the device is |
| [specs.md](device/specs.md) | Technical specifications |
| [capabilities.md](device/capabilities.md) | Device capabilities |
| [security-assessment.md](device/security-assessment.md) | Security assessment of the vendor software |
| [reviews-and-caveats.md](device/reviews-and-caveats.md) | Reviews and caveats |
| [sources.md](device/sources.md) | Sources |
| [windows-vendor-driver-runbook.md](ops/windows-vendor-driver-runbook.md) | Disabling and restoring the Windows vendor service/app so the hub can own the HID interface, unverified until the live check |
| [research/](../research/) | Protocol research, including the full protocol specification |
