# Q1-12 — Fix real QML→Rust argument mismatches (preset Rename, Compare), audit all QML q1Cmd calls, rebuild Q1 AppImage

Date: 2026-12-30 · Branch: `feature/qt-qml-frontend` · Base: `e180ff6` (Q1-11)
Scope: production bug fixes + tests + AppImage rebuild. No hardware/USB/HID;
no Tauri edits; no push/publish/tag/sign/merge. `q1-review.md`,
`q1-review-r2.md`, `q1-review-r3.md` untouched.

**No PASS is claimed.** Independent re-review is pending.

## Defects and fixes

### 1. Rename (was broken at every generation)

QML sent `preset_rename {preset_id, name}`; Rust `cmd_preset_rename`
(`crates/zac009-qtbridge/src/q1.rs`) requires `new_name` → every Rename
click failed `E_VALIDATION`. Fix (QML side, per task preference; Rust
contract and validation unchanged):

- `apps/studio-qt/qml/Main.qml` Rename button now sends
  `{preset_id: pid, new_name: presetNameField.text.trim()}`.
- QtTest `q1PresetRenameAndCompareButtons`: types into the real
  `presetNameField`, clicks the real `presetRename_<row>` button, asserts
  `preset_rename succeeded`, no error, and the refreshed list shows the
  new display name under the same preset id. (Offscreen synthetic clicks
  may miss stacked delegates; the established `clicked()` fallback is
  used and logged — identical QML handler, identical Rust command.)

### 2. Compare with snapshot (was broken; result also invisible)

QML sent `preset_compare {preset_id_a: pid, preset_id_b: "snapshot"}`;
Rust treated `"snapshot"` as a preset-store filename → normally
`E_PRESET_NOT_FOUND`. Additionally `presetCompareDoc` was never assigned,
so even a successful compare rendered nothing.

Chosen semantics (preferred option in the task): reserved references in
`preset_compare` for either side —

- `"snapshot"` = the current immutable connected-device snapshot model
  (`state.q1.snapshot`: bank04 x10 + globals). None →
  `E_NO_SNAPSHOT` with an explicit message; **never** falls back to the
  simulator fixture or the draft.
- `"draft"` = the current editable draft bank04. None → `E_NO_DRAFT`.
  The draft model carries no globals of its own, so a draft side uses
  the snapshot globals (or empty when no snapshot exists); the response
  states this in `globals_note` so `globals_equal` is never misread.
- Any other id = stored preset (unchanged `is_safe_id` validation before
  any path join; traversal still `E_VALIDATION`).
- Generation-independent read-only: no `check_generation`, no mutation,
  no hardware write (verified in tests: stale `expected_generation` is
  ignored, draft/generation unchanged after compares).
- Response adds `reference_a`/`reference_b` (`preset|snapshot|draft`),
  `reserved_references` documentation, `globals_note`,
  `snapshot_generation`; per-channel `changed_fields` and
  `bank04_equal`/`globals_equal` unchanged.
- A stored preset literally named `snapshot`/`draft` is shadowed **for
  compare only**; still reachable via get/load/export/delete/rename.

QML side: `presetCompareDoc` is now populated on `preset_compare`
replies and `presetCompareLabel` renders a human summary
(`Compare <a> [kind] vs <b> [kind]: bank04 equal/DIFFERENT · globals …
changed: H1 (output.gain)…`); the Presets help text documents the
reserved reference. Both Compare buttons (row + selected-vs-snapshot)
are covered by the new QtTest slot (real clicks, `reference_b ==
"snapshot"`, `bank04_equal`/`globals_equal` true, label text visible).

### 3. Systematic QML→Rust audit

Every `root.q1Cmd(...)` call, smoke-scenario command, and typed
`backend.*` helper in `Main.qml`/`backend.cpp` was checked against the
Rust dispatcher (`q1.rs` `q1_command` match) argument names/required
fields. Result:

| QML / helper call | Rust command | Args sent vs required | Verdict |
|---|---|---|---|
| `take_snapshot {}` (ensureSnapshot, on connect) | `take_snapshot` | generation-creating; absent/zero OK | OK |
| `undo_draft {}`, `redo_draft {}` | same | generation via C++ injection | OK |
| `revert_draft {channel}`, `revert_draft {all:true}` | `cmd_revert` | `channel` / `all` | OK |
| `reset_draft {}` | `cmd_reset_draft` → all | OK |
| `copy_channel {from_channel,to_channel,fields}` | `cmd_copy_channel` | fields ⊆ peq/crossover/output/routing | OK |
| `backend.setPeqBand` → `set_peq_band {channel,band,freq_hz,gain_db,bandwidth_octaves}` | `cmd_set_peq_band` | all optional-but-one-required; QML always sends all three | OK |
| `backend.setOutput` → `set_output {channel,enabled,polarity_inverted,gain_db}` | `cmd_set_output` | OK |
| `backend.setDelayRawProvisional` → `set_delay_raw {channel,delay_raw,provisional:true}` | OK (provisional explicit) |
| `backend.setCrossover` → `set_crossover_freq {channel,hpf_freq_hz,lpf_freq_hz}` | no family/slope/toggle keys sent | OK |
| `backend.setRoutingLane` → `set_routing_lane {channel,lane,value}` | value ∈ {0,100} from `0x64` toggle | OK |
| `auto_ta_manual {channels:[{channel,distance}],distance_unit,temperature_c,reference_channel?}` | `cmd_auto_ta_manual` | OK |
| `auto_ta_preview_to_draft {channels:[{channel,proposed_electronic_delay_ms,delay_ms}],provisional:true}` | Rust reads `proposed_electronic_delay_ms`/`delay_ms` | OK |
| `auto_ta_acoustic {demo:true,reference_channel}` | fail-closed gates | OK |
| `preset_save {name}` / `{name,include_draft:true}` / smoke `{name,overwrite:true}` | `cmd_preset_save` requires snapshot; save-draft needs draft (QML gates `hasDraft`; snapshot-save gates `connected`) | OK (offline save-draft refusal is by design) |
| `preset_list {}` | read-only | OK |
| `preset_load {preset_id}` | OK (offline-capable) |
| `preset_rename {preset_id,name}` → **`new_name`** | **FIXED (defect 1)** |
| `preset_compare {preset_id_a,preset_id_b:"snapshot"}` | reserved ref (defect 2) | **FIXED** |
| `preset_export {preset_id}` (path inside Rust optional) | OK |
| `preset_delete {preset_id}` | OK |
| `preset_import {content}` | OK |
| `export_h1 {}` (×2 buttons) | read-only export doc | OK |
| `measurement_demo {}` + back-to-back `measurement_list {}` | **FIXED (defect 4)** |
| `measurement_list {}` | OK |
| `measurement_preview {measurement_id,max_points:256}` | OK |
| `measurement_delete {measurement_id}` + back-to-back `measurement_list {}` | **FIXED (defect 4)** |
| `measurement_import_csv {content}` | OK |
| `auto_eq_propose {channel,demo:true\|measurement_id,target_db,freq_min_hz,freq_max_hz,max_boost_db,max_cut_db,cuts_only}` | all optional-with-defaults in Rust; `demo`/`measurement_id` resolve per `resolve_measurement_for_analysis` | OK |
| `auto_eq_preview_to_draft {channel,bands:[{frequency_hz,gain_db,bandwidth_octaves}]}` | band keys match exactly | OK |
| `backend.requestBlockedApply()` → `apply_to_device` | forbidden list → `E_H2_NOT_REQUESTED` | OK (intentional probe) |

### 4. Double-send supersede bug (found by the audit)

`Backend::q1Command` keeps a single outstanding request: a second call
supersedes the first and its reply is dropped. Two QML handlers issued
back-to-back pairs, so the first command's reply (and its success
signal) was silently discarded:

- DEMO button: `measurement_demo` immediately followed by
  `measurement_list` — the demo import still executed in Rust, but its
  reply was dropped (the Q1-11 test worked around this by driving the
  commands sequentially; R3-L1).
- Measurement Delete: `measurement_delete` + immediate
  `measurement_list` — same supersede.

Fix: both handlers now issue only the mutating command; the existing
`onQ1CommandFinished` auto-refresh (`measurement_demo`/`delete`/
`import_csv` → `measurement_list` on success) repopulates the list after
completion. No Rust change.

### Intentionally not GUI-bound / live (unchanged)

- Rust commands with no QML button: `connect`/`disconnect` (C++ Q0 path),
  `get_state`/`get_draft`/`get_routing`/`capabilities`/`diagnostics`/
  `channel_response` (state reads via C++), `preset_get` (list summaries
  suffice), `measurement_import_wav` (no WAV picker in UI; service-level
  only), `validate_path`/`read_file_text`/`write_file_text` (C++ file IO
  helpers used instead). Live capture/playback remains
  `NOT_IMPLEMENTED` (disabled button); `preset_restore_to_device` and
  all forbidden writes remain `E_H2_NOT_REQUESTED`.

## Tests

- Rust: new `preset_compare_reserved_snapshot_and_draft_refs`
  (preset-vs-snapshot equality; preset-vs-draft `output.gain` diff;
  snapshot-vs-draft; preset-vs-preset intact; traversal `E_VALIDATION`;
  stale-generation ignored; no mutation; offline `E_NO_SNAPSHOT` /
  `E_NO_DRAFT`; `snapshot`-named preset shadowing; zero-A1 frames).
