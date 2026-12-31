# Q1-02 — Shared Rust backend/service API for the full Q1 workbench

**Status:** implemented (offline). **Branch:** `feature/qt-qml-frontend`.
**Base:** Q1-01 (`791ce79`) on Q0 (owner-accepted). **H2 physical writes:
NOT_REQUESTED** — every physical-commit command is refused in Rust with
`E_H2_NOT_REQUESTED`; this bridge has no A1/write API at all.

This document is the contract for the next slice (Q1 UI in
`apps/studio-qt`): exact JSON request/response shapes, semantics, limits,
evidence labels, preset schema, error codes and the Tauri parity inventory.
No hardware claim is made anywhere below: ACK, RAM readback, measured audio
effect and verified EEPROM persistence remain distinct states, and only RAM
readback of a successful read is ever claimed (`ram_readback_verified`).

## 1. Architecture rationale (shared service, no Tauri changes)

The Q1 service lives in `crates/zac009-qtbridge/src/q1.rs`, behind the
existing C ABI (`zac_q1_command_json` / `zac_q1_state_json`, strings freed
with `zac_q0_free`). It reuses the already-shared pure-Rust crates exactly
as the Tauri adapter does:

* `zac009-core` field codecs + safety policy (PEQ/H8-scoped evidence, output
  gain verified window, crossover freq-only, routing conservative values,
  TA provisional encoding) — the *only* source of editable ranges;
* `zac009-analysis` nominal response (`response.rs`), Auto EQ optimizer,
  Auto TA manual/acoustic estimators, CSV/WAV measurement parsers;
* `zac009-simulator` tracked export-01 fixtures + recording-transport tests;
* `zac009-usb` Linux hidraw (REAL mode, firmware-gated, no fallback).

A new shared service crate was **not** created: the Tauri service is
widget/DTO-shaped (`apps/studio/src-tauri`), and extracting it would risk
the accepted Tauri behaviour for no Q1 gain. Parity is instead achieved by
wrapping the same core/analysis libraries with a Tauri-compatible preset
JSON shape (own directory, see §6) and documenting every Tauri capability as
IMPL/PARTIAL/BLOCKED/NOT_IMPLEMENTED (§9). All `zac_q0_*` functions and the
Q1-01 export/response entry points are unchanged and their tests still pass.

## 2. Session/state model

Two-layer state per session, generation-guarded:

| Layer | Content | Mutated by edits? |
|---|---|---|
| **Snapshot** (immutable) | One coherent read: Bank04 H1–H10 raw blocks (296 B), globals G0/G1/G2 (24 B), Bank03 blocks (5×288 B), decoded model (`decode_channel` Q0 shape + `routing` + `response`), `generation`, mode/firmware/VID:PID/serial/source, `connected_at_unix_ms`, `connection_id` | **Never.** |
| **Draft** (editable) | Separate copy of the Bank04 blocks, `source_snapshot_generation`, `origin` (`connect`, `preset_load:<id>`, …), `field_origins` map, bounded undo/redo history (50 each) | Yes — the only thing edits touch. |

Rules enforced in Rust:

* `connect` is explicit (`simulator` | `real`); REAL failure never falls
  back to simulator data. Disconnect/failure clears snapshot+draft and
  bumps `snapshot_generation`.
* Any mutating/destructive command may carry `expected_generation`;
  mismatch → `E_STALE_GENERATION`, state uncorrupted. No hidden retries.
  Once a real generation exists (`snapshot_generation >= 1`) the field
  is mandatory: absent/zero → `E_MISSING_GENERATION`. Generation 0 is
  the never-connected/offline-only bootstrap state (fresh launch): there
  is no connected snapshot/draft to protect, so absent/zero is accepted
  as the explicit bootstrapped generation, while any nonzero mismatch
  is still `E_STALE_GENERATION` (Q1-09 R2-1). Offline-loaded drafts
  carry `source_generation 0`; a later connect clears the offline draft
  and bumps the generation, after which the strict rule applies again.
  Offline flows at generation 0 never bump the generation.
* Snapshot refresh via Q0 `snapshot_json` re-reads channels; an active Q1
  full snapshot stays coherent with those reads (same generation).
* REAL mode: draft editing + preview only; `real_apply_blocked: true` in
  every capabilities/state document.

### `zac_q1_state_json` / `get_state` document

