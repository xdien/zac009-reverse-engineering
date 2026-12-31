# Q1 Independent Re-Review (R2) — After Q1-07 Remediation

**Reviewer:** independent (this document)  
**Date:** 2026-12-30  
**Worktree / branch:** `/home/xdien/workspaces/zac-studio-worktrees/qt-qml`, `feature/qt-qml-frontend`  
**Base commit reviewed:** `12220ad` — *fix(qt): remediate Q1-06 review findings and rebuild Q1 AppImage (Q1-07)*  
**Previous review:** `docs/architecture/q1-review.md` at `852264e` = **FAIL** (2 High code + 1 High docs + 6 Medium + 10 Low)  
**Task reviewed against:** `.scratch/Q1-task.md` (§3–§10, gates §8/§9); re-review brief `.scratch/q1-review-r2-brief.md`  
**Modus:** read-only source review + independently re-run gates + artifact extraction/run + direct Rust probe of the fresh-state generation path. No `/dev/hidraw*` or device was opened; no hardware interaction of any kind. The only files written by this review are this report and the Q1-08 task-board row.

Developer claims were **not** trusted: every gate below was re-run by the reviewer, generation forwarding was traced through Rust/C++/QML, and the one regression the fixes introduce was reproduced with a standalone probe program against the shipped `zac009-qtbridge` crate (not just argued from source).

---

## 1. Verdict

```
Q1 implementation: FAIL  (all Q1-06 High/Medium verified fixed in mechanism, but the
                         High-1 fix introduces one new Medium regression — fresh-launch
                         offline mutating commands are all refused; see R2-1)
Graph/channel integrity audit: PASS (unchanged from Q1-06 §3; re-verified, no new defect found)
GATE-Q1-OFFLINE: FAIL  (per task §8 and the re-review brief: PASS requires no unresolved
                        Blocker/High/Medium; one new Medium is open. This is a small,
                        localized fix — see §2/R2-1)
GATE-Q1-OWNER: PENDING_OWNER  (never PASS by reviewer; owner checklist §8)
H1 real device: owner-confirmed earlier Q0 discovery/connection/firmware MLPH-EV1.03;
                Q1 full 15-block export PENDING_OWNER (0/15 captured)
H2 physical writes: NOT_REQUESTED
Feature parity: 16 IMPLEMENTED / 6 PARTIAL (7,11,16,17,18,24) /
                5 EVIDENCE_BLOCKED (9,25,26,27,30) / 3 NOT_IMPLEMENTED (21,28,29) = 30 rows
                (reviewer recount; High-3 verified fixed in all three documents)
AppImage: /home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage,
          34,744,824 bytes,
          SHA-256 d0c291289d981a14c8218b1ce29c7d0e53c59c41606f88b456a4a90aa9b5c8d9
Branch & commit: feature/qt-qml-frontend @ 12220ad (+ this re-review commit)
Tests & independent review: Rust 406 passed / 0 failed, 60 suites (reviewer re-run);
  Python 308 OK skipped=7 (reviewer re-run); QtTest 38/38 both host Qt 6.10.2 and clean
  bookworm Qt 6.4.2 container rebuild (reviewer re-run); fmt/clippy/diff-check clean;
  Tauri diff vs 492e9ac empty. Prior High-1/High-2/High-3 and Medium-1..6: all verified
  fixed in mechanism (§4). New finding R2-1 (Medium, regression from the High-1 fix);
  3 new Lows. L4 remains note-only by design.
Known limitations: unchanged from Q1-06 §7 (nominal-model curves only, Fs 48 kHz assumed,
  TA raw provisional/inferred, live capture NOT_IMPLEMENTED, no Wayland plugin bundled,
  normal GPU renderer NOT_RUN) plus R2-1 below.
Next owner action: apply the one-line-class R2-1 fix (bootstrap generation display or
  make generation-creating/offline commands accept the never-connected state explicitly),
  re-run the affected Rust + QtTests, rebuild the AppImage, then GATE-Q1-OWNER checklist
  in docs/q1-gentoo-acceptance.md. Keep the Q0.1.0 AppImage as rollback. H2 needs separate
  authorization.
```

### Why FAIL and not PASS

The re-review brief is explicit: *"GATE-Q1-OFFLINE PASS only if no unresolved Blocker/High/Medium."* Every Q1-06 finding was verified fixed (§4) — but the High-1 fix itself (mandatory `expected_generation`, zero ⇒ refuse) regressed a documented, reachable workflow: **on a fresh launch before the first successful connect, every mutating Q1 command is refused with `E_MISSING_GENERATION`**, including the offline preset load, preset import, and DEMO measurement load that the QML explicitly offers while disconnected and that `docs/architecture/q1-02-backend-api.md:267` promises ("`preset_load` (→ draft only, works offline with no session)"). The reviewer reproduced this directly against the shipped crate (§2/R2-1). That is a Medium usability/correctness regression introduced by the fix pass, so §8 cannot PASS yet. No Blocker exists, no hardware-write path exists, and the fix is small — after it lands, a focused re-check should be able to pass this gate.

Everything else in the Q1-06 FAIL rationale is resolved: generation is now forwarded and enforced end-to-end for connected sessions, the snapshot is frozen against Q0 refresh, the parity arithmetic is correct everywhere, preset-ID traversal is closed, C++ file IO is validated, absent crossovers are no longer drawn flat, the dirty-draft dialog exists and works, and the docs (task-board header/gates, studio-qt README, manual, handoff) are consistent.

