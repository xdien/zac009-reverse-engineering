# Q1 Focused Independent Re-Review (R4) — After Q1-11 (R3-1 evidence fix) + Q1-12 (QML arg fixes/audit/rebuild)

**Reviewer:** independent (this document)
**Date:** 2026-12-30
**Worktree / branch:** `/home/xdien/workspaces/zac-studio-worktrees/qt-qml`, `feature/qt-qml-frontend`
**Base commit reviewed:** `ce1f76d` — *fix(qt): repair QML Rename/Compare argument mismatches and audit all q1Cmd calls (Q1-12)*
**Previous reviews:** `q1-review.md` at `852264e` = **FAIL**; `q1-review-r2.md` at `4c78c84` = **FAIL** (R2-1); `q1-review-r3.md` at `e34912e` = **FAIL** (R3-1 Medium, evidence validity; R2-1 product fix probe-verified)
**Task reviewed against:** `.scratch/Q1-task.md` (§3–§10, gates §8/§9); R4 brief (focused re-review of Q1-11 + Q1-12)
**Modus:** read-only source review + independently re-run gates (host + clean bookworm rebuild) + an independent temporary falsifier mutation of `check_generation` (scratch build, restored byte-identical, `git diff` empty afterwards; see §4) + artifact extraction/run. No `/dev/hidraw*` or device was opened; no hardware interaction of any kind. The only files written by this review are this report and the Q1-13 task-board row.

Developer claims were **not** trusted: every gate below was re-run by the reviewer, generation forwarding was traced through Rust/C++/QML, every QML `q1Cmd` string and typed `backend.*` helper was re-checked against the Rust dispatcher argument parsing, the R3-1 falsifier was re-executed by the reviewer (FAIL with the branch removed, PASS restored), and the bookworm QtTest suite was rebuilt clean and re-run — where it **fails** (R4-1). That failure is why this gate is FAIL despite the product logic being correct.

---

## 1. Verdict

```
Q1 implementation: FAIL  (R3-1 is fixed in mechanism and falsifier-verified
                         by the reviewer, and all Q1-12 production fixes are
                         correct — but the claimed clean-bookworm QtTest
                         41/41 gate does not reproduce: the fresh-launch
                         slot fails deterministically on Qt 6.4.2 in the
                         measurement_demo/preset_rename legs; see R4-1.
                         This is a test-harness/evidence Medium on the
                         bookworm target, not a shipped-logic defect.)
Graph/channel integrity audit: PASS (prior verified; Q1-11/Q1-12 touch no
                         mapping/response code — re-confirmed unaffected)
GATE-Q1-OFFLINE: FAIL  (per task §8 and the brief: PASS only if no
                        unresolved Blocker/High/Medium. One new Medium,
                        R4-1, is open. It is test-only: no production-code
                        change and no AppImage rebuild is required to close
                        it — see §2/R4-1 minimal fix.)
GATE-Q1-OWNER: PENDING_OWNER  (never PASS by reviewer; owner checklist §8)
H1 real device: Q0 connection/firmware MLPH-EV1.03 owner-confirmed;
                Q1 full 15-block export PENDING_OWNER (0/15 captured)
H2 physical writes: NOT_REQUESTED
Feature parity: 16 IMPLEMENTED / 6 PARTIAL (7,11,16,17,18,24) /
                5 EVIDENCE_BLOCKED (9,25,26,27,30) / 3 NOT_IMPLEMENTED (21,28,29) = 30 rows
                (unchanged; Q1-12 row-16 wording updated, counts unchanged)
AppImage: /home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage,
          34,748,920 bytes,
          SHA-256 f72109cb0dbfe790d51424ed7fe3e6571f47c29ecdc108a798838dfe1fa81bf4
Branch & commit: feature/qt-qml-frontend @ ce1f76d (+ this re-review commit)
Tests & independent review: Rust 408 passed / 0 failed, 60 suites (reviewer re-run);
  Python 308 OK skipped=7 (reviewer re-run); QtTest 41/41 host Qt 6.10.2
  (reviewer re-run) but 40/41 clean bookworm Qt 6.4.2 rebuild (reviewer
  re-run; the fresh-launch slot fails deterministically — R4-1);
  fmt/clippy/diff-check clean; Tauri diff vs 492e9ac empty. R3-1 fix:
  VERIFIED in mechanism + reviewer falsifier (§4). Q1-12 Rename/Compare/
  DEMO-Delete fixes: VERIFIED (§4). New finding R4-1 (Medium, evidence
  validity on the bookworm target).
Known limitations: unchanged from R3 (nominal-model curves only, Fs 48 kHz
  assumed, TA raw provisional/inferred, live capture NOT_IMPLEMENTED, no
  Wayland plugin bundled, normal GPU renderer NOT_RUN) plus R4-1 below.
Next owner action: fix R4-1 test robustness (the fresh-launch child's
  run() must not lose the exact-id completion to the QML auto-follow
  supersede on Qt 6.4.2 — e.g. accept completion via the command's
  finished signal / lastCompletedRequestId >= id with the command-name
  check, or wait for !busy before issuing the next command), re-run
  QtTest host + clean bookworm until both are 41/41 repeatedly, then the
  GATE-Q1-OWNER checklist in docs/q1-gentoo-acceptance.md. No production
  change or AppImage rebuild is needed for R4-1. Keep the Q0.1.0 AppImage
  as rollback. H2 needs separate authorization.
```

### Why FAIL and not PASS