```jsonc
{
  "ok": true, "q1_schema_version": 2, "schema_version": 1,
  "command": "get_state", "mode": "simulator|real|none", "simulated": bool,
  "connection": {"state": "ready|disconnected|error|…", "error": null|string,
    "vid_pid": "0483:5750", "serial": "…", "transport": "simulator|usb-hid",
    "firmware": "MLPH-EV1.03", "read_only": true,
    "connection_id": 1, "connected_at_unix_ms": 1700000000000},
  "source": "…", "snapshot_generation": 7,
  "snapshot": {"present": true, "generation": 7, "mode": "…",
    "bank04_sha256": "…", "bank03_sha256": "…", "globals_sha256": "…",
    "has_h1_export_data": true, "channels_data_status": ["decoded",…]},
  "globals": { /* §4 */ },
  "channels": [ /* 10 decoded snapshot channels, Q0 shape + routing */ ],
  "draft": {"present": true, "source_snapshot_generation": 7,
    "origin": "connect", "dirty_count": 3,
    "per_channel_changed_fields": [{"channel":"H1","changed_fields":["peq[0].gain",…],"dirty":true},…],
    "field_origins": {"H1.peq[0]": "set_peq_band …"},
    "bank04_sha256": "…", "channels": [/* draft-decoded, response.source=draft */],
    "history": {"undo_depth": 2, "redo_depth": 0, "undo_labels": […], "max_depth": 50}},
  "dirty_count": 3, "selected_channel": null,
  "capabilities": { /* §3 */ },
  "events": […], "log_text": "…",
  "read_only_hardware": true, "real_apply_blocked": true,
  "evidence": {"ack_verified": false, "ram_readback_verified": true,
               "dsp_effect_verified": false, "persisted_verified": false}
}
```

When disconnected, `snapshot.present=false`, `draft.present=false`, and
channels are explicit `unknown` objects (`gain_db: null`, empty PEQ,
`response.model_status: "unavailable"`) — never dummy zeros.

## 3. Capabilities block (`get_capabilities`)

Always reports: `real_apply_blocked: true`,
`hardware_write: "blocked_E_H2_NOT_REQUESTED"`, per-feature status —
`apply_to_device`/`restore_to_device` blocked, simulator-fallback `false`,
live capture/playback **`NOT_IMPLEMENTED`** (no capture adapter exists; the
bridge never auto-plays on real speakers), measurement import implemented,
Auto EQ/TA proposal-only, H1 export implemented (read-only),
routing-mode change unsupported, limiter controls
`unsupported_read_only`, PEQ band bypass unsupported (r31[6] UNKNOWN, not a
bypass), crossover family/order/slope unsupported, globals edit unsupported,
plus the per-field range/evidence table (§4) and the evidence flags.

## 4. Editable parameters (verified/decoded only)

All bounds come from `zac009-core` codecs/safety — no guessed semantics.
Invalid edits return `E_VALIDATION`/`E_UNSUPPORTED_FIELD` **without**
corrupting state. Unknown/pad bytes are preserved exactly (core RMW +
an explicit in-command preservation guard); duplicate frequencies and
arbitrary raw values inside a validated field are never normalised/sorted.

| Command | Fields (draft-only) | Bounds / evidence |
|---|---|---|
| `set_peq_band` `{channel, band 0..30, freq_hz?, gain_db?, bandwidth_octaves?}` | freq / gain / bandwidth | freq 20–20000 Hz (static candidate; INFERRED identity), gain raw 0–1200 (`db = raw·0.1 − 60`, INFERRED), bandwidth raw 0–1000 (`oct = raw·0.01 + 0.05`, INFERRED, strongly-supported hypothesis). Derived `Q = √(2^N)/(2^N−1)` is reported (`q`); direct `q` edits and `bypass`/`enabled` are refused with reasons. Runtime-verified scope is narrow (H3 r17, tested values only) — see `*_runtime_verified_value` flags. |
| `set_output` `{channel, enabled?/muted?, polarity_inverted?, gain_db?/gain_raw?}` | enable, polarity, gain | enable/mute are one byte (0x00/0x01; `muted = !enabled`, not independent). Gain raw **480–600 verified window only** (−12.0…0.0 dB, TEST-006); wider values refused, never clamped. r31[6..7] UNKNOWN preserved. |
| `set_delay_raw` `{channel, delay_raw, provisional?}` | TA raw u16 | Transport 0–65535. H3-tested set `{0,5,10,20}` edits directly; any other value requires explicit `provisional: true` (encoding `raw/48000` **INFERRED**, labelled provisional in the response; max delay UNKNOWN). Without it → `E_PROVISIONAL_ENCODING_REQUIRED`. |
| `set_crossover_freq` `{channel, hpf_freq_hz?, lpf_freq_hz?}` | cutoffs only | 1–20000 Hz (core R32 candidate). `family/order/slope/type_code/…/toggles` → `E_UNSUPPORTED_FIELD` (DCP680 candidates only; `CROSSOVER_TOGGLES_SUPPORTED=false`). Code bytes preserved. |
| `set_routing_lane` `{channel, lane 0..7, value 0\|100}` | r33 lane | Only `0x00`/`0x64` (core conservative verified values, H8-scoped). The resulting row must also be fully conservative (core `patch_r33_block_conservative`); other values refused, never clamped. |