---

## 2. New finding from the fix pass (severity-ranked)

Line numbers are at `12220ad`.

### R2-1 (Medium, regression from High-1 fix) — Fresh-launch offline mutating commands are all refused (`E_MISSING_GENERATION`)

- `crates/zac009-qtbridge/src/lib.rs:474` — a fresh `BridgeState` starts at `snapshot_generation: 0`; `next_generation()` (`lib.rs:536-539`) is first called on connect/disconnect/fail/export, so generation stays 0 until then.
- `crates/zac009-qtbridge/src/q1.rs:1271-1294` — `check_generation` now refuses absent **and** zero `expected_generation` for every mutating command. Correct for connected stale-detection; but generation 0 is also the legitimate never-connected state, and offline commands (`preset_load` via `q1.rs:3644-3720` "Offline-capable: loading a preset creates a draft even with no session", source_gen comment at `q1.rs:3674` "(0 if offline)", `preset_import`, `measurement_demo`, `measurement_import_csv`) are documented to work there (`q1-02-backend-api.md:267`, `q1_service.rs:1298-1306` `presets_full_lifecycle_with_restart` offline-load step, QML `Main.qml:2376` "offline ok, never hardware", `Main.qml:2576` preset import button always enabled, `Main.qml:2599` DEMO button always enabled).
- `apps/studio-qt/src/backend.cpp:610-645` — `q1Command` only injects `expected_generation` when the caller's generation is nonzero; `m_q1Generation` starts at 0 (`backend.h:279`) and nothing fetches state at startup (`Main.qml` `Component.onCompleted` only sets the smoke view; `refreshState()` is only called from the Refresh button, `Main.qml:363`). So on a fresh launch every QML mutating call reaches Rust generation-less and is refused.
- Why the test suite didn't catch it: the Rust test helper `cmd()` (`q1_service.rs:176-188`) injects the *current* generation (0 on a fresh state would also fail — but the offline-load test first calls `connect_snapshot` + `disconnect`, and `disconnect()` bumps the generation via `next_generation()` to ≥1, after which the injected value passes). The QtTests all connect before mutating. No test exercises the true fresh-launch (never-connected, generation 0) mutating path.

**Repro (reviewer probe, standalone program against the shipped crate, run 2026-12-30):**

```
fresh snapshot_generation=0
preset_load absent-gen: ok=false code=E_MISSING_GENERATION
preset_load zero-gen:   ok=false code=E_MISSING_GENERATION
measurement_demo absent-gen: ok=false code=E_MISSING_GENERATION
after disconnect snapshot_generation=1
preset_load absent-gen after disconnect: ok=false code=E_MISSING_GENERATION
preset_load correct-gen after disconnect: code=E_PRESET_NOT_FOUND  (guard passed)
```

**Impact:** bounded and draft-only (no safety impact; connected-session stale protection — the actual High-1 defect — works correctly). But a user who launches the app and goes straight to Presets → Load, Import JSON, or Measurement → Load DEMO gets a refusal with no recovery short of connecting a device/simulator once. This contradicts the documented offline workflow (task §4 "Offline and simulator should be genuinely interactive", §8 "full supported Q1 workflow is usable in simulator/offline").

**Minimal fix (either is sufficient):** (a) bootstrap: fetch `get_state` at Backend construction / QML completion and publish generation 0's successor — i.e. have the app call `disconnect()` (or an explicit `bootstrap`) once at startup so `snapshot_generation ≥ 1` and the C++ injector has a real value to send; or (b) Rust: in `check_generation`, treat `snapshot_generation == 0 && expected_generation absent/0` as the explicit never-connected generation (accept, since there is no draft to protect yet — `require_draft` still gates shape), while keeping zero-refusal whenever a real generation exists. Add a regression test that drives `preset_load`/`measurement_demo`/`preset_import` on a **fresh** `BridgeState` through the production-shaped helper (no pre-connect+disconnect).

### R2-L1 (Low) — Close-confirm path relies on `Qt.quit()` bypassing `onClosing`

`Main.qml:3225-3234` (dialog `onAccepted`, `"close"` branch) calls `Qt.quit()`; `Main.qml:3243-3249` `onClosing` refuses the close whenever `dirtyCount > 0`. `Qt.quit()` exits the event loop without re-posting a window close, so no loop occurs in practice (verified by reasoning + the disconnect variant is QtTest-covered at `test_backend.cpp:1754`). But if a future change clears dirty state differently or `Qt.quit()` semantics are replaced by `root.close()`, the dialog would reopen forever. Note only; a one-line guard (`pendingDiscardAction` check inside `onClosing`) would harden it. Not blocking.

### R2-L2 (Low) — `disconnect` command comment overclaims

`q1.rs:4087-4104`: the comment says a stale nonzero expectation "is reported but never blocks closing the session", but the code returns `Err(E_STALE_GENERATION)` — i.e. it *does* block the Rust-level disconnect (the C++ `requestDisconnect()` path bypasses the Q1 command entirely and calls the Q0 disconnect on the worker, so the user-visible disconnect still works; only a direct Q1-bridge `disconnect` caller with a stale generation is refused). Behaviour is safe either way; the comment should say "refused at this layer; the UI disconnect path does not use this command". Doc-only.

