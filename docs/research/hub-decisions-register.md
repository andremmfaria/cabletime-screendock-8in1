# Hub decisions register

Every decision about the hub work in one place. These belong to the user. Each entry gives the options, a suggested default, what each option costs, which tasks of `hub-implementation-plan.md` change if another option is picked, and now a decision line with the answer. The options and consequences stay as written because they document the alternatives that were not taken. Task numbers refer to the plan; they are for planning only and must not be copied into source, docs under `docs/` or commit messages.

Entries are ordered by how early they block work. Group A blocked the start of stage 2. Group B waits for the stage that uses it. Group C is policy. All entries are decided except Q2, Q3 and Q4, where the default is taken and the final answer comes from the Windows host method, Mac availability and a measurement.

## Decisions recorded

Source for every row: the user's answer in conversation.

- Single owner of the dock: option a. An advisory exclusive `flock` taken inside link's `hidraw` open by daemon and hub. A deliberate small daemon behaviour change, shown to the user as a deviation from "no behaviour change".
- D1: option a, remove `screendockd ctl` outright with no stub. Existing scripts fail with an unrecognized subcommand error, a deliberate deviation from "no behaviour change". Tasks 2.10, the 2.13 grep sweeps and the stage 2 acceptance text follow.
- D7: option b, with detail. `/usr/bin/screendockctl` ships inside the `screendockd` package (deb and rpm), there is no separate `screendockctl` package. The hub package only Recommends `screendockd` (no hard dependency), keeps its own rule file `99-screendock-hub.rules` (two packages cannot own one path), and `screendockctl` can drive the hub through the hub control socket when both are installed. Tasks 2.10, 2.12, 4.9, H2.2, `package.yml` and `check-packages.sh` follow.
- H2.1: option a. The panel smoke test is mandatory before stage 3 starts.
- D8: option a. All development on main, one normal push per batch, rollback by reverting the range with a higher version.
- D2, D3, D4, D5, D6, D9, D10, D11: the suggested defaults (a).
- Installed daemon units next to the hub: option a, documented `systemctl mask` and the shared lock, no `Conflicts`.
- Second launch of the hub: option a, it opens the settings window over the hub control socket and exits 0.
- Q1: the suggested default (a), with no cap. The ladder is replaced: work starts at version 2.0.0 (the crate is at 1.6.0 now). Minor bump per stage, patch per commit. Stage 1: 2.0.0 adds the design, plan, review and register documents, 2.0.1 is the move plan commit (tasks 1.2 and 1.3 merged into one commit). Stage 2 runs 2.1.0 to 2.1.12 (13 commits), stage 3 2.2.x, stage 4 2.3.x, stage 5 2.4.x, stage 6 2.5.x. A fix forward takes the next free patch and a version is never reused.
- Q2, Q3, Q4: the suggested defaults are taken but stay open until the Windows host method is tried, a Mac is confirmed, and the idle CPU bar is measured on the prototype.
- J3: option a. X1: option a. X2: option a.

## Group A: needed before the workspace split starts

### D1: what happens to `screendockd ctl`

- Options: (a) remove it and ship `screendockctl` with identical subcommands and exit codes 0, 2, 3, 4; (b) keep `screendockd ctl` as an alias; (c) remove it but keep a stub subcommand that prints a moved message and exits 2, dropped one minor later.
- Suggested default: (c). It breaks no script silently and costs one small function and one test. The plan text currently says (a).
- Decision: (a), remove it outright with no stub. This overrides the suggested default; existing scripts fail with an unrecognized subcommand error, a deliberate deviation from "no behaviour change" (user answer in conversation).
- Consequences: (a) existing scripts fail with an unrecognized subcommand error, a behaviour change in a stage billed as no behaviour change. (b) makes `screendockd` depend on a `screendockctl` library target, an edge the design does not have. (c) leaves a deprecated surface for one release.
- Tasks that change: 2.10 (delete step becomes stub step, one extra test), 2.13 grep sweeps (the string `screendockd ctl` legitimately remains in the stub), stage 2 acceptance on `--help` equality. For (b): 2.8, 2.10, and the design dependency rules.

### D2: one workspace version for all crates