Routing display (snapshot + draft): per-lane `raw/raw_hex/on/off`,
`in_conservative_verified_values`, `physical_percent_candidate`,
`side_hypothesis` (`left-hypothesis`/`right-hypothesis`, **INFERRED**
even/odd parity — never presented as verified), evidence labels, and
per-lane `editable_in_draft` + reason. Affected channel is the lane's own
channel. Routing-mode/source (G0) controls are read-only (`disabled` with
reason in `globals`); no mode changes exist.

Globals display: G0 mode (`label: "UNKNOWN"`, edit unsupported), G0 flags
(VERIFIED_STATIC bits), G1 master volume (raw + dB approximation, verified
window flag; edit unsupported — `GLOBAL_DEVICE_WRITES_SUPPORTED=false`),
G1 gate, G2 opaque UNKNOWN. All preserved raw in presets/backup.

### Draft management

* `copy_channel {from_channel, to_channel, fields?[]}` — explicit pair
  only; fields ⊆ `peq|crossover|output|routing` (default all four).
  Output copies r31 bytes 0–5 only (target unknowns preserved); crossover
  copies frequency words only (target code bytes preserved).
* `revert_draft {channel}` / `{all:true}`; `reset_draft` = revert-all.
  Snapshot is never written.
* `undo_draft` / `redo_draft` — bounded history (50), labels in state.
  Empty → `E_NOTHING_TO_UNDO`/`E_NOTHING_TO_REDO`.
* Edits recompute the draft nominal response immediately
  (`channel_response {draft:true}`, `response.source="draft"`).

## 5. Analysis commands

All analysis is **proposal-only** and **fail-closed**; nothing is applied to
hardware. TA/Auto-EQ previews go to the draft only, push undo history, and
require the provisional-encoding opt-in where a raw mapping is involved.

### Measurement (`zac009-analysis` CSV/WAV parsers, session-local library)

* `measurement_import_csv {content, channel_label?}` — strict CSV
  (declared units in header, monotonic finite freqs, bounded rows);
  always `spl_calibrated:false`, warnings carried through.
* `measurement_import_wav {content_base64, channel_label?}` — strict WAV
  (PCM16/24/32, float32; ≤16 MiB / 64 ch / 8M frames); waveform samples are
  raw/uncalibrated. Base64 is decoded strictly (no whitespace tolerance).
* `measurement_demo {}` — built-in **DEMO** synthetic CSV (labelled;
  +bump near 500 Hz), explicitly not a real capture.
* `measurement_list`, `measurement_preview {measurement_id, max_points?,
  channel_index?}` (bounded/decimated, `measured:true, modeled:false`,
  distinct from nominal traces), `measurement_delete`.
* **Live capture/playback: `NOT_IMPLEMENTED`.** No safe capture/playback
  adapter exists in the SDK; the bridge never starts playback (in
  particular never on real speakers).

### Auto EQ (`auto_eq_propose` → `auto_eq_preview_to_draft`)

```jsonc
auto_eq_propose {channel, measurement_id?|csv_content?|demo:true,
  target_db?=0, freq_min_hz?=20, freq_max_hz?=20000,
  max_boost_db?, max_cut_db?, cuts_only?, max_total_boost_db?,
  max_predicted_boost_db?, max_filter_count?, min/max_frequency_hz?,
  convergence_tolerance_db?, phone_mic?, clipping_detected?,
  low_snr_or_noise_floor_failure?, expected_generation?}
→ {status:"proposal", proposal_only:true, auto_apply:false,
   measured_before_after:false, spl_calibrated:false,
   bands:[{proposed_slot, frequency_hz, gain_db, bandwidth_octaves,
           q_derived, direction}…],
   metrics:{baseline/proposed weighted RMS…},
   predicted_curve:{label:"ESTIMATED/MODELED … NOT a re-measurement",
     estimated:true, re_measured:false, measured:false,
     grid_hz, baseline_db, proposed_db, correction_db, target_db},
   residual_issues:[…], confidence, constraints_used, …}
```