### R2-L3 (Low) — Handoff gate lines still carry Q1-05 counts

`docs/q1-handoff-report.md:19-21` still says "Rust 400, QtTest 34" inside the (accurate) "PENDING independent review" sentence, while `:52` correctly says 406. Stale numbers in a pending-review note; update during the R2-1 fix pass. (Not a false PASS claim — the sentence explicitly disclaims a reviewer verdict.)

No other new defects were found in the fix pass. In particular: the generation guard does not break any *connected* legitimate command (all 24 mutating commands pass with the correct generation — Rust `missing_and_zero_generation_refused_for_every_mutating_command` + full 406-test run; all 38 QtTests pass on both toolchains); the discard dialog does not block reconnect (Cancel keeps the session — QtTest-verified for disconnect; the mode-switch branch sets `backend.selectedMode` only after Accept, `Main.qml:3229-3232`, and `setSelectedMode` in C++ invalidates outstanding Q1 request ids before disconnecting, `backend.cpp:193-211`); C++ file IO is not bypassable via the exposed invokables (see §4/Medium-2 — absolute path, safe name, real non-symlink parent, regular non-symlink target, 2 MiB cap, on both read and write; the Rust `read_file_text`/`write_file_text`/`validate_path` commands enforce the same policy server-side); response tests pass (406/0 includes `absent_crossover_traces_are_empty_not_flat` and `peq_decode_failed_error_is_explicit`).

---

## 3. Graph / channel integrity audit — PASS (re-confirmed)

The Q1-06 audit (§3 of `q1-review.md`) was re-checked against `12220ad`: the fixture derivation (H9≡H10 PEQ+r32 by data, H1/H6/H9/H10 pairwise distinct, single `ChannelId` conversion point, verified 15-block list, no invented H9 cutoff) is untouched by Q1-07, and the two presentation defects on top of the correct model are now fixed (Medium-3 empty traces + presence-gated strokes/toggles; Low-L1 explicit unavailable on PEQ decode failure — §4). The packaged tuning screenshots confirm the semantics visually: legend "thick channel-colour = combined (draft) · blue = PEQ · green = HPF · purple = LPF · grey dashed = snapshot", caption "NOMINAL MODEL (Rust) — NOT MEASURED · Fs 48 kHz ASSUMED (not verified) · excl: 5 component(s)", HPF@20 Hz / LPF@16 kHz markers inside the plot, H6 screenshot showing the genuinely distinct HPF@1000 Hz response. **Graph/channel integrity audit verdict: PASS** (same as Q1-06; R2-1 does not affect snapshot→graph derivation).

---

## 4. Q1-06 findings — verification that each is actually fixed

Independently traced in source at `12220ad` (not taken from `q1-07-remediation.md`):

### High-1 — generation guard on the production path — FIXED for connected sessions (with R2-1 regression above)

- Rust: `check_generation` (`q1.rs:1271-1294`) is now mandatory — absent ⇒ `E_MISSING_GENERATION`, zero ⇒ `E_MISSING_GENERATION`, mismatch ⇒ `E_STALE_GENERATION`. Reviewer enumerated all 23 call sites: `mutate_channel` helper (`q1.rs:1325`, covering set_peq_band/set_output/set_delay_raw/set_crossover_freq/set_routing_lane), copy_channel (`:1360`), revert (`:1464`, also reached by reset_draft `:1866-1872`), undo/redo (`:1542`), measurement_import_csv/demo (`:1612` via `cmd_measurement_import_csv`), measurement_import_wav (`:1688`), measurement_delete (`:1745`), auto_eq_propose (`:1820`), auto_eq_preview (`:1875`), auto_ta_manual (`:2021`), auto_ta_acoustic (`:2050`), auto_ta_preview (`:2167`), preset_save (`:2241`), preset_load (`:2443` via `load_preset_into_draft`), preset_delete (`:2577`), preset_rename (`:2809`), preset_import (`:3070`), plus `patch`-shared paths. The test-side `MUTATING_COMMANDS` list (`q1_service.rs:144-169`, 24 names incl. reset_draft) matches the dispatcher arms (`q1.rs:4107-4166`). Documented exceptions are correct: `take_snapshot` is generation-creating (absent/zero = fresh snapshot; nonzero mismatch refused, `q1.rs:4270-4288`); `disconnect` refuses only a nonzero mismatch at the Q1 layer (R2-L2 comment aside); `export_h1` is read-only and bumps the generation itself. Read-only commands (`get_state`, `get_draft`, `get_routing`, `get_capabilities`, `preset_list/get/export/compare`, `measurement_list/preview`, `diagnostics`, `channel_response`, `validate_path/read_file_text/write_file_text`) never call the guard — verified in `missing_and_zero_generation_refused_for_every_mutating_command` (`q1_service.rs:1704-1744`, all 24 × absent/zero/stale + reads pass + draft untouched) and the reviewer's full 406-test run.
- C++: `Backend::q1Command` (`backend.cpp:610-645`) injects `expected_generation` into the JSON args whenever the caller supplies a nonzero generation; all five typed helpers (`setPeqBand` `:665`, `setOutput` `:679`, `setDelayRawProvisional` `:692`, `setCrossover` `:704`, `setRoutingLane` `:716`) pass their `expectedGeneration` through to `q1Command`; QML `q1Cmd()` (`Main.qml:157-160`) passes `backend.q1Generation` on every call and every editor call site does the same. `onQ1WorkerResult` (`backend.cpp:736-820`) now returns `bool`: id mismatch ⇒ drop whole (`return false`); generation mismatch ⇒ completes/reports (so a Rust `E_STALE_GENERATION` is visible) but publishes nothing in either the direct (`:805-811`) or paired-state (`:139-150`, gated on `accepted`) path, and a would-be-success stale reply is rewritten to `E_STALE_GENERATION`. `publishQ1State` single guard (`backend.cpp:826-833`): `gen < m_q1Generation ⇒ drop`, including gen-0 once state is showing — the Low-L2 duplicate/gen-0 defect is gone.
- QtTest: `q1NoStaleOverloadAfterReconnect` (`test_backend.cpp:764-793`) now **requires** `E_STALE_GENERATION`, dirty stays 0, stale gain never lands, and zero-generation ⇒ `E_MISSING_GENERATION`. The old "either outcome" acceptance is deleted.
- Stress reasoning (reviewer): *reconnect while queued edit* — `requestConnect`/`setSelectedMode`/`requestDisconnect` all bump the request sequence and zero the outstanding id before dispatching (`backend.cpp:193-211, 290-310`), so a queued stale edit's reply is id-dropped even before Rust sees it; if it does reach Rust it carries the old generation and is refused stale. *Stale response after reconnect* — same id invalidation plus `publishQ1State`'s gen guard; a late reply cannot repaint. *Rapid edits* — each new `q1Command` supersedes the outstanding id; intermediate replies are dropped, only the last publishes, and every edit is generation-checked in Rust. No deadlock: the stale path still emits `q1CommandFinished`/`requestCompleted` (`backend.cpp:814-819`).
- **Residual:** R2-1 (fresh-launch generation-0). The connected-session invariant High-1 demanded is fully enforced; the regression is the never-connected corner.