The brief is explicit: *"GATE-Q1-OFFLINE: PASS only if no unresolved Blocker/High/Medium."* The R3-1 **mechanism** fix is correct — the reviewer independently re-executed the falsifier: with the generation-0 bootstrap branch removed, the fresh-launch child asserts Rust generation 0, the Load click is refused, the draft never lands, and the parent FAILs; restored, it PASSes (§4). All three Q1-12 production defects (Rename `new_name`, reserved `"snapshot"`/`"draft"` compare with `presetCompareDoc` rendering, measurement DEMO/Delete single-command) are verified correct in source, in the bundled AppImage QML/binary, and by the new Rust + QtTest coverage. Rust 408/0, Python 308 skipped=7, host QtTest 41/41, artifact hash/GLIBC/ldd/plugins/strings, packaged Xvfb smoke, and 15+15 screenshots all verify.

The FAIL is for one reason only: **the claimed clean-bookworm QtTest gate (41/41) does not reproduce.** The reviewer rebuilt from scratch in the `q0-bookworm` container (Qt 6.4.2, fresh build dir `/tmp/q113-bookworm-build`, release bridge) and the full suite is **40 passed / 1 failed**: `q1FreshLaunchOfflineFlowsAtGenerationZero` fails deterministically (6/6 standalone runs, including on an idle machine, and via `ctest -R zac009-qt-fresh-launch`). The child correctly asserts Rust generation 0 (`ZAC_Q111_RUST_GEN0_OK gen= 0`) and the Load/CSV/import legs pass, but a later `run(...)` leg — `measurement_demo` (`test_backend.cpp:889`) or `preset_rename` (`:925`, varying by run) — times out: `lastCompletedRequestId` never equals the issued id within 15 s. That is the signature of the single-outstanding supersede race (QML auto-follow `preset_list`/`measurement_list` issued from `onQ1CommandFinished` can replace the outstanding id before the child's 20 ms poll observes it; on Qt 6.4.2 the QML handler runs before the next poll tick). No Rust error is involved — the guard marker prints and no `E_*` is asserted. The worker's Q1-11/Q1-12 reports claim bookworm 40/40 and 41/41 respectively; neither reproduces in the reviewer's clean rebuild (the Q1-12-era binary `/tmp/q112-bookworm-build` fails identically). Because §8 requires the workflow to be *verifiably* usable on the supported (bookworm/Qt 6.4.2) target and one of the two claimed QtTest gates is red, the gate cannot PASS until the harness is made robust and both suites are green repeatedly. The fix is test-only and small; the shipped logic needs no change and the artifact needs no rebuild.

Everything else verified this pass: generation ≥1 strictness unchanged (connected `E_MISSING_GENERATION`/`E_STALE_GENERATION` pinned by `q1NoStaleOverloadAfterReconnect` + Rust tests, reviewer-run PASS), reserved compare is generation-independent and read-only with explicit `E_NO_SNAPSHOT`/`E_NO_DRAFT` and traversal still `E_VALIDATION` before any path join, no simulator/draft fallback, the 14 forbidden names still `E_H2_NOT_REQUESTED` with zero-A1 recording tests passing, sessions remain `WritePolicy::ReadOnly`, Tauri tree byte-unchanged vs `492e9ac`, prior reviews untouched, and the Q1-11/Q1-12 docs carry no false PASS (all say re-review pending).

---

## 2. New finding from this re-review (severity-ranked)

### R4-1 (Medium, evidence validity on the bookworm target) — Fresh-launch QtTest fails deterministically under Qt 6.4.2; claimed bookworm 41/41 does not reproduce

- `apps/studio-qt/tests/test_backend.cpp:719` `q1FreshLaunchOfflineFlowsAtGenerationZero()` (child legs at `:889` `measurement_demo`, `:925` `preset_rename`); child `run()` helper at `:819-822` waits for exact `lastCompletedRequestId() == id` with the 20 ms `waitFor` poll (`:40-50`).
- `apps/studio-qt/src/backend.cpp:633-644` — single-outstanding: a second `q1Command`/`requestQ1State` supersedes (`m_q1OutstandingId = id`) and the superseded reply is dropped whole (`backend.cpp:739-753`: mismatched id returns without setting `m_lastCompletedRequestId`).
- `apps/studio-qt/qml/Main.qml:289-294` — on a successful `preset_import`/`preset_rename`/`preset_save`/`preset_delete` the QML finish handler immediately issues `preset_list`; on `measurement_demo`/`measurement_delete`/`measurement_import_csv` it issues `measurement_list`. Correct in production (the fix's intent), but in the child harness it races the test's exact-id poll: if the auto-follow is issued before the poll observes the mutating command's completion, `lastCompletedRequestId` jumps past `id` to the follow-up's id and `run()` times out after 15 s even though the Rust command succeeded.
- **Reviewer repro (2026-12-30, `q0-bookworm` container, Debian 12, Qt 6.4.2):** clean rebuild (`/tmp/q113-bookworm-build`, `CMAKE_BUILD_TYPE=Release`, bridge `/tmp/q1-cargo-bookworm/release/libzac009_qtbridge.a`):
  ```
  FAIL! : TestBackend::q1FreshLaunchOfflineFlowsAtGenerationZero() 'proc.exitCode() == 0' returned FALSE. (fresh child exit 1 ...)
  QINFO : ... ZAC_Q111_RUST_GEN0_OK gen= 0
  QINFO : ... Q111_LOAD_CLICK_FALLBACK err= "" ""
  FAIL! : ... 'run("...measurement_demo...")' returned FALSE.   Loc: test_backend.cpp(889)   [some runs]
  FAIL! : ... 'run("...preset_rename...")' returned FALSE.     Loc: test_backend.cpp(925)   [other runs]
  Totals: 2 passed, 1 failed   (standalone, 6/6 runs; full suite 40 passed / 1 failed; ctest -R fresh Failed)
  ```
  The Q1-12-era binary (`/tmp/q112-bookworm-build`) fails identically, so this is not a stale-build artifact. The same slot passes repeatedly on the host (Qt 6.10.2): standalone, full suite (41/41), both reviewer repro orders, and FAIL→PASS under the falsifier (§4). The failing leg varies between runs (`measurement_demo` vs `preset_rename`), which is characteristic of a scheduling race, not a deterministic Rust refusal: the child prints the gen-0 marker, the Load-click fallback carries empty error state, and no `E_*` assertion fires before the timeout.
- **Impact:** evidence validity on the bookworm (shipped-artifact) target only. No shipped-code defect is asserted by this finding (the Rust-layer gen-0 behaviour, the falsifier, and the host Qt layer all verify; the packaged AppImage smoke passes, §5). But the Q1-11 report ("QtTest (clean bookworm Qt 6.4.2): 40 passed / 0 failed") and the Q1-12 report ("41/41 clean bookworm") are **not reproducible** as claimed, and §8 requires the tests actually passing, not reported passing. A future bookworm-only fresh-path regression would be invisible behind a permanently red (or ignored) slot. Hence FAIL.
- **Minimal fix (test-only; no production change, no AppImage rebuild):** in the child harness, do not require exact-id equality for commands that trigger a QML auto-follow. Accept completion via `lastCompletedRequestId >= id` **plus** evidence the intended command ran (e.g. `lastPresetAction` containing `"<command> succeeded"`, or the paired state advancing), or wait for `!busy()` before issuing the next command and assert the error code of the *follow-up-aware* completion. The generation-0 guard (`requestQ1State` Rust `snapshot_generation == 0` before/after each flow) and the parent marker/exit/no-`FAIL!` requirements must be kept verbatim — they are what make the evidence valid. Re-run until host **and** clean bookworm are 41/41 in repeated runs (≥3 consecutive standalone fresh-slot passes on bookworm).
- **Exact file/line:** `apps/studio-qt/tests/test_backend.cpp:819-822` (`run()`), `:889`, `:925` (failing legs); race with `apps/studio-qt/qml/Main.qml:289-294` (auto-follow) and `apps/studio-qt/src/backend.cpp:634` (supersede).

No other new defects were found. In particular: the reserved-compare semantics are correct in every particular checked (§4); the QML `presetCompareDoc` error branch (`Main.qml:2510-2513`, reading `c.error.code`) is reachable because the C++ layer forwards the full error envelope JSON as `responseJson` (`backend.cpp:814-815` emits `jsonText`), so `resp.error` exists on failure — verified, not a bug; the measurement DEMO/Delete single-command fix composes correctly with the finish-handler refresh (`Main.qml:289-294`) and the `q1MeasurementDemoWorkflowAndDisabledLive` QtTest passes on both targets; and `preset_save {include_draft}` fallback-to-snapshot when no draft exists (`q1.rs:3505-3510`) is unreachable from the QML (button gated on `hasDraft`, `Main.qml:2312`) and pre-existing, not a Q1-12 regression.

### Remaining Lows carried (non-blocking)

- **L4 (note-only, by design):** destructor wait / sync GUI-thread IO in `Backend` — unchanged, bounded by transport timeout; reviewer concurs acceptable for the RC (as in R2/R3).
- **L10 residual (cosmetic):** 1280×720 label clipping ("Reset vie…", timestamp) visible in the reviewer's packaged capture and the shipped screenshots; content reachable/scrollable. Unchanged.
- **R3-L1 residual (Low, test hygiene):** the fresh-launch child drives `measurement_demo` by direct command rather than the DEMO button click (the button's former back-to-back `measurement_list` superseded it; Q1-12 removed the double-send, so the literal click is now viable but the harness still uses the equivalent direct command). Coverage of the Rust path is identical. Note-only; the Q1-12 `q1MeasurementDemoWorkflowAndDisabledLive` slot exercises the button-side flows on both targets.
- **R4-L1 (Low, test robustness, non-blocking companion to R4-1):** the connected Rename/Compare QtTest relies on the synthetic-click `clicked()` fallback in this environment (`Q112_RENAME_CLICK_FALLBACK`/`Q112_COMPARE_CLICK_FALLBACK` printed on both host and bookworm runs; `err=""`, action still `preset_list succeeded`). The fallback invokes the identical QML handler, and the test still asserts the renamed row and the compare doc/label, so coverage is equivalent; only the literal synthetic mouse dispatch is unexercised offscreen. Established pattern; note-only.
- **R4-L2 (Low, cosmetic):** benign pre-existing `QWARN ... Unable to assign [undefined] to bool` at `Main.qml:2962` (the Auto EQ "Propose (selected)" `enabled` binding reading `measurementPreview.measurement_id` while no preview exists) inside a passing test, on host; harmless but noisy. Unchanged from R3-era runs.

---

## 3. Graph / channel integrity audit — PASS (re-confirmed unaffected)

Q1-11 touches only the QtTest harness and a CTest registration; Q1-12 touches `Main.qml` handlers/labels, `cmd_preset_compare`, tests, screenshots, and docs. No mapping (`ChannelId`), decoder, response-model, or canvas code changed (diff-verified: `git diff e34912e..HEAD` lists only `test_backend.cpp`, `CMakeLists.txt`, `Main.qml`, `q1.rs` compare, `q1_service.rs`, screenshots, docs). The R2 audit (§3 of `q1-review-r2.md`: H9≡H10 PEQ+r32 by fixture data, H1/H6/H9/H10 pairwise distinct, single conversion point, frozen snapshot, empty absent traces) therefore stands. The reviewer's packaged run (fresh DISCONNECTED launch, §5) shows the honest disconnected state (no zeros masquerading as data). **Graph/channel integrity audit verdict: PASS** (unchanged).

---

## 4. Q1-11 (R3-1) and Q1-12 findings — verification

Independently traced in source at `ce1f76d`, exercised by re-run gates, and (for R3-1) by a reviewer falsifier — not taken from the worker reports.

### R3-1 (Medium) — fresh-launch QtTest evidence validity — FIXED in mechanism (falsifier-verified); bookworm execution blocked by R4-1

The rewritten slot (`test_backend.cpp:719-938`) is structurally sound:

- **Parent mode** (`:723-782`): creates a unique temp preset dir, writes a schema-valid preset file **directly** (`buildSeedPresetJsonText`, `:262-331`: `schema_version` 1, `record_kind zac009.qt-preset.v1`, `protocol_version` 1, bank03 5×288 B / bank04 10×296 B / globals 24 B with per-block and per-bank SHA-256 — exactly `validate_preset_record`'s requirements), spawns this binary as a child with `ZAC_QT_FRESH_CHILD=1` + preset dir + seed JSON in the environment (set before the child's bridge initializes; `QT_QPA_PLATFORM`/`QT_QUICK_BACKEND`/`QT_PLUGIN_PATH` forwarded), selecting **only this slot**. No `Backend` is created or connected in the parent path. The parent requires the `ZAC_Q111_RUST_GEN0_OK` marker (`:771`), normal exit (`:767-770`), exit code 0 (`:773`), and no `FAIL!` (`:778`). ✔
- **Child mode** (`:784-938`): a genuinely fresh process. Before any mutating command it calls `requestQ1State(0)` and asserts the **Rust** `snapshot_generation == 0` parsed from the Q1 state JSON (`rustGenerationFromStateJson`, `:333-339`; the field is top-level in `state_document`, `q1.rs:1242`), failing loudly otherwise (`:810-815`); it then clicks the real QML Presets **Load button** (`presetLoad_0`, with the established synthetic-click fallback at `:853-864`), asserts the draft's `source_snapshot_generation == 0` (`:870-877`), drives `measurement_demo` + `measurement_list` + `measurement_import_csv` + `preset_import` + `preset_rename` (`new_name`/`new_preset_id`) + `preset_delete`, re-asserting Rust generation 0 after every mutating flow (`assertGen0`, `:823-828`) and never connecting. ✔
- **Order independence (host, reviewer-run):** connect-slot-then-fresh (`channelSelectionSwitchesResponseAndGeneration` + fresh) PASS/PASS; Rename/Compare-then-fresh PASS/PASS; full suite PASS. The gen-0 execution is in the child process by construction. ✔
- **Reviewer falsifier (independent, host):** the reviewer temporarily removed the `snapshot_generation == 0` bootstrap branch from `check_generation` (`q1.rs:1280-1293`: absent/zero now falls through to the strict ≥1 refusal), built the mutated bridge into a scratch `CARGO_TARGET_DIR` (`/tmp/q113-falsifier-cargo`, repo file untouched permanently — restored from backup, md5 `6bda0558…2c1f` identical, `git diff` empty), relinked `zac009-qt-tests`, and ran only the fresh slot:
  ```
  QINFO : ... ZAC_Q111_RUST_GEN0_OK gen= 0
  QINFO : ... Q111_LOAD_CLICK_FALLBACK err= "" ""
  FAIL! : TestBackend::q1FreshLaunchOfflineFlowsAtGenerationZero() 'waitFor([&] { return h.backend.draftPresent(); }, 15000)' returned FALSE.  Loc: test_backend.cpp(863)
  Totals: 2 passed, 1 failed   (parent FAILs on child exit 1 at :773)
  ```
  Branch restored verbatim, bridge rebuilt, relinked → fresh slot **PASS** (3 passed, ~5.4 s). This reproduces the worker's recorded falsifier exactly (child exit 1, draft never lands) and is the FAIL the old Q1-09 test could not produce. The Q1-11 falsifier evidence is therefore **plausible and confirmed**. ✔
- **Caveat (R4-1):** on clean bookworm Qt 6.4.2 the same slot fails deterministically in a later leg (supersede race in the harness `run()` poll), so the bookworm half of the Q1-11/Q1-12 evidence does not currently hold. The mechanism is valid; the bookworm execution needs the R4-1 harness fix.

### Q1-12 defect 1 — Rename `new_name` — FIXED

`Main.qml:2392` now sends `{preset_id: pid, new_name: presetNameField.text.trim()}`; Rust `cmd_preset_rename` (`q1.rs:3780-3788`) requires `new_name` and refuses `name`-only with `E_VALIDATION` (unchanged validation). QtTest `q1PresetRenameAndCompareButtons` (`test_backend.cpp:1546-1697`, reviewer-run PASS on host + bookworm) types into the real `presetNameField`, clicks the real `presetRename_<row>` button (synthetic-click fallback logged, R4-L1), asserts `preset_rename succeeded` + empty error, and asserts the refreshed list shows the new display name under the same preset id (`:1624-1633`). The gen-0 leg of the fresh slot still drives the Rust contract directly (`:925-929`), pinning offline rename at generation 0. ✔

### Q1-12 defect 2 — reserved `"snapshot"`/`"draft"` compare — FIXED

`cmd_preset_compare` (`q1.rs:4013-4122`): both ids pass `is_safe_id` **before** any reserved/file resolution (`:4031-4033`, so traversal `../`/`a/b` stays `E_VALIDATION` — Rust test asserts both). `"snapshot"` resolves to `state.q1.snapshot` bank04+globals or `E_NO_SNAPSHOT`; `"draft"` to `state.q1.draft` bank04 with snapshot-owned globals (or empty) or `E_NO_DRAFT`; **no** simulator/draft/snapshot fallback. Generation-independent (no `check_generation` call; a stale `expected_generation` is ignored — Rust test) and read-only (`&BridgeState`, no mutation; Rust test asserts generation/dirty unchanged and zero-A1 frames). Response echoes `reference_a`/`reference_b`, `reserved_references`, `globals_note` (draft-side globals caveat is explicit and never misread as a draft-globals comparison), `snapshot_generation`; `bank04_equal`/`globals_equal`/per-channel `changed_fields` unchanged. A stored preset literally named `snapshot`/`draft` is shadowed for compare only (still reachable via get/load/export/delete/rename) — documented in `q1-02-backend-api.md:282-289`, the Rust doc comment (`q1.rs:4005-4009`), and the response. QML: both Compare buttons send `preset_id_b: "snapshot"` (`Main.qml:2402`, `:2485`; preset row button correctly gated `enabled: pid !== "" && backend.connected` at `:2398`, selected button likewise at `:2480`); `onQ1CommandFinished` now assigns `presetCompareDoc = resp` (`:274-278`, including the error envelope, whose `error.code` the label renders at `:2510-2513` — reachable because C++ forwards the full reply JSON, `backend.cpp:814`); `presetCompareLabel` renders a human summary with kinds/equality/changed fields. QtTest clicks both real buttons and asserts `reference_b == "snapshot"`, `bank04_equal`/`globals_equal` true, and visible label text (reviewer-run PASS both targets). The preset-vs-preset path is intact (Rust test). ✔ One correctness note (not a defect): when **both** sides are reserved (`snapshot` vs `draft`), `globals_note` takes the draft branch — accurate, since `globals_equal` then only reflects the snapshot side equalling itself.

### Q1-12 defect 4 — measurement DEMO/Delete double-send — FIXED, no regression

Both handlers now issue only the mutating command (`Main.qml:2625` `measurement_demo`, `:2720` `measurement_delete`); the finish handler refreshes the list after completion (`:293-294`). `q1MeasurementDemoWorkflowAndDisabledLive` PASSes on host + bookworm (reviewer-run), and the fresh-child DEMO/CSV legs pass their Rust assertions on bookworm (the R4-1 timeout is harness polling, §2, not a list-refresh failure — the child's `measurement_list` leg itself completes; the race is the exact-id observation). ✔

### Q1-12 audit table — credible (reviewer spot-check)

The reviewer enumerated **every** `root.q1Cmd(...)` call (33 sites incl. smoke-scenario `smokeIssue` calls), the `q1Cmd` wrapper (`Main.qml:157-160`, generation forwarded via `backend.q1Generation`), `refreshState`/`ensureSnapshot`, and all typed helpers (`backend.{setPeqBand,setOutput,setDelayRawProvisional,setCrossover,setRoutingLane,requestBlockedApply}` in `backend.cpp:658-730`) against the Rust dispatcher (`q1.rs:4158-4300`) and each `cmd_*` parser. All match the Q1-12 table; no remaining argument-name mismatch was found:

- `take_snapshot {}` (generation-creating) ✔ · `undo_draft`/`redo_draft {}` (C++ injection) ✔ · `revert_draft {channel}` / `{all:true}` → `cmd_revert` (`q1.rs:1840`) ✔ · `reset_draft {}` → all ✔ · `copy_channel {from_channel,to_channel,fields⊆{peq,crossover,output,routing}}` → `cmd_copy_channel` (`:1765`) ✔
- `set_peq_band {channel,band,freq_hz,gain_db,bandwidth_octaves}` → `cmd_set_peq_band` (`:1380`, all three always sent; `q`/`bypass` correctly never sent) ✔ · `set_output {channel,enabled,polarity_inverted,gain_db}` → `cmd_set_output` (`:1484`) ✔ · `set_delay_raw {channel,delay_raw,provisional:true}` → `cmd_set_delay_raw` (`:1562`) ✔ · `set_crossover_freq {channel,hpf_freq_hz,lpf_freq_hz}` → `cmd_set_crossover_freq` (`:1632`, no family/slope/toggle keys) ✔ · `set_routing_lane {channel,lane,value∈{0,100}}` → `cmd_set_routing_lane` (`:1708`) ✔
- `auto_ta_manual {channels:[{channel,distance}],distance_unit,temperature_c,reference_channel?}` → `cmd_auto_ta_manual` (`:2597`) ✔ · `auto_ta_preview_to_draft {channels:[{channel,proposed_electronic_delay_ms,delay_ms}],provisional:true}` → `cmd_auto_ta_preview` (`:3090`) ✔ · `auto_ta_acoustic {demo:true,reference_channel}` → `cmd_auto_ta_acoustic` (`:2829`, fail-closed snapshot/draft gates) ✔
- `preset_save {name}` / `{name,include_draft:true}` / smoke `{name,overwrite:true}` → `cmd_preset_save` (`:3468`; QML gates snapshot-save on `connected` `:2303` and draft-save on `hasDraft` `:2312`; offline refusal `E_NO_SNAPSHOT` by design) ✔ · `preset_list {}` ✔ · `preset_load {preset_id}` → `load_preset_into_draft` (`:3739`, offline-capable) ✔ · `preset_rename {preset_id,new_name}` ✔ (fix 1) · `preset_compare {preset_id_a,preset_id_b:"snapshot"}` ✔ (fix 2) · `preset_export {preset_id}` (`:3851`, reply consumed via `lastReply` → save dialog, `Main.qml:2462-2471`) ✔ · `preset_delete {preset_id}` (`:3743`) ✔ · `preset_import {content}` (`:3920`; optional `preset_id`/`overwrite` args correctly omitted by QML) ✔ · `export_h1 {}` ×2 ✔
- `measurement_demo {}` / `measurement_list {}` / `measurement_preview {measurement_id,max_points:256}` (`:2118`, default 256, capped 1024) / `measurement_delete {measurement_id}` (`:2187`) / `measurement_import_csv {content}` (`:2037`) ✔ · `measurement_import_wav` intentionally not GUI-bound (no QML call; service/API only, `content_base64` parser at `:2090`) ✔
- `auto_eq_propose {channel,demo|measurement_id,target_db,freq_min_hz,freq_max_hz,max_boost_db,max_cut_db,cuts_only}` → `cmd_auto_eq_propose` (`:2261`, fail-closed snapshot gate; `resolve_measurement_for_analysis` handles demo/id) ✔ · `auto_eq_preview_to_draft {channel,bands:[{frequency_hz,gain_db,bandwidth_octaves}]}` → `cmd_auto_eq_preview` (`:2463`, keys exact) ✔ · `requestBlockedApply` → `apply_to_device` → `E_H2_NOT_REQUESTED` (intentional probe) ✔
- Smoke-scenario commands (`Main.qml:172-245`: `auto_ta_manual`, `preset_save`×2, `preset_list`, `measurement_demo/list/preview`, `auto_eq_propose`) use the same shapes ✔. Commands with no QML button (`connect`/`disconnect` via C++ Q0 path, `get_state`/`get_draft`/`get_routing`/`capabilities`/`diagnostics`/`channel_response`, `preset_get`, `validate_path`/`read_file_text`/`write_file_text` via C++ helpers) match the Q1-12 "intentionally not GUI-bound" note ✔.

**Explicit statement (per brief):** R3-1 is **verified fixed in mechanism** (source + falsifier + host execution); its bookworm execution is blocked by the new R4-1 harness Medium. R2-1 (product) and R2-L1/L2/L3 remain verified (R3 §4; Q1-09/Q1-11 do not regress them — full suites re-run green except R4-1's bookworm slot). Q1-12 defects 1, 2, and 4 are **verified fixed**; the systematic audit found no remaining mismatch. Prior-session findings (Q1-06 High-1/2/3, Medium-1..6, L1–L3/L5–L10) remain verified fixed per R2/R3 — Q1-11/Q1-12 regress none of them (generation ≥1 strictness, frozen snapshot, traversal closure, validated file IO all re-checked in source and by the re-run suites). L4 remains intentionally unfixed (note-only); L10 residual clipping is cosmetic.

---

## 5. Evidence matrix — reviewer-run results (all at `ce1f76d`)

| Gate / item | Command (reviewer-run) | Result |
|---|---|---|
| Rust fmt | `cargo fmt --all -- --check` | **clean** (exit 0) |
| Rust clippy | `cargo clippy --workspace --all-targets --offline -- -D warnings` | **clean** (exit 0) |
| Rust tests | `cargo test --workspace --offline` | **408 passed / 0 failed / 0 ignored, 60 suites** (reviewer summed per-suite lines: 408 = 407 + 1 Q1-12 `preset_compare_reserved_snapshot_and_draft_refs`; zero-A1 recording tests incl. `preset_compare_reserved` pass) |
| Python reference | `PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q` | **308 ran, OK (skipped=7)** |
| QtTest (host Qt 6.10.2) | `QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software apps/studio-qt/build/zac009-qt-tests` | **41 passed / 0 failed / 0 skipped** (69.8 s; incl. fresh slot, `q1PresetRenameAndCompareButtons` with logged click fallbacks (R4-L1), `q1NoStaleOverloadAfterReconnect`; one benign pre-existing `QWARN` at `Main.qml:2962` (R4-L2)). Targeted: fresh+Rename/Compare+stale+channel 6/6 PASS; both repro orders PASS/PASS. |
| QtTest (clean bookworm rebuild) | `docker exec q0-bookworm`: fresh `/tmp/q113-bookworm-build` (Qt **6.4.2**, `CMAKE_BUILD_TYPE=Release`, bridge `/tmp/q1-cargo-bookworm/release/libzac009_qtbridge.a`), offscreen run | **40 passed / 1 failed** (62.8 s): `q1FreshLaunchOfflineFlowsAtGenerationZero` FAIL (child exit 1; `measurement_demo` `:889` or `preset_rename` `:925` timeout, varying by run). Standalone fresh slot failed **6/6** runs incl. idle-machine reruns; `ctest -R zac009-qt-fresh-launch` Failed. The Q1-12-era binary fails identically. All other 40 slots PASS incl. Rename/Compare. **This contradicts the claimed 41/41 — see R4-1.** Delivered artifact not overwritten (hash re-verified after). |
| R3-1 falsifier | reviewer mutation of `check_generation` (gen-0 branch removed) in scratch `CARGO_TARGET_DIR=/tmp/q113-falsifier-cargo` + scratch Qt build `/tmp/q113-falsifier-build`; repo file restored (md5 identical, `git diff` empty) | Mutated → fresh slot **FAIL** (child `ZAC_Q111_RUST_GEN0_OK gen= 0`, Load refused, draft never lands at `test_backend.cpp:863`, parent FAIL at `:773`). Restored → **PASS**. Confirms worker's Q1-11 falsifier evidence. |
| Tauri untouched | `git diff 492e9ac..HEAD -- apps/studio/src-tauri apps/studio/src` | **empty (0 lines, 0 files)** |
| Diff check | `git diff --check` | **clean** |
| Artifact hash/size | `sha256sum`/`stat`/`sha256sum -c` on all sidecars | Q1: **34,748,920 B, `f72109cb…1bf4` OK**. Q0 original + Q0.1.0 copy: **33,761,784 B, `83d25d65…da5f` OK** ×2. Q0 preserved untouched. |
| Package inspection | `--appimage-extract` to `/tmp/q113-extract`; `readelf -V` sweep; `ldd` with bundled path; `strings` on binary; grep of bundled QML | Max **GLIBC_2.35** over bundled ELFs (GLIBCXX max 3.4.30). `ldd`: **0 missing**. Platforms: xcb/offscreen/minimal only (no Wayland plugin — documented). QtQuick.Dialogs module present (`usr/qml/QtQuick/Dialogs/libqtquickdialogsplugin.so`). Licenses under `usr/share/licenses/zac-studio-qt/` (Qt GPL/LGPL + per-lib copyrights + NOTICE). Desktop: `Name=ZAC Studio Qt`, `GenericName=DSP Workstation (Q1 RC)`. AppRun = Q1 + Wayland/XWayland note + `--software` handling. Binary strings contain `new_name is required`, `E_NO_SNAPSHOT`/`E_NO_DRAFT` compare messages, `reserved_references`/`globals_note`, `current 0 (never-connected bootstrap)`. Bundled `Main.qml` contains `new_name: presetNameField` (1), `preset_id_b: "snapshot"` (×2), `presetCompareDoc = resp`, single-command DEMO/Delete handlers. |
| Packaged run | Xvfb (`:97`, 1280×720) + `QT_QUICK_BACKEND=software`, isolated HOME/XDG, `--appimage-extract-and-run --software`, root-window capture | **Alive after 14 s (killed by reviewer timeout), stderr only the XDG-permission warning (91 B, no QML errors)**; disconnected default correct (Source: DISCONNECTED, FW unknown, APPLY-blocked badge, H1–H10 `— · ?` chips with owner-observed Sub/Center, six tabs, "Connect to see the calculated response", PEQ-unavailable note, 502 distinct colours at 64×36 downsample — non-blank). No REAL connect attempted (device access forbidden). |
| Screenshots | `apps/studio-qt/screenshots/q1/` + `q1-packaged/` (reviewer PIL analysis of both sets) | **15 PNGs each, correct dimensions (1280×720 / 1920×1080), every file >125 KB, 412–819 distinct colours (64×36), full-range extrema — all non-blank.** Presets captures (both sets/sizes) visually inspected: updated help text ("Compare checks a preset against the current snapshot…") + populated row actions (Load/Rename/Compare/Export/Delete per row) — consistent with the Q1-12 UI change (worker-reported `compare -metric AE` deltas plausible given the pixel diffs are concentrated on the presets captures). |
| Docs accuracy | Full read of `q1-11-fresh-test-evidence.md`, `q1-12-ui-arg-fixes.md`; grep of handoff/release-report/task-board/API doc/parity for stale counts and hash; prior-reviews diff | Artifact hash/size/counts (408 / 308 skipped=7) correct and current in Q1-12-touched docs; API doc documents reserved compare refs + `new_name` accurately (`q1-02-backend-api.md:277-289`); parity row 16 PARTIAL wording accurate, counts 16/6/5/3=30; **no false PASS** (handoff/release/Q1-11/Q1-12 all say re-review pending; the handoff's implementer `Q1 implementation: PASS (offline scope…)` line is explicitly qualified "independent review still pending" and its `Q1 offline: PENDING independent review` line governs — historical supervisor-draft phrasing, not a gate claim). `q1-review.md`/`q1-review-r2.md`/`q1-review-r3.md` **untouched** (`git diff --name-only e34912e..HEAD` empty for all three). One precision defect class: the bookworm QtTest counts (40/41) claimed in Q1-11/Q1-12 docs do not reproduce (R4-1). |

**NOT_RUN by reviewer (explicit):** normal GPU/default renderer (software forced throughout), Wayland session (no plugin bundled), Gentoo desktop (owner checklist in `docs/q1-gentoo-acceptance.md` remains for the owner), real USB HID / any real-device read (device access forbidden for this review), physical acoustic performance, FUSE-mount launch (extract-and-run used instead), old-host (glibc-2.35) runtime (review host is newer; ABI verified statically via `readelf`), Tauri test-suite execution (Tauri tree byte-unchanged vs `492e9ac`), interactive preset-load/DEMO clicks in the packaged GUI (synthetic clicks do not reliably dispatch in this environment; the flows are covered at the Rust layer and by QtTest on host, and on bookworm subject to R4-1).

---

## 6. Safety regression verdict — PASS (re-verified, no new hole)

The only Q1-12 production behaviour change is `cmd_preset_compare`'s reserved-reference resolution. It is confined to a read-only diff: the function takes `&BridgeState`, performs no filesystem write, no generation check, and no hardware call; traversal is refused by `is_safe_id` before either reserved branch or any path join; offline reserved refs refuse explicitly with no simulator/draft/snapshot fallback (Rust test + source). The reviewer verified the forbidden boundary is untouched: the 14 `FORBIDDEN_COMMANDS` (`q1.rs:4124-4139`) are refused `E_H2_NOT_REQUESTED` before any other handling (`q1.rs:4290-4297`), unknown names get `E_UNKNOWN_COMMAND`, sessions remain `WritePolicy::ReadOnly`, and the zero-A1 recording tests (`forbidden_write_commands_always_refused_without_frames`, `preset_compare_reserved`, …) pass in the 408-test run. Generation ≥1 strictness — the defence-in-depth added by High-1 — is **not** weakened (falsifier + `q1NoStaleOverloadAfterReconnect` + Rust tests). No network/telemetry paths were added; no license files changed. **Safety regression verdict: PASS.** (R4-1 is an evidence defect; it opens no runtime path.)

---

## 7. Known limitations / remaining PARTIAL & NOT_IMPLEMENTED (confirmed accurate)

Unchanged from R3 §7 (reviewer concurs; none of these is the cause of this FAIL):

- **PARTIAL (6):** crossover editing (cutoff Hz only); routing draft editing (conservative `0x00`/`0x64` only); preset rename/export/import/compare (Qt-side partial — rename/export/import + preset-vs-snapshot compare now work; still no preset-vs-preset picker/three-way view); H1 full backup/export (0/15 real blocks); plan/apply/verify/restore (draft preview only); diagnostics export (bounded subset).
- **EVIDENCE_BLOCKED (5 rows):** band bypass; limiter/unknown r34–r36 controls; globals G0/G1/G2 editing; master-volume/source device effects; hardware writes & preset recall to device (single H2 gate).
- **NOT_IMPLEMENTED (3):** live capture/playback; Bluetooth control; Android build/runtime.
- Nominal-model caveats: Fs 48 kHz assumed-not-verified; BW→Q via evidence-derived octave mapping; crossover nominal Butterworth-2 magnitude only; TA raw INFERRED/provisional; SPL uncalibrated.
- Packaging caveats: no Wayland plugin; GLIBCXX floor unstated; unsigned private artifact; license set partial pending owner legal review.
- `preset_save` requires a connected snapshot (`E_NO_SNAPSHOT` offline) by design.
- **New (R4-1):** the fresh-launch QtTest fails deterministically on the bookworm/Qt 6.4.2 target (harness supersede race); host evidence is valid and falsifier-verified, bookworm evidence must be repaired (test-only) before the offline gate can pass.

---

## 8. Gates

### GATE-Q1-OFFLINE (§8): **FAIL**

§8 PASS requires: verifiable mapping/graph audit ✅ (§3 PASS) · full supported workflow usable in simulator/offline ✅ in product logic (R3-1 falsifier-verified §4; Q1-12 fixes verified) but ❌ in demonstrated evidence on the bookworm target (R4-1: fresh-launch slot red 6/6 standalone, full suite 40/41) · REAL read-only with valid provenance ✅ (§6) · all critical tests pass ❌ numerically on bookworm (408/308/41-host are green, but the claimed bookworm 41/41 does not reproduce) · **independent review finds no unresolved blocking flaw ❌** (R4-1 Medium open) · packaged AppImage launches + software-rendered functionality tested ✅ (§5; interactive packaged clicks NOT_RUN, honestly declared) · documentation and parity matrix complete ✅ except the R4-1 count-precision defect. Per the brief ("PASS only if no unresolved Blocker/High/Medium"), the single open Medium mandates FAIL. This is narrower than the R3 FAIL: the shipped logic (including the R3-1 mechanism and all Q1-12 fixes) is correct and the shipped artifact needs **no rebuild** — only the fresh-launch child's completion polling must be made robust against the QML auto-follow supersede on Qt 6.4.2, then both QtTest suites re-run green repeatedly. A focused re-check of R4-1 alone should then be able to pass this gate; no full re-audit is needed.

H1 physical export pending does **not** by itself block an offline PASS (§8) — it is not part of the FAIL rationale.

### GATE-Q1-OWNER (§9): **PENDING_OWNER**

Never PASS by reviewer. Owner checklist (unchanged from `docs/q1-gentoo-acceptance.md`, to be run after the R4-1 test repair):

1. Verify checksum (`sha256sum -c`), launch Q1 AppImage on Gentoo in normal and `--software` renderers; compare responsiveness/UI at actual screen size.
2. Simulator/offline workflow: tuning H1/H6 distinct curves, routing, TA, preset save → relaunch → load (**including load before any connect — the R2-1/R3-1 scenario**), preset Rename + Compare vs snapshot, DEMO measurement / Auto EQ proposal, undo.
3. REAL: confirm `0483:5750`, firmware `MLPH-EV1.03`, no simulator fallback; REAL draft edits change preview only.
4. H1 full 15-block read-only export + comparison; keep Q0.1.0 as rollback until owner accepts.

### H1 / H2

- **H1 real device:** Q0 connection/firmware `MLPH-EV1.03` owner-confirmed (Q0-06). Q1 full 15-block export **PENDING_OWNER (0/15 captured)** — tooling/simulator-verified only.
- **H2 physical writes:** **NOT_REQUESTED**. No hardware write, reset/power-cycle, debug attach, UART injection, flashing, or EEPROM mutation was performed or is authorized by this review.
- **Parity:** 16 IMPLEMENTED / 6 PARTIAL (7,11,16,17,18,24) / 5 EVIDENCE_BLOCKED (9,25,26,27,30) / 3 NOT_IMPLEMENTED (21,28,29) = 30 (unchanged).

### No-overclaim statement

This FAIL is an **offline-evidence** verdict only. It is not a hardware validation, not an owner acceptance, and not a merge/release authorization. No merge, release, publication, tagging, or signing may proceed until the owner completes the §9 checklist; H2 remains a separate, later authorization. Conversely, the FAIL asserts no shipped-logic defect: the R3-1 mechanism, all Q1-12 fixes, the safety boundary, and the packaged artifact all verify — the sole blocker is the bookworm fresh-launch test harness (R4-1), closable test-only without an artifact rebuild.

---

*End of Q1 re-review R4. Files written by this review: this report (`docs/architecture/q1-review-r4.md`) and the Q1-13 task-board row. No production code, tests, or other docs were modified (the temporary falsifier mutation was restored byte-identical; `git status` clean apart from this review's two files).*