The optimizer is the real `zac009-analysis::optimize_auto_eq` with its real
constraints (boost/cut caps, bandwidth floors incl. min boost bandwidth,
total/predicted boost budgets, deep-cancellation non-fill — **no null-fill**,
uncertainty/confidence; unsupported Tauri-only controls simply don't exist
here). `calibrated_spl`/`calibration_validated: true` are refused
(`E_UNSUPPORTED_FIELD`, no validation workflow). Missing/stale snapshot,
missing measurement, linear units, clipping/SNR flags → structured refusal
(`E_AUTO_EQ_REFUSED` etc.), never a fabricated fit.
`auto_eq_preview_to_draft {channel, bands}` validates every band through
the core PEQ candidate ranges, then writes **draft slots 0..30 in order**
(slot = band index; informed choice documented here and in §10) and pushes
history (undo restores). Predicted curve stays an estimate.

### Auto TA manual (`auto_ta_manual`)

Input: `{channels:[{channel,distance}], distance_unit: m|cm|mm|in|ft,
temperature_c?=20, reference_channel?, encoding_model?=core48k|dcp680,
expected_generation?}`. The Rust calculator supports `cm|in` natively;
`m/mm/ft` are converted here with exact factors (100 / 0.1 / 12) before the
call, never reinterpreted. Output separates **physical input distance**,
**computed electronic delay (ms)**, **acoustic arrival offset**, and the
**INFERRED raw mapping comparison** (`core48k` and `dcp680` raws + issues,
verified set `{0,5,10,20}`), with speed-of-sound formula, tie-break note
and semantics notes. Negative delays (channel farther than an explicit
reference) are reported, never clamped. Missing/negative/non-finite
distances, unknown reference, invalid temperature → typed refusal.

### Auto TA acoustic (`auto_ta_acoustic`)

Input: `{demo:true} | {traces:[{channel,samples[]}]}` |
`{measurement_ids:[wav…], channels?[]}`, `reference_channel`,
`sample_rate_hz?=48000`, plus explicit calibration flags
(`loopback_calibrated`, `loopback_latency_ms`, `reference_validated`,
`common_clock_session`, `sequential_capture`, `sequential_drift_bound_ms`,
`latency_uncertainty_ms`, `bluetooth_path`). Without a validated common
timebase the estimator refuses (fail closed). DEMO synthetic impulses are
labelled DEMO and are not acoustic truth. Output: per-channel relative
delay vs reference, arrival offset, equivalent distance (nominal c),
confidence metrics, INFERRED raw mappings, warnings, honest-limits note
(crossover group delay **not** separated; relative-only; no absolute/SPL
claim). WAV sample-rate mismatch refuses.

### TA preview (`auto_ta_preview_to_draft`)

`{channels:[{channel, proposed_electronic_delay_ms|delay_ms, delay_raw?}],
provisional:true}` — **requires** `provisional: true`
(`E_PROVISIONAL_ENCODING_REQUIRED` otherwise; proposal-only display is the
default). Writes draft delay raws only (INFERRED `raw/48000`), pushes
history, labels field origins. `auto_ta_manual`/`auto_ta_acoustic` also
accept `preview_to_draft:true, provisional:true` for the same preview.

## 6. Presets / backup (Qt store)

Separate directory, **never** the Tauri store: `$ZAC_QT_PRESET_DIR`, else
`$XDG_DATA_HOME/zac-studio-qt/presets`, else
`$HOME/.local/share/zac-studio-qt/presets`, else
`<temp>/zac-studio-qt-data/presets`. Hosts/tests may override via
`BridgeState.q1.set_preset_dir` (Rust-facing).

