# Q1-04 — Feature parity matrix: Qt/QML (Q1) vs Tauri Phase 0–6

Method: capabilities were taken from the **actual code** —
Tauri commands in `apps/studio/src-tauri/src/commands.rs` (registered in
`apps/studio/src-tauri/src/lib.rs`) and the shared Rust crates — not from
roadmap checkboxes. Qt status is from `crates/zac009-qtbridge/src/q1.rs`
(command dispatch in `zac_q1_command_json`), `apps/studio-qt/src/backend.*`,
`apps/studio-qt/qml/Main.qml`, and the offline test record
(`q1-02-backend-api.md` §9–10, `q1-03-ui.md`, QtTest 34, Rust workspace).
Statuses: **IMPLEMENTED** / **PARTIAL** / **EVIDENCE_BLOCKED** /
**NOT_IMPLEMENTED**. “Blocked (H2)” means implemented as a *refusal* in
Rust — the capability is deliberately unavailable until a separately
authorized H2 task.

## Architecture honesty note

The two frontends share the pure-Rust core (`zac009-core` codecs/policy),
`zac009-analysis` (response model, Auto EQ optimizer, Auto TA estimators,
CSV/WAV parsers), `zac009-simulator` fixtures and `zac009-usb` hidraw.
There is **no single shared service crate**: the Tauri service lives inside
its adapter (`apps/studio/src-tauri`), and the Qt service is
`zac009-qtbridge`’s `q1` module over the C ABI. Parity is therefore at the
*capability* level (same underlying algorithms/libraries, Tauri-compatible
preset JSON shape), not a shared service binary. No Tauri code was changed
by Q1.

## Matrix

| # | Capability (Tauri Phase 0–6) | Tauri evidence | Qt Q1 status | Qt evidence / reason |
|---|---|---|---|---|
| 1 | Simulator connect + snapshot/overview | `connect`/simulator fixtures | **IMPLEMENTED** | `connect(simulator)` over tracked export-01 fixtures; banner-labelled; `q1.rs`, Main.qml Tuning view |
| 2 | Real-device read-only connect (hidraw, firmware `MLPH-EV1.03` gate) | USB adapter Phase 2 | **IMPLEMENTED** (offline-verified, hardware PENDING_OWNER) | Shared Q0 `connect_real`; REAL failure never falls back to simulator; physical run not claimed |
| 3 | Coherent snapshot (Bank03+Bank04+globals, generation) | snapshot commands | **IMPLEMENTED** | Immutable snapshot layer + monotonic `snapshot_generation` (`q1.rs`); stale-reply discard in C++ Backend |
| 4 | Channel strip H1–H10 (gain/mute/enable display) | overview | **IMPLEMENTED** | Persistent strip; H9 “Sub” / H10 “Center” are owner-observed labels only |
| 5 | Nominal response graph (PEQ/HPF/LPF/combined/gain) | analysis | **IMPLEMENTED** (nominal model) | Rust `zac009-analysis::response` traces; QML plots only; assumed 48 kHz Fs, excluded components named — never “measured” |
| 6 | PEQ draft editing (31 bands/ch: freq/gain/BW) | draft editors | **IMPLEMENTED** | `set_peq_band` etc., core-bounded ranges; BW shown as octaves (raw·0.01+0.05, INFERRED), Q derived |
| 7 | Crossover draft editing | draft editors | **PARTIAL** | Cutoff Hz only (HPF/LPF); family/order/slope **EVIDENCE_BLOCKED** (unknown) — shown disabled with reason |
| 8 | Output levels / enable / polarity (draft) | draft editors | **IMPLEMENTED** | Gain window verified (−12…0 dB); polarity is a switch, not arbitrary phase; mute≠enable kept distinct |
| 9 | Band bypass | — (unsupported) | **EVIDENCE_BLOCKED** | No verified bypass semantics; fields stay read-only/disabled |
| 10 | Routing matrix display (r33 lanes) | routing view | **IMPLEMENTED** | Verified-vs-INFERRED lane labelling; no Dolby-semantics claim |
| 11 | Routing draft editing | routing drafts | **PARTIAL** | Conservative core policy only (`0x00`/`0x64`); routing/source **mode** change EVIDENCE_BLOCKED (G0 UNKNOWN) |
| 12 | TA manual distance → delay preview | TA calculators | **IMPLEMENTED** | Rust preview; physical distance vs computed delay vs INFERRED raw kept separate; negatives reported, never clamped |
| 13 | TA acoustic (Auto TA from impulse data) | analysis | **IMPLEMENTED** (fail-closed) | Real estimator; calibration/confidence gates refuse rather than fabricate |
| 14 | TA preview into draft | — | **IMPLEMENTED** | Explicit provisional opt-in; undoable; Auto EQ/TA never auto-apply |
| 15 | Presets: save/list/get/delete/load-snapshot | `studio_presets_list`/`preset_save`/`preset_get`/`preset_delete`/`preset_load_snapshot` | **IMPLEMENTED** (load semantics differ) | Qt store (`$XDG_DATA_HOME/zac-studio-qt/presets`, `$ZAC_QT_PRESET_DIR` override), Tauri-compatible shape, atomic writes, symlink/traversal rejection. Tauri `load_snapshot` registers into a snapshot registry for restore planning; Qt `preset_load` loads into the **draft** instead — related, not equivalent |
| 16 | Presets: rename/export/import/compare | `studio_compare` (preset-vs-preset-vs-current three-way UI in Tauri) | **PARTIAL** | Qt rename/export/import implemented (schema/firmware validated, unknown bytes preserved); Q1-12: Rename button fixed (`new_name`), `preset_compare` supports reserved `"snapshot"`/`"draft"` references so the QML preset-vs-snapshot buttons work and display results — still no preset-vs-preset picker / three-way compare view, hence PARTIAL (counts unchanged) |
| 17 | Full read-only device backup / H1 export (15 blocks) | export tooling | **PARTIAL** | Tooling+schema implemented & simulator-verified (`zac_h1_export`, `zac_q1_export_h1_json`, GUI save); **real-device run PENDING_OWNER** |
| 18 | Plan/apply/verify/restore | `studio_plan_apply`/`execute_plan`/`verify_state`/`plan_restore`/`execute_restore` (`commands.rs:214-290`) — implemented **against the in-memory simulator** (confirmed-plan execute + readback verify, zero A1), explicitly *not* a device write path | **PARTIAL** | Qt has draft preview/diff + undo (the safe half); plan-execute/verify against even a simulator is not exposed, and any *device* apply is **EVIDENCE_BLOCKED (H2)** — Rust refuses with `E_H2_NOT_REQUESTED`, zero A1 frames in all tests |
| 19 | Measurement import (CSV freq-response) | analysis import | **IMPLEMENTED** | Session library; measured vs modelled traces kept distinct; SPL uncalibrated unless metadata says otherwise |
| 20 | Measurement import (WAV) | analysis import | **IMPLEMENTED** | Base64 WAV path in service; waveform preview bounded |
| 21 | Live capture / playback | — | **NOT_IMPLEMENTED** | No capture/playback adapter exists; button shown disabled with reason; never auto-plays on real speakers |
| 22 | Auto EQ propose | optimizer | **IMPLEMENTED** | Real `zac009-analysis` optimizer; proposal-only, predicted ≠ re-measured, deep nulls not filled |
| 23 | Auto EQ preview into draft | — | **IMPLEMENTED** | Preview-to-draft + undo (sequential draft slots 0..n−1; Tauri has no direct draft-apply) |
| 24 | Diagnostics / sanitized log+trace export | `studio_diagnostics`/`diagnostics_trace`/`diagnostics_export` (bounded op-history + sanitized bundle, per-channel raw inspector) | **PARTIAL** | Qt Diagnostics workspace: connection state, sanitized `diagnostics_json`, log text, capabilities — but no op-history trace/export-bundle equivalent and no raw-block inspector |
| 25 | Limiter / unknown-record (r34–r36) controls | — | **EVIDENCE_BLOCKED** | Preserved raw only; never exposed as writable controls |
| 26 | Globals (G0/G1/G2) editing | — | **EVIDENCE_BLOCKED** | Read-only in Q1; preserved raw in presets/backup |
| 27 | Master volume / source switching to device | — | **EVIDENCE_BLOCKED (H2)** | Any device-side effect is a write; blocked. (Local UI preferences only.) |
| 28 | Bluetooth control | Phase 5 discovery only | **NOT_IMPLEMENTED** | Out of Q1 scope; no control surface |
| 29 | Android build/runtime | Phase 5 readiness | **NOT_IMPLEMENTED** | Out of Q1 scope |
| 30 | Hardware writes / EQ preset recall to device | — | **EVIDENCE_BLOCKED (H2)** | Same gate as #18; loading a preset never writes hardware |

