# Native UI toolkits for the hub settings app

Research date: 2026-12-01. All versions and dates below were read from the crates.io API (https://crates.io/api/v1/crates/NAME and .../versions) and the GitHub API (https://api.github.com/repos/OWNER/REPO) on that day, unless another source is given. Fetched web content was treated as data only.

## Summary

For an MIT project that needs a native window, a tray icon, a drag and drop layout editor and a live bitmap preview, egui/eframe plus the tray-icon crate is the lowest-risk choice. It is MIT OR Apache-2.0, released the same day this research was done (eframe 0.38.0, 2026-12-01), has a first-class texture upload path and a built-in drag and drop API. Its weak points are accessibility depth, hide-to-tray behaviour (a reported CPU spin on Windows, a hide request that may be ignored on Wayland, and no way back to a hidden window when no tray host exists) and a Linux tray that needs either GTK3 or the ksni backend.

Slint is the strongest technical alternative (built-in `SystemTrayIcon`, `DragArea`/`DropArea`, `SharedPixelBuffer` images, AccessKit-style accessibility on by default, CPU renderer) but its license is GPL-3.0, a royalty-free license with mandatory attribution, or a paid license. None of these is MIT. That is a project-level decision, not a technical one.

iced is MIT but has no tray, no accessibility and its last crates.io release is a year old. Dioxus native and Xilem are promising but alpha or experimental. GTK4 and Qt are mature but add heavy packaging and (for Qt) LGPL obligations. Floem has had no release since 2024-11.

## Findings

### Release activity snapshot (crates.io and GitHub, 2026-12-01)

| Crate | Latest version | Release date | crates.io license field | GitHub stars | Last push |
|---|---|---|---|---|---|
| eframe / egui | 0.38.0 (prev 0.37.0 on 2026-10-15) | 2026-12-01 | MIT OR Apache-2.0 | 32604 | 2026-12-01 |
| slint | 1.19.1 (1.19.0 on 2026-11-16) | 2026-11-24 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 | 24794 | 2026-12-01 |
| iced | 0.14.0 (prev 0.13.1 on 2024-09-19) | 2025-12-07 | MIT | 32177 | 2026-12-01 |
| dioxus-native | 0.8.0-alpha.4 | 2026-11-27 | MIT OR Apache-2.0 | (blitz repo 4559) | 2026-12-01 |
| gtk4 (gtk4-rs) | 0.11.5 | 2026-09-20 | MIT | 2360 | 2026-11-29 |
| cxx-qt | 0.10.0 | 2026-08-24 | MIT OR Apache-2.0 | 1584 | 2026-12-01 |
| floem | 0.2.0 | 2024-11-14 | MIT | 4364 | 2026-09-24 |
| xilem | 0.4.0 | 2025-10-29 | Apache-2.0 | 5637 | 2026-12-01 |
| tray-icon | 0.27.0 | 2026-11-25 | MIT OR Apache-2.0 | 426 | 2026-12-01 |
| muda | 0.22.0 | 2026-11-25 | Apache-2.0 OR MIT | n/a | n/a |
| ksni | 0.3.8 | 2026-11-26 | Unlicense | 168 | 2026-11-26 |
| winit | 0.31.0-beta.4 | 2026-10-24 | Apache-2.0 | n/a | n/a |
| accesskit | 0.25.2 | 2026-10-25 | MIT OR Apache-2.0 | 1573 | 2026-11-30 |

Sources: https://crates.io/crates/eframe, https://crates.io/crates/slint, https://crates.io/crates/iced, https://crates.io/crates/dioxus-native, https://crates.io/crates/gtk4, https://crates.io/crates/cxx-qt, https://crates.io/crates/floem, https://crates.io/crates/xilem, https://crates.io/crates/tray-icon, https://crates.io/crates/muda, https://crates.io/crates/ksni, https://crates.io/crates/winit, https://crates.io/crates/accesskit and the matching GitHub repository API endpoints. The GitHub license detector reports egui as Apache-2.0 and Slint as NOASSERTION, but the crates.io license field is the authoritative expression for the published crates.

MIT compatibility rule used here: permissive licenses (MIT, Apache-2.0, BSD, Unlicense) can be depended on by an MIT project. Apache-2.0 only crates (xilem, winit) are fine as dependencies. This is general licensing knowledge, not legal advice, and is not sourced to a fetched page.

### egui / eframe

- License: MIT OR Apache-2.0 (crates.io, above). eframe README shows MIT and Apache badges: https://raw.githubusercontent.com/emilk/egui/main/crates/eframe/README.md
- Platforms: eframe runs natively on Linux, Mac, Windows and Android and on the web; it defaults to wgpu with an optional glow (OpenGL) backend, and uses egui-winit on native (same README).
- Texture and custom canvas: `Context::load_texture(name, image, options)` returns a `TextureHandle`, which is the path for showing an offscreen-rendered RGBA buffer (https://docs.rs/egui/latest/egui/struct.Context.html). Re-uploading a changed frame to the same handle is documented as the usual pattern in egui docs, but I did not open that page, so treat per-frame update cost on large bitmaps as unverified. A custom painter exists for drawing the editor canvas (not separately fetched).
- Drag and drop: built in. `Ui::dnd_drag_source` and `Ui::dnd_drop_zone` plus `Response::dnd_hover_payload` and `dnd_release_payload` (https://docs.rs/egui/latest/egui/struct.Ui.html, demo at https://github.com/emilk/egui/blob/master/crates/egui_demo_lib/src/demo/drag_and_drop.rs). The `egui_dnd` crate (0.18.0, 2026-10-19, 1.5M downloads) adds sortable lists (https://crates.io/crates/egui_dnd).
- Tray: no built-in tray. The tray-icon repo ships an official egui example (https://raw.githubusercontent.com/tauri-apps/tray-icon/dev/examples/egui.rs). On Linux that example spawns a thread that runs `gtk::main()`, so GTK3 is required unless the `ksni` feature of tray-icon is used.
- Hide-to-tray risk: an eframe issue (egui#7776, egui#5229, per the PR text) reports the winit event loop spinning a full core when the window is hidden, and PR #7905 fixes it (https://github.com/emilk/egui/pull/7905). A later check of the GitHub API shows #7776 is closed and PR #7905 is merged, and the eframe changelog lists it as "Improve behavior of invisible windows" under a release after 0.33.3, so eframe 0.38.0 should include it; whether the hidden-window CPU use is gone on the pinned version still needs the prototype. Another project documents running `run_native` in a loop to survive window close (https://fastframe.dev/next/fastframe-shell). Plan to test this on Windows early. On Linux, winit may also ignore a hide request under Wayland (not verified here), so the prototype records the session type, X11 or Wayland, for every measurement.
- Accessibility: egui supports AccessKit (eframe README, web section: "`egui` supports AccessKit"). AccessKit has Windows (UI Automation), macOS (NSAccessibility) and Unix (AT-SPI) adapters at "rough feature parity" and without rich text support (https://raw.githubusercontent.com/AccessKit/accesskit/main/README.md). A third-party survey says AccessKit's reach is dominated by egui downloads (https://github.com/intendednull/buiy/blob/main/docs/prior-art/accesskit/ecosystem.md, less certain source). Real screen reader quality of an egui app was not tested.
- Binary size and memory: one author reports a music player at 11.0 MB (egui 0.36.2 on OpenGL) versus 15.9 MB (iced 0.14.0 on wgpu), and 72 MB versus 143 MB idle memory (https://www.michaelblaess.de/en/blog/egui-vs-iced). Another author reports about 135 MB RAM for an egui system monitor versus about 30 MB after moving to Slint with the CPU renderer (https://trystan-sarrade.com/article/rust-gui-135mb-to-30mb-egui-to-slint). These are single anecdotes, not benchmarks. A listicle claims 3 to 5 MB for egui (https://an4t.com?p=1182), which conflicts with the other sources and is not trusted.
- Packaging: plain static binary on Windows and macOS. Linux needs the dev packages listed in the eframe README (libxcb, libxkbcommon, openssl) at build time. Bundle tooling (cargo-bundle, cargo-packager, MSI, AppImage) was not researched and is unverified.

### Slint

- License: three options. GPL-3.0, "Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0", or a paid Slint Software License (https://slint.dev/terms-and-conditions). The royalty-free license requires showing the `AboutSlint` widget in an About screen or splash screen and an attribution badge on a public webpage (same page, lines on conditions (a) and (b)). The paid license is per seat. A project author who evaluated a Slint prototype dropped it because of the license (https://www.michaelblaess.de/en/blog/egui-vs-iced).
- MIT fit: not directly compatible with a clean MIT distribution. Linking under GPL-3.0 makes the distributed binary GPL-3.0. The royalty-free license is proprietary with conditions that every downstream redistributor would also inherit. Whether either is acceptable for this project is a legal and policy call that I cannot settle from sources.
- Maturity: stable 1.x API, frequent releases (1.18.1 on 2026-09-21, 1.19.0 on 2026-11-16, 1.19.1 on 2026-11-24). README claims "Stable APIs" and Windows, macOS, Linux, embedded and web targets (https://raw.githubusercontent.com/slint-ui/slint/master/README.md).
- Tray: built in. The `SystemTrayIcon` element uses StatusNotifierItem on Linux (via ksni), NSStatusItem on macOS and Shell_NotifyIcon on Windows; on GNOME an AppIndicator extension is required (https://docs.slint.dev/latest/docs/slint/reference/window/systemtrayicon.md). The `system-tray` Cargo feature is on by default (https://docs.slint.dev/latest/docs/rust/slint/docs/cargo_features). Recently added, so expect rough edges: issue #13236 reports it silently does nothing on C++/CMake builds when the feature is off (https://github.com/slint-ui/slint/issues/13236). Earlier tray requests are in https://github.com/slint-ui/slint/issues/6053.
- Drag and drop: `DragArea` and `DropArea` elements (https://docs.slint.dev/latest/docs/slint/guide/development/drag-and-drop, https://docs.slint.dev/latest/docs/slint/reference/drag-and-drop/droparea). Payload is a string with a MIME type per the experimental snapshot docs (https://snapshots.slint.dev/master/docs/slint/guide/experimental/drag-and-drop); whether it is still flagged experimental in 1.19 is unverified.
- Bitmap preview: `slint::Image` built from a `SharedPixelBuffer` (documented example renders with tiny-skia) and displayed by the `Image` element (https://docs.slint.dev/latest/docs/rust/slint/struct.Image). The buffer can be filled on a worker thread and sent to the UI thread. This fits an offscreen-rendered widget bitmap well.
- Accessibility: `accessibility` feature enabled by default, exposing the element tree to OS APIs (cargo_features page above).
- Rendering and size: CPU software renderer available; one author reports roughly 30 MB RAM with GPU off (rproc article above, anecdote). A hello world is reported at 11 MB versus 14 MB for egui in an unsourced social post, treated as unverified.
- Packaging: single binary, plus Linux dev dependencies; no GTK needed for the tray (ksni is D-Bus only).

### iced

- License: MIT, version 0.14.0 released 2025-12-07, previous release 2024-09-19 (crates.io). Master is active (pushed 2026-12-01). README calls it "experimental software" (https://raw.githubusercontent.com/iced-rs/iced/master/README.md).
- Platforms: Windows, macOS, Linux and web; wgpu renderer with a tiny-skia CPU fallback (same README).
- Drag and drop: `pane_grid` has built-in drag to reorganise panes (https://docs.rs/iced/latest/iced/widget/pane_grid/index.html). Free-form canvas drag of widgets needs a custom `canvas` widget or a third-party crate; not verified.
- Image and custom canvas: image and canvas widgets exist; `image::Handle::from_rgba` was not verified by me in docs.
- Tray: not built in. Issue #124 is open; commenters say tray-icon works with the winit loop but is inconsistent, and Linux needs GTK (https://github.com/iced-rs/iced/issues/124).
- Accessibility: none shipped. AccessKit integration was only a draft PR (#3111) and 0.14.0 shipped without it (https://github.com/intendednull/buiy/blob/main/docs/prior-art/accesskit/history.md, as of 2026-05-22, less certain source).
- Size: 15.9 MB and 143 MB idle in the Blaess comparison.
- Related: libcosmic (iced-based, MPL-2.0, Linux/COSMIC focused) at https://github.com/pop-os/libcosmic.

### Dioxus (native renderer, Blitz)

- Do not confuse with default Dioxus desktop, which uses a webview (wry); the task excludes that. The native path is `dioxus-native` on top of Blitz, which renders HTML/CSS itself with Stylo, Taffy, Parley and Vello, no browser and no web server (https://raw.githubusercontent.com/DioxusLabs/blitz/main/README.md).
- License: MIT OR Apache-2.0 (Blitz README and crates.io).
- Maturity: Blitz README says "beta" and "usable for making apps if you are an early adopter". dioxus-native is at 0.8.0-alpha.4 (2026-11-27). The Dioxus 0.8.0-alpha.0 release notes describe a large quality upgrade to dioxus-native (https://github.com/DioxusLabs/dioxus/releases/tag/v0.8.0-alpha.0).
- Texture: Blitz repo includes a `wgpu_texture` example for embedding custom wgpu rendering (README). A CPU bitmap path is not documented in what I read.
- Accessibility: AccessKit planned and listed in blitz-shell (README); extent unverified.
- Tray: none built in; blitz-shell uses winit and muda, so tray-icon would be added by hand. Not tested.
- Drag and drop: no native DnD widget found. A third-party crate `dioxus-dnd` targets 0.8 alpha and says Dioxus 0.8 alpha exposes no pointer-capture API (https://github.com/kindintelligence/dioxus-dnd), so a pointer-driven editor would need extra work.
- Packaging: unknown; requires the Dioxus CLI for bundling, not verified for native-renderer apps.

### GTK4 (gtk4-rs)

- License: gtk4-rs is MIT (crates.io). GTK itself is LGPL-2.1-or-later, which I did not fetch a source for, so unverified here.
- Maturity: 0.11.5 on 2026-09-20, active repo; MSRV 1.83 (https://raw.githubusercontent.com/gtk-rs/gtk4-rs/main/README.md). The repo has GDK backends for macOS, Wayland, Win32 and X11 (same README).
- Platform quality: best on Linux. On Windows the official book recommends building GTK4 with gvsbuild under MSVC (https://gtk-rs.org/gtk4-rs/git/book/installation_windows.html, https://github.com/wingtk/gvsbuild), which means shipping a GTK runtime. macOS quality and packaging were not researched; treat as weaker (unverified).
- Tray: tray-icon's Linux default is GTK 3 with libappindicator, which does not mix cleanly with GTK4 in one process; use the `ksni` backend feature, or the `ksni` crate directly (tray-icon README). tray-icon also has `muda-gtk4` feature flags. Interop not tested.
- Canvas and texture: `gdk::MemoryTexture` or Cairo drawing area (not fetched). Drag and drop: GTK `DragSource` and `DropTarget` controllers (not fetched).
- Accessibility: GTK has AT-SPI on Linux; Windows and macOS accessibility not verified.
- Packaging: heaviest of the Rust options on Windows and macOS.
- gtk-rs has a strict AI contribution policy, relevant only if the team contributes upstream.

### Qt via cxx-qt (and alternatives)

- cxx-qt 0.10.0 (2026-08-24), MIT OR Apache-2.0, maintained by KDAB, tested on CI on Linux, Windows, macOS and WebAssembly; README says it is in early development with frequently changing API; QWidgets support is "limited", QML is full (https://raw.githubusercontent.com/KDAB/cxx-qt/main/README.md).
- Qt itself is available under LGPL v3 (https://doc.qt.io/qt-6/lgpl.html). LGPL on an MIT app is workable with dynamic linking and a relinking right for users, but adds notice and distribution duties; commercial Qt is the other option. Compliance details unverified.
- Tray: Qt has a system tray class; the exact QML or cxx-qt path was not verified.
- Alternative binding: qmetaobject 0.2.10 was last released 2023-11-03 (crates.io), so treat as unmaintained.
- Packaging: requires a Qt install or deployment tooling per platform; heavy and not researched further.
- Accessibility: Qt has mature OS accessibility bridges (general knowledge, not fetched here; unverified).

### Floem

- 0.2.0 on 2024-11-14, MIT, no release since; GitHub repo still receives pushes (2026-09-24). README states "The project is still maturing. We will make occasional breaking changes" (https://raw.githubusercontent.com/lapce/floem/main/README.md). Windows, macOS, Linux via wgpu with a tiny-skia fallback.
- Tray, DnD, accessibility: not verified. Not recommended for this project given release gap.

### Xilem and Masonry

- Xilem 0.4.0 (2025-10-29), Apache-2.0, README calls it "An experimental Rust architecture for reactive UI"; built on winit, Vello, wgpu, Parley and AccessKit; MSRV Rust 1.96 (https://raw.githubusercontent.com/linebender/xilem/main/README.md). Accessibility is therefore a design strength.
- No built-in tray, widget set is limited, and API churn is expected. Worth tracking, not adopting.

### Tray crates

- tray-icon 0.27.0 (Tauri project), MIT OR Apache-2.0. Windows, macOS, Linux and FreeBSD. Windows and the AppIndicator backend need an event loop on the thread; macOS needs the tray created on the main thread. Cargo features `libappindicator` (default, GTK3) and `ksni` (D-Bus StatusNotifierItem, no GTK needed). It integrates with winit through `EventLoopProxy` handlers (https://raw.githubusercontent.com/tauri-apps/tray-icon/dev/README.md).
- muda 0.22.0 provides the menus tray-icon uses (crates.io).
- ksni 0.3.8, Unlicense (public domain style, permissive). Linux only, StatusNotifierItem over D-Bus. GNOME needs an extension to display it (Slint tray docs above state this for SNI generally).
- trayicon-rs, a separate crate, targets KDE and Windows and added macOS in 0.3.0 (https://github.com/Ciantic/trayicon-rs); not evaluated further.
- Slint's built-in tray is the only toolkit-native tray in this set.

## Comparison table

Ratings are my synthesis from the sources above; "unverified" means I could not confirm.

| Toolkit | Version (date) | License vs MIT | Maturity | Win / Linux / macOS | Tray | Drag and drop | Bitmap preview | Accessibility | Size and footprint | Packaging |
|---|---|---|---|---|---|---|---|---|---|---|
| egui/eframe | 0.38.0 (2026-12-01) | MIT OR Apache-2.0, fits | Very active, pre-1.0, frequent breaking changes | All three, wgpu or glow | tray-icon (example exists); hide-to-tray CPU spin risk | Built in `dnd_*` plus egui_dnd | `load_texture` | AccessKit, depth untested | About 11 MB, 72 MB idle in one anecdote | Single binary; Linux build deps |
| Slint | 1.19.1 (2026-11-24) | GPL-3.0 or royalty-free with attribution or paid, does not fit cleanly | Stable 1.x, very active | All three | Built in, new; GNOME needs extension | `DragArea` and `DropArea`, maturity unverified | `SharedPixelBuffer` to `Image` | On by default | Roughly 11 MB hello world (unverified), low RAM with CPU renderer | Single binary |
| iced | 0.14.0 (2025-12-07) | MIT, fits | Active master, slow releases, "experimental" | All three | None built in, issue open | `pane_grid` only built in | Image and canvas widgets (details unverified) | None shipped | About 16 MB, 143 MB idle in one anecdote | Single binary |
| Dioxus native | 0.8.0-alpha.4 (2026-11-27) | MIT OR Apache-2.0, fits | Alpha, Blitz beta | All three | Manual tray-icon | No native DnD found | wgpu_texture example | AccessKit planned or partial | Unknown | Unknown |
| GTK4 (gtk4-rs) | 0.11.5 (2026-09-20) | Bindings MIT; GTK LGPL (unverified) | Mature | Linux best; Windows via gvsbuild runtime; macOS weaker | GTK3 tray-icon conflicts; use ksni | Native controllers | Texture and Cairo | AT-SPI on Linux; others unverified | Large runtime | Hardest |
| Qt via cxx-qt | 0.10.0 (2026-08-24) | Binding MIT OR Apache-2.0; Qt LGPLv3 or commercial | Qt mature, binding early | All three | Qt tray (path unverified) | Qt DnD | Qt images | Mature (unverified) | Large | Needs Qt deployment |
| Floem | 0.2.0 (2024-11-14) | MIT, fits | Stalled releases | All three | Unverified | Unverified | Unverified | Unverified | Unknown | Single binary |
| Xilem | 0.4.0 (2025-10-29) | Apache-2.0, fits | Experimental | All three | None | None | Possible via Vello (unverified) | AccessKit built in | Unknown | Single binary |

## Recommendation

Use egui/eframe with tray-icon, and keep the settings and editor logic in a toolkit-agnostic core (the `editor/` module of the hub, which holds no egui types) so a swap stays cheap.

Why: license fits MIT with no conditions; the texture upload and drag and drop APIs map directly to the two hard requirements (live bitmap preview and layout editor); release cadence is the best of the group; tray-icon has an official egui example.

Tradeoffs and risks to test first:
- Hide-to-tray on Windows may spin a CPU core (egui#7776 per PR #7905; the fix is merged and unmeasured on the pinned version). Prototype close-to-tray early, or use minimize or the run-in-a-loop pattern, and record the Linux session type, because a hide request may be ignored on Wayland.
- Without a tray host (a GNOME session with no AppIndicator extension) a hidden window cannot be reopened. The hub should then minimize instead of hiding, and a hub started with `--background` (the mode autostart uses) should show its window.
- Linux tray: choose the tray-icon `ksni` feature to avoid GTK3, accept that GNOME users need an AppIndicator extension.
- Accessibility via AccessKit is present but unproven for a drag-heavy editor; a keyboard-driven way to reorder widgets (list with move up and down) is a cheap mitigation.
- egui is immediate mode and pre-1.0; expect upgrade churn every few weeks.
- Memory and idle CPU were worse than a CPU-rendered toolkit in anecdotes. Reduce repaints (repaint only on change) since the preview is mostly static.

When each alternative wins:
- Slint wins if the project can accept GPL-3.0 or the royalty-free attribution terms. It has the best built-in fit (tray, DnD, pixel buffer, accessibility, low-RAM CPU renderer). Ask the license question first.
- iced wins if the team prefers the Elm architecture and does not need accessibility or a tray soon.
- Dioxus native wins if the team wants HTML/CSS-style authoring without a browser and can wait for 0.8 stable.
- Xilem wins later if accessibility and a Vello-based pipeline matter and the API stabilises.
- GTK4 wins for a Linux-first tool; poor fit for Windows and macOS packaging.
- Qt via cxx-qt wins if mature accessibility and native look are mandatory and LGPL compliance and large installers are acceptable.
- Floem is not recommended while releases are stalled.

## Confidence assessment

- High confidence: versions, release dates and license fields (crates.io API, 2026-12-01); Slint license structure and tray and DnD existence; tray-icon platform and feature notes; egui `dnd_*` and `load_texture` APIs; iced has no shipped accessibility as of 2026-05 per one secondary source plus the 0.14.0 release date.
- Medium confidence: egui hide-window CPU spin (read the PR text, the issue and PR state and the changelog entry; not measured); size and memory numbers (single anecdotes); Dioxus native maturity (README plus release notes).
- Could not verify: GTK LGPL text; GTK on macOS quality; Qt tray class path from cxx-qt; real screen reader behaviour for any toolkit; per-frame texture update cost in egui; Slint DnD stability level in 1.19; iced image and canvas API details; packaging tooling (cargo-packager, MSI, AppImage) for any toolkit; legal compatibility of Slint licenses with an MIT repo.

## Search path

crates.io API for versions and licenses; GitHub API for activity; README files via raw.githubusercontent.com for egui, eframe, iced, floem, xilem, blitz, cxx-qt, gtk4-rs, AccessKit, tray-icon; docs.slint.dev and slint.dev for license, tray, DnD, Image; docs.rs for egui Context and Ui; doc.qt.io for the LGPL; web searches for tray, accessibility, size comparisons and GTK packaging. Slint's drag-and-drop guide, its tray reference and its "AboutSlint" page were read in full or in part; the Slint README middle section and the full license text middle were not read.

## Sources

- https://crates.io/api/v1/crates (eframe, egui, slint, iced, dioxus, dioxus-native, gtk4, cxx-qt, floem, xilem, tray-icon, muda, ksni, winit, accesskit, egui_dnd, qmetaobject): versions, dates, licenses
- https://api.github.com/repos (emilk/egui, slint-ui/slint, iced-rs/iced, DioxusLabs/dioxus, DioxusLabs/blitz, gtk-rs/gtk4-rs, KDAB/cxx-qt, lapce/floem, linebender/xilem, tauri-apps/tray-icon, iovxw/ksni, AccessKit/accesskit, pop-os/libcosmic): stars and last push
- https://raw.githubusercontent.com/emilk/egui/main/crates/eframe/README.md: eframe platforms, rendering, AccessKit note
- https://docs.rs/egui/latest/egui/struct.Context.html and https://docs.rs/egui/latest/egui/struct.Ui.html: texture and DnD APIs
- https://github.com/emilk/egui/blob/master/crates/egui_demo_lib/src/demo/drag_and_drop.rs: DnD demo
- https://github.com/emilk/egui/pull/7905 and https://fastframe.dev/next/fastframe-shell: hide-to-tray problems and workaround
- https://raw.githubusercontent.com/tauri-apps/tray-icon/dev/README.md and .../examples/egui.rs and .../examples/winit.rs: tray-icon behaviour
- https://slint.dev/terms-and-conditions: Slint licenses
- https://docs.slint.dev/latest/docs/rust/slint/docs/cargo_features: Slint features, tray and accessibility defaults
- https://docs.slint.dev/latest/docs/slint/reference/window/systemtrayicon.md: Slint tray platforms
- https://github.com/slint-ui/slint/issues/6053 and https://github.com/slint-ui/slint/issues/13236: tray history and bug
- https://docs.slint.dev/latest/docs/slint/guide/development/drag-and-drop, https://docs.slint.dev/latest/docs/slint/reference/drag-and-drop/droparea, https://snapshots.slint.dev/master/docs/slint/guide/experimental/drag-and-drop: Slint DnD
- https://docs.slint.dev/latest/docs/rust/slint/struct.Image: pixel buffer images
- https://raw.githubusercontent.com/slint-ui/slint/master/README.md: Slint overview
- https://raw.githubusercontent.com/iced-rs/iced/master/README.md, https://docs.rs/iced/latest/iced/widget/pane_grid/index.html, https://github.com/iced-rs/iced/issues/124: iced features, DnD, tray
- https://github.com/intendednull/buiy/blob/main/docs/prior-art/accesskit/history.md and .../ecosystem.md: iced AccessKit status (secondary)
- https://raw.githubusercontent.com/DioxusLabs/blitz/main/README.md, https://github.com/DioxusLabs/dioxus/releases/tag/v0.8.0-alpha.0, https://github.com/kindintelligence/dioxus-dnd: Dioxus native status
- https://raw.githubusercontent.com/gtk-rs/gtk4-rs/main/README.md, https://gtk-rs.org/gtk4-rs/git/book/installation_windows.html, https://github.com/wingtk/gvsbuild: GTK4 bindings and Windows packaging
- https://raw.githubusercontent.com/KDAB/cxx-qt/main/README.md and https://doc.qt.io/qt-6/lgpl.html: cxx-qt and Qt licensing
- https://raw.githubusercontent.com/lapce/floem/main/README.md and https://raw.githubusercontent.com/linebender/xilem/main/README.md: Floem and Xilem status
- https://raw.githubusercontent.com/AccessKit/accesskit/main/README.md: AccessKit adapters
- https://www.michaelblaess.de/en/blog/egui-vs-iced, https://trystan-sarrade.com/article/rust-gui-135mb-to-30mb-egui-to-slint, https://an4t.com?p=1182: size and memory anecdotes (low to medium certainty)
- https://github.com/Ciantic/trayicon-rs: alternate tray crate