Record (`zac009.qt-preset.v1`, `schema_version:1`, **`protocol_version:1`**):
same JSON *shape* as the Tauri preset schema (`preset_id`, `series_id`,
`version`, `name`, `description`, `created_at`, `source`, `identity`
(firmware etc.), `provenance`, `source_snapshot_id`, `source_captured_at`,
`snapshot{bank03,bank04,globals}` with per-block `block/size/sha256/raw_hex`,
`typed_fields{channels,note}`, `warnings`, `limitations`) — so files are
human-inspectable and shape-compatible — but it is a distinct `record_kind`
in a distinct directory, so nothing Tauri-owned is read, overwritten or
silently migrated. Firmware must be `MLPH-EV1.03`. Raw bytes + hashes are
authoritative; typed fields are **re-decoded on load** (stored summaries
never trusted). Unknown bytes (r34–r36, pads) are preserved verbatim.

Commands: `preset_save {name, preset_id?, description?, include_draft?,
overwrite?}` (snapshot by default; draft only when explicitly requested;
duplicate → `E_PRESET_EXISTS`), `preset_list` (corrupt files listed as
errors, never fatal), `preset_get`, `preset_load` (→ draft only, works
offline with no session; `restore_to_device` blocked), `preset_rename
{preset_id, new_name, new_preset_id?}` (display name and/or id; Q1-12:
the QML Rename button sends `new_name` — `name` alone is refused
`E_VALIDATION`), `preset_delete`, `preset_export {preset_id,
path?}` (returns JSON string; explicit absolute path write only with
validated parent/name), `preset_import {content|path, preset_id?,
overwrite?}`, `preset_compare {preset_id_a, preset_id_b}` (preview/diff
only; Q1-12 reserved references: either side may be `"snapshot"` = the
current immutable connected-device snapshot (`E_NO_SNAPSHOT` when none;
never simulator/draft fallback) or `"draft"` = the current draft bank04
(`E_NO_DRAFT` when none; globals are snapshot-owned — see the response
`globals_note`). Generation-independent and read-only; response echoes
`reference_a`/`reference_b` ∈ `preset|snapshot|draft`. A stored preset
literally named `snapshot`/`draft` is shadowed for compare only).

Safety: ids `[A-Za-z0-9_-]{1,128}` (no traversal), names 1–120 chars no
controls, ≤2 MiB files, symlinked root/files/targets rejected, atomic
write-temp-then-hardlink (no-overwrite) or rename (explicit overwrite),
per-block + bank + globals SHA-256 verification on every load
(corrupt/tampered/wrong-version → `E_PRESET_CORRUPT`).

## 7. H1 export

`export_h1` (generic command) ≡ the Q1-01 `zac_q1_export_h1_json`: verified
15-block list (group 0x03×5 @288 B + group 0x04×10 @296 B, slot 0), raw hex,
per-block SHA-256, decoded channels + nominal responses, status
`complete|partial|invalid`. Disconnected → explicit `invalid` document (all
`not_attempted`, no hex). Never synthesised, read-only only. Full backup
content is in the preset record (§6) when H1 data is present
(`snapshot.has_h1_export_data`).

## 8. Errors

Envelope: `{"ok":false,"q1_schema_version":2,"schema_version":1,
"command":<name|null>,"error":{"code":<code>,"message":<sanitized>},
"read_only_hardware":true,"real_apply_blocked":true}`.

| Code | Meaning |
|---|---|
| `E_INVALID_REQUEST` | malformed JSON / missing command / bad args shape |
| `E_UNKNOWN_COMMAND` | unknown command (no command console exists) |
| `E_H2_NOT_REQUESTED` | physical commit refused (always, incl. stale/malicious UI) |
| `E_STALE_GENERATION` | `expected_generation` mismatch |
| `E_NO_SESSION` / `E_NO_SNAPSHOT` / `E_NO_DRAFT` | state prerequisite missing |
| `E_INVALID_CHANNEL` / `E_VALIDATION` | bad channel/index/value (never clamped) |
| `E_UNSUPPORTED_FIELD` | field explicitly unsupported (bypass, crossover codes, calibration claims…) |
| `E_PROVISIONAL_ENCODING_REQUIRED` | TA/delay preview without `provisional:true` |
| `E_MEASUREMENT_IMPORT` / `E_NOT_FOUND` | measurement parse / lookup failures |
| `E_AUTO_EQ_REFUSED` / `E_AUTO_TA_REFUSED` | typed analysis refusals (no fabricated fit/delay) |
| `E_PRESET_EXISTS` / `E_PRESET_NOT_FOUND` / `E_PRESET_CORRUPT` / `E_PRESET_STORE` | preset store failures |