## Summary

- **Implemented (offline):** discovery/snapshot (simulator + real-read
  path), tuning draft (PEQ/crossover-cutoff/levels/polarity), routing
  display + conservative draft edit, manual/acoustic TA (fail-closed),
  local presets (full lifecycle), measurement CSV/WAV import, Auto EQ
  propose + draft preview, Auto TA, diagnostics, H1 export tooling.
- **Partial:** crossover family/slope, routing mode, H1 real-device run
  (owner-authorized evidence still outstanding).
- **Evidence-blocked:** everything that would write to hardware (H2),
  limiter/unknown records, globals editing, band bypass.
- **Not implemented:** live capture/playback, Bluetooth, Android.

Count by row (Q1-07 High-3 correction; recount from the status column of
rows 1–30 above; reviewer-authoritative): **16 IMPLEMENTED, 6 PARTIAL
(rows 7, 11, 16, 17, 18, 24), 5 EVIDENCE_BLOCKED (rows 9, 25, 26, 27, 30),
3 NOT_IMPLEMENTED (rows 21, 28, 29) = 30 rows**. (Rows 7/11/18 also carry
evidence-blocked sub-items named in their cells without changing the row
status; several EVIDENCE_BLOCKED rows share the single H2 gate.)

Qt-only beyond Tauri (not parity gaps): real hidraw discovery/connect
(Tauri is simulator-only by construction), H1 export, output-level draft
editing (Tauri shows levels read-only), copy-channel, preset
rename/export/import-from-file, Auto EQ/TA preview-into-draft. The
biggest deliberate divergence is row 18: Tauri implements a full
simulator plan→execute→verify→restore lifecycle; Qt intentionally has no
equivalent — editing is draft-only even against the simulator.
No capability is claimed beyond its evidence: ACK ≠ RAM readback ≠ measured
effect ≠ verified persistence, and only readback of a successful read is
ever claimed (`ram_readback_verified`).