### High-2 — snapshot frozen against Q0 refresh — FIXED

`sync_from_channels` (`q1.rs:687-698`) no longer touches the snapshot: the `snap.bank04 = raws.to_vec()` mutation is deleted; the function only adopts the `preset_dir` override and documents the frozen-snapshot semantics (`q1.rs:672-686`). The Q0 refresh call site (`lib.rs:609-634`, `snapshot_json_inner`) still runs on `snapshot()`/`diagnostics()`/`channel_response`, but can no longer rewrite Q1 snapshot bytes; the only snapshot writers remaining are `take_snapshot` (explicit, bumps generation — `q1.rs:4270+`), connect/disconnect/fail session clearing, and H1 export generation bumps. Regression test `q0_refresh_never_mutates_q1_snapshot_or_draft` (`q1_service.rs:1747-1822`) mutates the live simulator device behind the bridge, then drives all three Q0 refresh paths and asserts snapshot hash, generation, draft hash, dirty count, and source generation all unchanged — passes in the reviewer's run. Draft/dirty/generation are unaffected by refresh, as required.

### High-3 (docs) — parity counts — FIXED

Reviewer recounted rows 1–30 of `q1-04-parity.md` programmatically: **16 IMPLEMENTED** (1–6, 8, 10, 12–15, 19, 20, 22, 23 — including the qualified variants on rows 2/5/13/15) / **6 PARTIAL** (7, 11, 16, 17, 18, 24) / **5 EVIDENCE_BLOCKED** (9, 25, 26, 27, 30) / **3 NOT_IMPLEMENTED** (21, 28, 29) = 30. All three documents now state exactly this with the row derivation: `q1-04-parity.md:75-77`, `docs/q1-handoff-report.md:28` (plus follow-on text), `task-board.md:128` (Q1-04 row). No other summary in the Q1 docs repeats the old 20/5/8/3 figures (grep-verified; the only remaining occurrences are historical, inside `q1-review.md` and the Q1-06 task-board row describing the defect).

### Medium-1 — `preset_compare` ID validation — FIXED

