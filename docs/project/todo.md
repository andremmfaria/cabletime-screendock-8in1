# TODO

Updated: 2026-12-03 09:37 UTC by orchestrator. Last handover: [2026-12-03-0917.md](handovers/2026-12-03-0917.md). Done versus open reconciliation for the old todo: same handover and [ledger.md](ledger.md).

Functional means: the hub runs on the dock on Linux, shows widgets, survives unplug and replug, and is editable live. A tick means verified live, with evidence in a handover.

## Now (max 5, in order)

- [ ] P-001-T1 Move packaging into `src/screendockd/packaging/`. [agent] [none] plan: [P-001-hub](plans/P-001-hub/remaining-tasks.md)
- [ ] P-001-T2 Documentation sweep for the five crate workspace. [agent] [none] blocked by P-001-T1

## Next (ordered)

- [ ] P-001-T3 Panel smoke test on the real dock, owner watching. [dock] [parent] blocked by P-001-T1
- [ ] P-001-T4 Install and upgrade check in throwaway containers. [parent] blocked by P-001-T1
- [ ] P-001-T5 Port the widget renderer lane into the workspace. [agent] blocked by P-001-T3, P-001-T4
- [ ] P-001-T6 Port the data sources lane into the workspace. [agent] blocked by P-001-T3, P-001-T4
- [ ] P-001-T7 Port the editor core lane into the workspace. [agent] blocked by P-001-T3, P-001-T4
- [ ] P-001-T8 Hidapi transport adapter: mock loopback, golden framing tests, first windows-latest CI job. [agent] [app-only] [offline]
- [ ] P-001-T36 Windows adapter ports and windows-latest CI. [agent] [app-only] [offline] blocked by P-001-T8
- [ ] P-001-T41 macOS build and device enumeration offline, macos-latest CI. [agent] [app-only] [offline] blocked by P-001-T8
- [ ] P-001-T35 Vendor driver disable/restore procedure, written as a runbook from existing research. [agent] [none] [offline]
- [ ] P-001-T37 Media Foundation encoder, PSNR checked on windows-latest CI. [agent] [app-only] [offline]

## Waiting on owner

- None.

## Parked (each has a revive condition)

- P-001-T9 egui close-to-tray prototype lane. Revive when: a desktop session is available to the parent.
- P-001-T10 Widgets crate and headless hub engine (T10 to T20). Revive when: P-001-T3 and the lane ports are done.
- P-001-T21 Editor, UI shell, tray and Linux hub packaging (T21 to T33). Revive when: P-001-T20 is done.
- P-001-T34 Live Windows validation on the real host and dock (T34, T47, T48, T40). Revive when: P-001-T46 is done.
- P-001-T49 Live macOS validation on the real host and dock (T49, T50). Revive when: P-001-T46 is done.

## Open incidents and anomalies

- None.

---
Rules: one or two lines per item. No commit shas, no narrative, no done items, no superseded text. Every item has an ID that resolves to a plan task or an incident. Detail lives in the linked plan.