- Options: (a) one `[workspace.package]` version, tag `v<version>` unchanged; (b) per crate versions with a tag prefix for the hub.
- Suggested default: (a). It keeps the rule that every commit bumps one version.
- Decision: (a) (user answer in conversation).
- Consequences: (b) spreads version bumps over several files and needs new tag and release workflow logic.
- Tasks that change: 2.7 (`deploy/set-version.sh`, workflows), 2.8 and later path dependency version strings, 4.9 and stage 5 release steps.

### D3: dependency rule wording for link, widgets and hub

- Options: (a) "no unconditional Linux-only dependencies; target-gated ones allowed"; (b) keep the strict rule.
- Suggested default: (a). Link needs `libc` under `cfg(unix)` for `hidraw` and the host name, and widgets need `zbus` for MPRIS.
- Decision: (a) (user answer in conversation).
- Consequences: (b) needs two more crates, `screendock-hidraw` and `screendock-sources-linux`, and changes the workspace layout in the design.
- Tasks that change: 2.4, 2.8 (cfg gates become crate split), 3.4 (MPRIS moves out), 3.1 and 2.1 layer checks, the design dependency rules and crate list.

### D4: names of the moved area types

- Options: (a) keep `CaptureArea` and `CaptureTarget`; (b) rename to `SourceArea` and `SourceTarget`.
- Suggested default: (a). It is a pure move with no renames.
- Decision: (a) (user answer in conversation).
- Consequences: (b) touches about 100 lines in 17 files and reads better from the hub side.
- Tasks that change: 2.2 (rename commit content), cut C1 and C2 text, Appendix A.

### D5: where `core::display_info` lives

- Options: (a) link; (b) capture, with an injected provider for `PipelineState::display_fields`.
- Suggested default: (a). The pipeline in link needs it and it needs only `protocol::edid` and `EdidSource`. The design tree now says link.
- Decision: (a) (user answer in conversation).
- Consequences: (b) adds an injection seam and a second implementation for the hub.
- Tasks that change: 2.4, 2.5, 2.8, 2.11, Appendix A, design tree and the traceability rows.

### D6: capture tests that load the repo config

- Options: (a) build `LiveSources` from literals and add one drift test in `screendockd`; (b) make capture depend on the daemon file shape.
- Suggested default: (a).
- Decision: (a) (user answer in conversation).
- Consequences: (b) couples a library to the file layout.
- Tasks that change: 2.4, 2.11 (drift test step), 1.3 follow-up on cut C5.

### D7: where `screendockctl` and the udev rule ship (package split)

- Options: (a) as written: `screendockctl` is its own deb and rpm, `screendockd` and the hub depend on it, the hub ships its own rule file `99-screendock-hub.rules`; (b) ship `/usr/bin/screendockctl` inside the `screendockd` package, hub depends on `screendockd` or bundles its own copy at another path; (c) one shared package for rules and ctl.
- Suggested default: (b). With (a), installing the release asset `screendockd.deb` alone fails because the assets are not in an apt repository, so the user must install two files together.
- Decision: (b), with detail: `/usr/bin/screendockctl` ships inside the `screendockd` package (deb and rpm) and there is no separate `screendockctl` package; the hub package only Recommends `screendockd` (no hard dependency) and keeps its own rule file `99-screendock-hub.rules`; `screendockctl` can drive the hub through the hub control socket when both are installed (user answer in conversation).
- Consequences: (a) keeps packages minimal but adds a two file install step (what task H2.2 checks and `docs/install.md` must say). (b) makes the hub depend on the whole daemon package or duplicate a binary. (c) adds a third package.
- Tasks that change: 2.10 (package metadata, `depends`), 2.12, 4.9 (hub `depends`, rule file), H2.2 (install check), `package.yml` and `deploy/check-packages.sh` in 2.10 and 4.9.

### D8: stage 2 on main or on a branch

- Options: (a) main, one push per batch, rollback by reverting the range; (b) a branch with a draft PR, fast-forward main at the end.
- Suggested default: (a), matching how this repo already works.
- Decision: (a), all development on main, one normal push per batch, rollback by reverting the range with a higher version (user answer in conversation).
- Consequences: (b) is safer for published releases (every pushed batch creates a public release, risk R39) but CI only runs on pushes to main and on PRs to main, so the branch needs the draft PR (R29).
- Tasks that change: every batch push step in stage 2, the Rollback paragraph, 2.7 verify (tag creation).