The dead unvalidated closure is deleted; the live `load_raw` (`q1.rs:3982-4010`) calls `is_safe_id` on both ids before any path join. Reviewer verified every preset command validates: get (`:3605+`), load (`:3644+`), delete (`:3723+`), export (`:3829+`), rename (`:3760+`, both old and new ids), import (`:3900+`, target id), save (generated/validated id). Traversal regression test `preset_id_traversal_refused_everywhere` (`q1_service.rs:1824-1895`) covers `../`, `..\..\`, absolute, `a/b`, space, dot-name, empty, and NUL ids across compare(both positions)/get/load/delete/export/rename(both)/import, and asserts the victim preset is untouched. Passes in the reviewer's run.

### Medium-2 — C++ file IO path validation — FIXED

`saveTextToFile`/`readTextFile` (`backend.cpp:391-465`) now enforce the Rust `validate_export_path` policy (`q1.rs:522-553`) equivalently in C++: absolute path required; write side additionally requires a safe file name (`[A-Za-z0-9._-]`, no leading dot, no `..`); parent must be an existing real (non-symlink) directory; existing target must be a regular non-symlink file (writes: regular-or-absent); 2 MiB cap both ways. Rust adds `validate_path`/`read_file_text`/`write_file_text` commands (`q1.rs:402-520`, dispatcher `:4167-4169`) with the same policy plus atomic no-clobber-unless-`overwrite` writes. Tests: Rust `validated_file_io_commands_enforce_path_policy` (`q1_service.rs:1897+` — relative/dir/symlink/hidden/missing-parent refused, overwrite flag honoured), QtTest `q1ValidatedFileIo` + `q1RustValidatedFileCommands` (`test_backend.cpp:1642-1702`). Reviewer specifically checked for bypasses: QML passes only FileDialog-chosen paths (4 call sites, `Main.qml:2549,2560,2571,3039,3210`), but the invokables themselves now refuse unsafe paths regardless of caller, and imported content is still fully schema-validated by the Rust import commands. Residual TOCTOU (check-then-open symlink swap between validation and open) is the same class the Rust store already accepts for user-chosen dialog paths; not a Medium.

### Medium-3 — absent HPF/LPF flat traces — FIXED

Analysis `response.rs:295-310`: absent cutoff ⇒ **empty** trace array (combined sums present components only, partial status + explicit excluded-component entries). Bridge `response_json` emits the empty arrays verbatim (`response.rs:129-134` shape unchanged, values now length-0). QML strokes HPF/LPF only when `hpf_present`/`lpf_present === true` and the array has >1 point (`Main.qml:1563-1567`), disables the toggles with a reason tooltip when absent (`Main.qml:892-915`), and the caption names the unavailable traces (`Main.qml:930-934`). Tests: Rust `absent_crossover_traces_are_empty_not_flat` (both-absent and HPF-only cases, `analysis/response.rs:772-799`), QtTest `q1ZoomLabelsAndAbsentTraceToggles` toggle/flag agreement (`test_backend.cpp:1704-1752`). Other traces (combined snapshot-vs-draft, PEQ points) are untouched and still length-checked by the canvas code.

### Medium-4 — dirty-draft discard warning — FIXED (implemented, not just re-documented)

`discardDirtyDialog` (`Main.qml:3218-3241`, objectName `discardDirtyDialog`) guards all three exits: Disconnect button via `guardedDisconnect()` (`Main.qml:99-106`, wired at `:353`), source/combo switch via `guardedModeSwitch()` (`Main.qml:107-115`, wired at `:343`), and window close via `onClosing` (`Main.qml:3243-3249`, refuses close + opens dialog). Cancel clears the pending action and keeps session+draft; Accept performs exactly the deferred action (disconnect / `selectedMode` switch / quit) and never writes hardware. The manual now describes the implemented behaviour accurately (`docs/q1-user-manual.md:133-138`). QtTest `q1DirtyDraftConfirmOnDisconnect` (`test_backend.cpp:1754-1798`) drives the real flow: dialog opens, session still connected; reject keeps draft; accept disconnects. Mode-switch and close branches are not separately QtTest-driven (same dialog mechanism; R2-L1 notes the close/quit detail). Verified live in the reviewer's packaged-screenshot inspection (dialog code present in the bundled QML — §5).

### Medium-5 — task-board header/gates — FIXED

`task-board.md:1-7` now reads Updated 2026-12-30 / branch `feature/qt-qml-frontend`; the Hardware gates section (`task-board.md:138+`) states H1 = Q0 owner-confirmed connection/firmware (Q0-06) + Q1 15-block export `PENDING_OWNER` (0/15), H2 `NOT_REQUESTED`; the stale Q0-04 "PENDING_OWNER" is marked historical beside the intact Q0-06 PASS row (`:118`). Q1-07 row added (`:132`).

### Medium-6 — studio-qt README Q1 section — FIXED

`apps/studio-qt/README.md:200-218` now has a "Q1 release candidate (Q1-05, remediated Q1-07)" section (artifact, `dist-q1` bookworm build command, six workspaces, Q1 doc links, Wayland/XWayland note, Q0 rollback warning); the stale "Q1 — not implemented" nav text is gone (`:169-176` describes the shipped workspaces + Q1-07 behaviours). Root `README.md` body updated (crates, Q0/Q1 state) in the same commit.

### Lows verification

| # | Verdict | Evidence |
|---|---|---|
| L1 PEQ decode failure flat | **FIXED** | `response.rs:55-59` (bridge): decode error ⇒ `ResponseError::PeqDecodeFailed`; JSON emits `model_status:"unavailable"` + empty traces + explicit excluded note (`response.rs:144-154`); analysis test `peq_decode_failed_error_is_explicit` (`response.rs:801+`). Draft-response unavailable branch in dispatcher likewise. |
| L2 folded publish guard | **FIXED** | Single `gen < m_q1Generation ⇒ drop` incl. gen-0 (`backend.cpp:826-833`). Covered by `q1AsyncBridgeRequestIdsAndGeneration` + stale-reply QtTests. |
| L3 duplicate headers | **FIXED** | `crates/zac009-qtbridge/src/zac_q0_bridge.h` + `src/zac_q1_bridge.h` deleted (git confirms); canonical crate-root headers remain; host + bookworm builds compile/link (reviewer's runs). |
| L4 destructor wait / sync GUI-thread IO | **NOT FIXED (note-only, allowed)** | Unchanged by design; bounded by transport timeout; reviewer concurs acceptable for the RC. |
| L5 q1-01 "both copies identical" | **FIXED** | Sentence corrected (`q1-01-audit-response.md`, divergence + removal noted). |
| L6 toolchain pin honesty | **FIXED** | `rust-toolchain.toml` comment states `channel="stable"` intentionally unpinned; image digest + cargo/rustc/Qt versions recorded in `q1-07-remediation.md` and `q1-05-release-report.md`; behavioral-not-byte-identical reproducibility stated. Reviewer container confirmed cargo 1.101.0 / Qt 6.4.2 (see §5 note on rustc). |
| L7 screenshot coverage overstatement | **FIXED** | `q1-05-release-report.md` qualified: disconnected/mock-real/tuning-h6 at 1280×720 only. Reviewer `ls`/`file` confirms 15 files per dir with exactly that distribution. |
| L8 q1-03-ui SpinBox/count provenance | **FIXED** | §6 historical note (StepField since Q1-03b) + QtTest delta provenance corrected (Q0 review 10 → 12 at Q1-02 start). |
| L9 zoom glyphs | **FIXED** | `Main.qml:953-958`: `zoomInButton` "Zoom +" / "Zoom frequency axis in" (increases `freqZoom`); `zoomOutButton` "Zoom −" / out. QtTest asserts glyphs, accessible names, and `freqZoom` direction (`test_backend.cpp:1716-1735`). Visible correct in packaged screenshots. |
| L10 AppRun comment / Wayland / clipping | **FIXED (comment/docs); clipping residual cosmetic** | Extracted AppRun header now Q1 filename + "no Wayland plugin — XWayland" note (reviewer-read in extracted bundle). Residual 1280×720 clipping ("Reset vie…" button label, timestamp) is visible in the packaged tuning screenshot and remains reachable/scrollable — cosmetic Low, not carried as a gate item. |

**Explicit statement (per brief §8):** prior High-1, High-2, High-3 and Medium-1..Medium-6 resolutions are **verified** in source, tests, and (where applicable) the artifact — with the single regression R2-1 introduced by the High-1 fix itself, which is why the gate is FAIL rather than PASS. L4 remains intentionally unfixed (note-only); L10's residual clipping is cosmetic.

---

## 5. Evidence matrix — reviewer-run results (all at `12220ad`)

| Gate / item | Command (reviewer-run) | Result |
|---|---|---|
| Rust fmt | `cargo fmt --all -- --check` | **clean** (exit 0) |
| Rust clippy | `cargo clippy --workspace --all-targets --offline -- -D warnings` | **clean** (exit 0, no warnings) |
| Rust tests | `cargo test --workspace --offline` | **406 passed / 0 failed / 0 ignored, 60 suites** (reviewer summed per-suite lines; matches the claimed 406 = 400 + 6 new regression tests) |
| Python reference | `PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q` | **308 ran, OK (skipped=7)**; `--check` generated-outputs sub-check OK |
| QtTest (host Qt 6.10.2) | `QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software apps/studio-qt/build/zac009-qt-tests` | **38 passed / 0 failed / 0 skipped** (41.2 s; one benign pre-existing `QWARN` undefined→bool at `Main.qml:2933` inside a passing test) |
| QtTest (clean bookworm rebuild) | `docker exec q0-bookworm … bash apps/studio-qt/scripts/build.sh /tmp/q1-r2-build` then offscreen run | **38 passed / 0 failed** (41.9 s). Container: Debian 12, Qt **6.4.2**, cargo **1.101.0** (rustc in this container now reports 1.101.0 vs the 1.88.0 recorded at build time — toolchain drift inside the shared container; behaviour reproduced, bytes not claimed identical). Delivered artifact **not** overwritten (hash re-verified after). |
| R2-1 probe | standalone `/tmp/q1r2-probe` program vs shipped `zac009-qtbridge` (fresh `BridgeState`, production-shaped calls) | `preset_load`/`measurement_demo` absent+zero gen ⇒ `E_MISSING_GENERATION` at generation 0; correct-gen after disconnect ⇒ guard passes (`E_PRESET_NOT_FOUND`). Reproduces R2-1 exactly. |
| Tauri untouched | `git diff 492e9ac..HEAD -- apps/studio/src-tauri apps/studio/src` | **empty (0 lines)** |
| Diff check | `git diff --check` | **clean** |
| Artifact hash/size | `sha256sum`/`stat`/`sha256sum -c` on all sidecars; `cmp` delivered vs `apps/studio-qt/dist-q1/` copy | Q1: **34,744,824 B, `d0c29128…c8d9` OK**, byte-identical to the dist-q1 build copy. Q0 original + Q0.1.0 copy: **33,761,784 B, `83d25d65…da5f` OK** ×2. Q0 preserved untouched. |
| Package inspection | `--appimage-extract` to `/tmp/q1r2-extract`; `readelf -V` sweep; `ldd` with bundled path; strings/grep of binary + bundled QML | Max **GLIBC_2.35** over all bundled ELFs (app binary + Qt libs; claim confirmed). `ldd`: **0 missing** (host glibc/loader/libstdc++/GL/X11/fontconfig by AppImage design; no host-Qt leak). Platforms: xcb/offscreen/minimal only (no Wayland plugin — L10 documented). QML modules include **QtQuick.Dialogs** (`usr/qml/QtQuick/Dialogs/`, `libqtquickdialogsplugin.so`). Licenses present under `usr/share/licenses/zac-studio-qt/` (Qt GPL/LGPL + per-lib copyrights + NOTICE). Desktop: `Name=ZAC Studio Qt`, `GenericName=DSP Workstation (Q1 RC)`. AppRun header = Q1 + Wayland/XWayland note. Binary strings contain `E_MISSING_GENERATION`/`E_STALE_GENERATION`; bundled `Main.qml` contains `discardDirtyDialog` + corrected `Zoom +`/`zoomInButton`. |
| Packaged run | Xvfb (`:99`, 1920×1080) + `QT_QUICK_BACKEND=software`, isolated HOME/XDG, `--appimage-extract-and-run --software`, root-window capture | **Alive ≥12 s, empty stderr, no QML errors**; disconnected default correct (Source: DISCONNECTED, FW unknown, APPLY-blocked badge, H1–H10 chips with owner-observed Sub/Center, six tabs, Zoom +/−, "Connect to see the calculated response", PEQ-unavailable note). No REAL connect attempted (device access forbidden). |
| Screenshots | `apps/studio-qt/screenshots/q1/` + `q1-packaged/` (reviewer `file`/`md5sum` + visual inspection of tuning, tuning-h6, measurement, presets, TA, disconnected, real-mock) | **15 PNGs each, correct dimensions (1280×720 / 1920×1080), all >118 KB, all MD5-distinct within each set, no blank files.** Tuning: SIMULATOR banner, legend + nominal-model caption + Fs-assumed note, HPF/LPF markers, corrected Zoom +/− (Reset-view label clipped at 1280 — L10 cosmetic). H6: distinct HPF@1000 Hz curve. Measurement: "Cuts" control + status/proposal table, MEASURED vs estimated-after legend, DEMO labelled. Presets: two populated rows (draft + snapshot) with Load/Rename/Compare/Export/Delete, Restore visibly blocked. TA: distances + delay(ms) populated, wrapped text. Real-mock: purple "REAL MODE — FIXTURE DEMO, NOT HARDWARE" banner above the SIMULATOR banner — labelled, never masquerading. Disconnected: DISCONNECTED + unknown states, no zeros. |
| Docs/parity honesty | Full read of q1-07-remediation, q1-04-parity recount, handoff, task-board, manual, READMEs; grep for stale counts | Parity 16/6/5/3=30 correct in all three docs; task-board header/gates fixed; studio-qt README Q1 section present; manual dialog claim now implemented. Remaining nits: R2-L2 (disconnect comment), R2-L3 (handoff Q1-05 counts in pending-review sentence). No false PASS anywhere (handoff explicitly says re-review pending; this R2 report is that re-review). |

**NOT_RUN by reviewer (explicit):** normal GPU/default renderer (software forced throughout), Wayland session (no plugin bundled), Gentoo desktop (owner checklist in `docs/q1-gentoo-acceptance.md` remains for the owner), real USB HID / any real-device read (device access forbidden for this review), physical acoustic performance, FUSE-mount launch (extract-and-run used instead), old-host (glibc-2.35) runtime (review host is newer; ABI verified statically via `readelf`), Tauri test-suite execution (Tauri tree byte-unchanged vs `492e9ac`), fresh-launch *interactive* preset-load click-through in the packaged GUI (R2-1 proven at the Rust layer via probe + source trace; the QML path that feeds it was traced, not clicked).

---

## 6. Safety regression verdict — PASS (unchanged, re-verified)

Q1-07 touched no safety boundary, and the reviewer re-traced the dispatcher: no write/apply/flash export exists in the C ABI; the 14 physical-commit names are still refused with `E_H2_NOT_REQUESTED` and everything else unknown with `E_UNKNOWN_COMMAND` (`q1.rs:4054-4068` region); sessions remain `WritePolicy::ReadOnly` in core; REAL connect remains firmware-gated with no simulator fallback; the new file-IO commands write only validated local text files (atomic, no-clobber) and never touch a device. The zero-A1 recording tests (`forbidden_write_commands_always_refused_without_frames`, mock-real draft-preview assertions, export/response query-only) all pass in the reviewer's 406-test run. The generation strengthening (High-1) is defence-in-depth on top of an already-safe boundary: even a hypothetical stale-action bug can only edit a local draft, never hardware. **Safety regression verdict: PASS.** (R2-1 is a usability refusal — the fail-closed direction — not a safety hole.)

---

## 7. Known limitations / remaining PARTIAL & NOT_IMPLEMENTED (confirmed accurate)

Unchanged from Q1-06 §7 (reviewer concurs the limitations are honestly documented and are not the cause of this FAIL):

- **PARTIAL (6):** crossover editing (cutoff Hz only); routing draft editing (conservative `0x00`/`0x64` only); preset rename/export/import/compare (Qt-side partial); H1 full backup/export (0/15 real blocks); plan/apply/verify/restore (draft preview only); diagnostics export (bounded subset).
- **EVIDENCE_BLOCKED (5 rows):** band bypass; limiter/unknown r34–r36 controls; globals G0/G1/G2 editing; master-volume/source device effects; hardware writes & preset recall to device (single H2 gate).
- **NOT_IMPLEMENTED (3):** live capture/playback; Bluetooth control; Android build/runtime.
- Nominal-model caveats: Fs 48 kHz assumed-not-verified; BW→Q via evidence-derived octave mapping; crossover nominal Butterworth-2 magnitude only; TA raw INFERRED/provisional; SPL uncalibrated.
- Packaging caveats: no Wayland plugin; GLIBCXX floor unstated; unsigned private artifact; license set partial pending owner legal review.
- **New (R2-1):** fresh-launch offline mutating commands (preset load/import, DEMO measurement) are refused until the first connect/disconnect cycle — fix described in §2.
- **Cosmetic:** 1280×720 label clipping (Reset-view, timestamp) — L10 residual; content reachable/scrollable.

---

## 8. Gates

### GATE-Q1-OFFLINE (§8): **FAIL**

§8 PASS requires: verifiable mapping/graph audit ✅ (§3 PASS) · full supported workflow usable in simulator/offline ❌ (R2-1: the offline preset/measurement entry points are refused on a fresh launch) · REAL read-only with valid provenance ✅ (§6) · all critical tests pass ✅ (406/308/38, reviewer-run — but note no existing test covers the fresh-launch path R2-1 breaks) · **independent review finds no unresolved blocking flaw ❌** (R2-1 Medium open) · packaged AppImage launches + software-rendered functionality tested ✅ (§5) · documentation and parity matrix complete ✅ (High-3/Medium-5/Medium-6 verified; R2-L2/R2-L3 are Low nits). Per the brief ("PASS only if no unresolved Blocker/High/Medium"), the single open Medium mandates FAIL. This is the narrowest possible FAIL: one regression, one localized fix (bootstrap the display generation, or accept the never-connected generation explicitly in the guard), one new regression test on a truly fresh state, one AppImage rebuild. No re-architecture and no repeat of the full audit should be needed; a focused re-check of R2-1 + the affected test suites suffices.

H1 physical export pending does **not** by itself block an offline PASS (§8) — it is not part of the FAIL rationale.

### GATE-Q1-OWNER (§9): **PENDING_OWNER**

Never PASS by reviewer. Owner checklist (unchanged from `docs/q1-gentoo-acceptance.md`, to be run on Gentoo after the R2-1 fix + rebuild):

1. Verify checksum (`sha256sum -c`), launch Q1 AppImage on Gentoo in normal and `--software` renderers; compare responsiveness/UI at actual screen size.
2. Simulator/offline workflow: tuning H1/H6 distinct curves, routing, TA, preset save → relaunch → load (**including load before any connect — the R2-1 scenario**), DEMO measurement / Auto EQ proposal, undo.
3. REAL: confirm `0483:5750`, firmware `MLPH-EV1.03`, no simulator fallback; REAL draft edits change preview only.
4. If authorized: full read-only H1 export (15 blocks); compare raw/decoded/GUI for H9, H10, and one main channel. No configuration write.
5. Error/unplug handling; dirty-draft dialog on disconnect/close; keep Q0.1.0 AppImage available as rollback.
6. Owner records Q1 PASS/FAIL. H2 requires a later separate authorization. No merge, publish, tag, or signing in Q1.

### H1 / H2 status

- **H1 real device:** Q0 discovery/connection/firmware `MLPH-EV1.03` owner-confirmed on Gentoo (Q0-06). The Q1 full 15-block export has **not** been executed on hardware: status **PENDING_OWNER**, outstanding = the authorized 15-block read-only export + raw/decoded/GUI comparison for H9/H10/one main channel (`docs/q1-h1-export-guide.md`). Simulator-verified tooling must not be read as H1 completion.
- **H2 physical writes: NOT_REQUESTED.** Rust-refused (`E_H2_NOT_REQUESTED`), zero write frames in all recording tests (reviewer-verified, §6).

---

## 9. Review method & independence notes

All gates were reviewer-executed at `12220ad`: full Rust fmt/clippy/test (406/0, 60 suites), Python (308, skipped=7), QtTest on host Qt 6.10.2 (38/38) and on a fresh clean bookworm rebuild in the `q0-bookworm` container (38/38, Qt 6.4.2 / cargo 1.101.0), Tauri diff vs `492e9ac` (empty), artifact hash/size/sidecar/`cmp` recomputation, bundle extraction (`readelf` GLIBC sweep max 2.35, `ldd` 0 missing, Dialogs + licenses + AppRun + QML/binary string checks), a live Xvfb software run of the delivered AppImage (`--appimage-extract-and-run --software`, isolated HOME, empty stderr), pixel/visual inspection of 7 of the 15 packaged screenshots plus dimension/MD5 verification of all 30, a programmatic parity recount, and a standalone probe program exercising the fresh-state generation path against the shipped crate (which reproduced R2-1). Source claims were traced in situ (`check_generation` call-site enumeration, C++ injection/comparison, `sync_from_channels` no-op, preset-ID validation sites, dialog wiring). No delivered artifact was overwritten (hashes re-verified after all runs; the container rebuild wrote only to `/tmp/q1-r2-build` inside the existing container; the probe lived in `/tmp/q1r2-probe`). The working tree was clean before and after this review except for the two permitted writes (this file + the Q1-08 task-board row).

**Commits under review:** Q1-06 review `852264e`; Q1-07 remediation `12220ad` (single commit: High-1/2/3, Medium-1..6, L1–L3/L5–L10 fixes + AppImage rebuild + screenshot regeneration). Q0 owner acceptance at `edf5155` (owner-reported). This re-review does not modify any of them.