- QtTest: new `q1PresetRenameAndCompareButtons` (real field + real
  Rename/Compare clicks, connected simulator; visible renamed list row
  and compare label). The Q1-11 fresh-launch gen-0 slot is intact
  (its stale NOTE comment updated; its direct-contract rename leg kept
  to pin gen-0 behaviour, now-redundant-but-harmless). Connected
  generation strictness untouched (`q1NoStaleOverloadAfterReconnect`).

Gates (exact):

- Rust: `cargo fmt --all -- --check` clean; `cargo clippy --workspace
  --all-targets -- -D warnings` clean; `cargo test --workspace`:
  **408 passed / 0 failed** (407 previous + 1 new), zero-A1 recording
  tests included.
- Python: **308 tests, OK (skipped=7)**.
- QtTest: **41/41 host** (Qt 6.10.2) and **41/41 clean bookworm**
  (Qt 6.4.2, fresh build dir `/tmp/q112-bookworm-build`), 0 failed.
  *(Q1-14 note: the R4 re-review could not reproduce the bookworm 41/41 —
  harness supersede race, `q1-review-r4.md` R4-1. Fixed test-only in Q1-14
  (`q1-14-harness-fix.md`); clean-bookworm 41/41 x3 re-verified there.)*
- `git diff --check` clean; Tauri diff vs `492e9ac` empty
  (`git diff --name-only 492e9ac -- apps/studio src-tauri` → nothing);
  zero-A1/hardware-write tests pass (Rust recording transport).

## AppImage (Q1 rebuild)

Built fresh in `q0-bookworm` (Qt 6.4.2, pinned linuxdeploy tools,
`scripts/build-appimage.sh`, fresh build dir + `CARGO_TARGET_DIR=
/tmp/q1-cargo-bookworm`; Dialogs module bundled — verified
`usr/qml/QtQuick/Dialogs/libqtquickdialogsplugin.so` in the bundle):

- Deliverable: `/home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage`
  (+ `.sha256`, replaced in place; previous artifact backed up outside
  the deliverable dir during the swap).
- **34,748,920 bytes, SHA-256
  `f72109cb0dbfe790d51424ed7fe3e6571f47c29ecdc108a798838dfe1fa81bf4`**
  (commit: this Q1-12 commit on `feature/qt-qml-frontend`).
- GLIBC max **2.35** (objdump over binary + bundled Qt libs); `ldd` on
  the extracted binary: **0 missing**.
- Fix strings verified in the extracted binary/QML: `new_name is
  required`, `E_NO_SNAPSHOT`, QML `new_name: presetNameField`,
  `preset_id_b: "snapshot"` (×2).
- Packaged Xvfb software smoke (fresh disconnected launch of the actual
  AppImage, `--software --appimage-extract-and-run`, isolated HOME):
  window renders DISCONNECTED state, stderr empty, screenshot
  non-blank (132,368 B, stddev > 0).
- Q0 rollback untouched: `ZAC-Studio-Qt-Q0.1.0-x86_64.AppImage`
  33,761,784 B, SHA-256 `83d25d65…da5f` (re-verified).
- Packaged screenshots: regenerated (UI pixels changed — the Presets
  help-label text; `compare -metric AE` vs the previous set: 106,321 px
  at 1280×720 / 129,513 px at 1920×1080 on the presets captures). Both
  sets installed and validated: **15 + 15 PNGs, each >2 KB and
  non-blank** (all ≥125 KB with nonzero stddev), presets captures
  visually inspected (updated help text + populated row actions).

## Docs updated

- New: this file (`docs/architecture/q1-12-ui-arg-fixes.md`).
- `docs/architecture/q1-02-backend-api.md`: `preset_compare` reserved
  references documented (`"snapshot"`/`"draft"`, error codes, shadowing,
  generation-independence); `preset_rename` argument spelled out.
- `docs/architecture/q1-05-release-report.md` banner + `docs/q1-handoff-report.md`:
  current artifact hash/size/counts (Rust 408, QtTest 41); independent
  re-review pending.
- `docs/architecture/q1-04-parity.md` row 16: PARTIAL unchanged (no
  three-way compare view yet) — wording now reflects that the
  preset-vs-snapshot path works via the reserved reference; counts
  unchanged (16/6/5/3=30).
- `docs/architecture/task-board.md`: Q1-12 row added.
- `docs/architecture/q1-11-fresh-test-evidence.md`: reference note that
  the Rename mismatch it flagged is fixed by Q1-12.

## Remaining limitations

- Compare has no preset-vs-preset picker UI (bridge supports it; QML
  wires preset-vs-snapshot only) — parity row 16 stays PARTIAL.
- A preset literally named `snapshot` or `draft` cannot be a compare
  operand (reserved); documented above.
- `measurement_import_wav` has no GUI file picker (service/API only).
- No hardware validation of any kind was performed (offline scope);
  H1 `PENDING_OWNER`, H2 `NOT_REQUESTED`; GPU/Wayland/Gentoo/real HID
  NOT_RUN.