### D9: the `.crate` release asset

- Options: (a) `cargo package --workspace --allow-dirty` if the installed cargo supports it, else drop the asset; (b) publish the library crates.
- Suggested default: (a). The repo says it is not ready for crates.io.
- Decision: (a) (user answer in conversation).
- Consequences: (b) exposes unstable library APIs.
- Tasks that change: 2.7 step 3, 2.8 step 5, `package.yml`, `docs/install.md`.

### D10: what moves out of `deploy/`

- Options: (a) unit, rule, launcher and package script files move to `src/screendockd/packaging/`, scripts stay; (b) move everything; (c) move nothing and only change paths.
- Suggested default: (a).
- Decision: (a) (user answer in conversation).
- Consequences: (c) keeps history simpler but leaves the daemon's packaging far from its crate.
- Tasks that change: 2.12 and its docs and `check-*.sh` paths.

### D11: hub config file

- Options: (a) `$XDG_CONFIG_HOME/screendock-hub/hub_cfg.toml`, reusing the link sections `[display]`, `[encode]`, `[device]`, `[control]`; (b) share the daemon's `screendock_cfg.toml`.
- Suggested default: (a). With (b) the daemon and hub would write over each other.
- Decision: (a) (user answer in conversation).
- Consequences: (b) needs a merge policy and a lock on the file.
- Tasks that change: 3.5, 4.3 (`persist.rs`), 4.9 (config template), `docs/configuration.md`, the design hub settings paragraph.

### Single owner of the dock (round 1 J2, round 2 lock mechanism, risk R31)

- Options: (a) one advisory exclusive `flock` taken inside link's `hidraw` open, by daemon and hub; (b) a root-writable lock file in `/run/lock` keyed by the device; (c) the hub checks the daemon socket only (current plan), plus a daemon-side probe of a hub lock path; (d) accept the one directional check and document it.
- Suggested default: (a). It works across users and needs no runtime directory. (c) fails when `XDG_RUNTIME_DIR` is unset (ssh, cron, containers) or the daemon socket is unreadable.
- Decision: (a), a small deliberate daemon behaviour change shown to the user as a deviation from "no behaviour change" (user answer in conversation).
- Consequences: (a) is a small daemon behaviour change (a second opener fails with a clear message) and must be shown to the user as a deviation from "no behaviour change". (d) leaves two writers possible when the daemon starts second.
- Tasks that change: 2.8 (lock in link `hidraw`), 3.6 (platform lock files and tests; keep the socket probe for a clear message), stage 2 and 3 acceptance wording, H3.1 (record what actually happens), risks R16, R31, R32, plus a note in `docs/hub.md`.

### Installed daemon units next to the hub (round 2, risk R32)

- Options: (a) document `systemctl mask` of the three system units in `docs/install.md` and rely on the shared lock; (b) add a package level `Conflicts`; (c) do nothing.
- Suggested default: (a). `Conflicts` is too strong because the daemon stays a supported product.
- Decision: (a) (user answer in conversation).
- Consequences: (a) depends on the lock decision above to protect an unmasked machine. (c) gives two owners on every replug.
- Tasks that change: 4.9 (install docs, package metadata), H3.1 and H3.3 (mask and unmask steps stay), 3.6.

### H2.1 mandatory or optional (round 2)

- Options: (a) required before stage 3 starts (one 10 minute run with the user); (b) optional, as the plan now says.
- Suggested default: (a). The goal says no behaviour change in the daemon and this is the only panel proof. Without it, an H3.1 failure cannot be attributed to the split or to the engine.
- Decision: (a), the panel smoke test is mandatory before stage 3 starts (user answer in conversation).
- Consequences: (a) delays stage 3 by one user session. (b) risks an unattributable failure later.
- Tasks that change: task H2.1 (drop "optional"), stage 2 acceptance wording, stage 3 dependencies line.

## Group B: needed when the stage that uses it starts

### Second launch of the hub (round 2)

- Options: (a) the second launch asks the running instance to open the settings window over the hub control socket, then exits 0; (b) the second launch refuses and exits non-zero (the plan today); (c) the second launch opens a second window in the same process.
- Suggested default: (a). With close to tray, (b) strands a user whose tray is missing.
- Decision: (a) (user answer in conversation).
- Consequences: (a) adds one request to link's control protocol and a handler in the hub. (c) is not possible with the single owner rule.
- Tasks that change: 3.5 or 3.6 (new control request and test), 4.7 (tray fallback text), 4.4 (handler on the UI loop), `docs/control.md`.