Diagnostics: `diagnostics` command ≡ Q0 diagnostics (sanitized events,
`log_text`, no host paths). No network/telemetry anywhere.

## 9. Tauri feature-parity inventory (actual `apps/studio/src-tauri`)

| Tauri capability (Phase 0–6) | Q1-02 status | Reason / contract |
|---|---|---|
| Connection/snapshot/overview (simulator) | **IMPL** | `connect`/`take_snapshot`/`get_state` over same fixtures/session |
| Real device read (hidraw) | **IMPL (shared Q0 path)** | same `connect_real`; firmware-gated, no fallback |
| PEQ/crossover/output/TA draft editors | **IMPL** | `set_*` commands, core bounds; TA raw provisional-labelled |
| Routing matrix display | **IMPL** | r33 lanes, verified-vs-INFERRED labels |
| Routing draft edit | **IMPL (conservative)** | 0x00/0x64 only, core policy |
| Routing/source mode change | **BLOCKED** | G0 semantics UNKNOWN; read-only |
| Presets save/list/get/delete/load-snapshot | **IMPL** | Qt store, compatible shape, draft load |
| Preset rename/export/import/compare | **IMPL** | Qt store commands (§6) |
| Plan/apply/verify/restore to device | **BLOCKED (H2)** | `E_H2_NOT_REQUESTED` in Rust, zero A1 |
| Preset restore to device | **BLOCKED (H2)** | preview/diff only |
| Diagnostics/log export | **IMPL** | `diagnostics` (sanitized) |
| Measurement CSV import/preview/list/delete | **IMPL** | session library, bounded preview |
| Measurement WAV import | **IMPL** | base64 WAV, waveform preview |
| Live capture/playback | **NOT_IMPLEMENTED** | no adapter in SDK; never auto-play |
| Auto EQ propose | **IMPL** | real optimizer, predicted≠re-measured |
| Auto EQ preview into draft | **IMPL (draft)** | Tauri has no direct draft-apply; Qt previews to draft + undo |
| Auto TA manual | **IMPL** | real calculator, provisional preview opt-in |
| Auto TA acoustic | **IMPL (fail-closed)** | real estimator; calibration gates enforced |
| Limiter/unknown-record controls | **BLOCKED (evidence)** | r34–r36 preserved raw only |
| Bluetooth / Android | **NOT_IMPLEMENTED** | out of Q1 scope (evidence-blocked, per Phase 5) |

## 10. Safety invariants & test matrix

Invariants (all tested in `crates/zac009-qtbridge/tests/q1_service.rs`):

1. **Zero A1 frames** across every command path (recording transport,
   simulator + mock-real), including all forbidden-command attacks and
   stale-generation attempts.
2. Snapshot immutable; draft isolated; disconnect/failure clears both and
   bumps generation; REAL failure never falls back.
3. Every editable bound above rejects invalid input without corrupting
   state; unknown bytes preserved (raw roundtrip test).
4. Routing edits restricted to `0x00/0x64` rows (core policy).
5. TA previews require explicit provisional opt-in; analysis refusals are
   typed and never fabricate fits/delays (no null-fill in Auto EQ).
6. Presets: restart persistence, duplicate/corrupt/tampered/wrong-version
   rejection, symlink/traversal rejection, atomic writes, offline load.
7. H1 export complete (simulator) / explicit invalid (disconnected).

Q0/Q1-01 behaviour is preserved: all pre-existing `zac_q0_*` functions,
snapshot shape fields (`schema_version`, `snapshot_generation`,
`channels[].response`, …) and tests are untouched in behaviour (generation
now also bumps on ready-connect/disconnect/fail paths, which is the
documented Q1-01 monotonic contract).

**Known limitations:** live measurement NOT_IMPLEMENTED; crossover
family/slope, routing mode, globals edits, limiter, band bypass BLOCKED by
evidence (read-only with reasons); TA raw encoding INFERRED/provisional;
Auto EQ predicted curve is a nominal model estimate; Auto TA proposed-slot
assignment for Auto EQ preview is sequential draft slots 0..n−1 (the
optimizer's `proposed_slot` is a proposal-local index, rewritten
sequentially into the draft — reordering is a UI follow-up, not a safety
issue); preset `version`/`series_id` are single-version in Q1 (rename =
new display name/id move; no versioned series yet).