### Q1: final version or version cap

- Options: (a) use the ladder (2.0.0 up to 2.5.x, minor per stage and patch per commit); (b) the user sets a final version or a cap.
- Suggested default: (a). Ladder numbers are positions, and a fix forward shifts them.
- Decision: (a), no cap, with the new ladder starting at 2.0.0 (see Decisions recorded) (user answer in conversation).
- Consequences: (b) changes every commit message version in the plan and the docs-only bump rule.
- Tasks that change: Ground rule 2, every task's commit line, `deploy/set-version.sh` use.

### Q2: how the Windows host is reached

- Options: (a) the parent uses the method in `windows-host-access-session.md`; (b) the user runs the example or the probe and reports numbers.
- Suggested default: (a), falling back to (b). The plan did not open that file.
- Decision: default taken (a), falling back to (b); still open until the method is tried (user answer in conversation).
- Consequences: (b) slows each Windows task by a round trip.
- Tasks that change: 4.1 step 3, 5.1, 5.4, 5.7, H4.3 Windows part.

### Q3: is a Mac with the dock available

- Options: (a) yes, run stage 6; (b) no, stage 6 stays unstarted and risks R4 and R3 (macOS part) stay open.
- Suggested default: (b) until the user says otherwise.
- Decision: default taken (b); still open until the user confirms whether a Mac is available (user answer in conversation).
- Consequences: (a) adds about five tasks and a macOS runner.
- Tasks that change: 6.1 to 6.5, 5.6 note reuse, design stage 6.

### Q4: idle CPU bar for the hidden hub window

- Options: (a) under 3 percent of one core above the same hub run `--headless`; (b) a different bar.
- Suggested default: (a), a starting assumption to confirm after the prototype measures real numbers.
- Decision: default taken (a); still open until the prototype measures real numbers (user answer in conversation).
- Consequences: a lower bar may force the `reopen-loop` or minimize strategy.
- Tasks that change: 4.1 verify, stage 4 acceptance, 4.6 idle measurement, H4.3.

### J3: license wording (Ground rule 10)

- Options: (a) "permissive license compatible with MIT", listing WTFPL and ISC as seen; (b) keep the current list (MIT, Apache-2.0, BSD, Unlicense, OFL).
- Suggested default: (a). The current list would reject `ffmpeg-next` (WTFPL), which the repo already ships.
- Decision: (a) (user answer in conversation).
- Consequences: (b) needs an explicit exception for `ffmpeg-next`.
- Tasks that change: Ground rule 10 only, plus the dependency check step of every task that adds a crate.

## Group C: policy items found by round 3

### X1: thin `utils/logging.rs` re-export in library crates

- Options: (a) a thin re-export of link's initialiser satisfies the "one `logging.rs` per crate" convention; (b) a real file per library crate.
- Suggested default: (a). Library crates do not initialise logging.
- Decision: (a) (user answer in conversation).
- Consequences: (b) duplicates the initialiser or adds wrapper code with no use.
- Tasks that change: 2.11, 3.1, 2.10 (ctl uses the shared initialiser).

### X2: dates inside research documents

- Options: (a) keep release dates and the research date in `hub-ui-toolkits.md` as evidence (54 date strings), since research notes in this directory are already dated by filename; (b) remove or rewrite them to follow the strict "no dates" rule.
- Suggested default: (a). The dates are the evidence for "latest version" claims. The plan itself contains none.
- Decision: (a) (user answer in conversation).
- Consequences: (b) removes the ability to judge staleness of the version table.
- Tasks that change: none in the plan. Edits only to `hub-ui-toolkits.md`.

## Applied, not open unless the user objects

J1 and J4 are fix-forward gap fixes that the user did not contest; the rest of this register is decided.


- J1 (capture factory reads the aggregate `Config`): applied as cut C12 in task 2.4, because only one resolution compiles. Alternative of a small `CaptureSettings` value is left to the task.
- J4 (hub rpm needs the ffmpeg requires table): applied in task 4.9.
