# Q1 Focused Independent Re-Review (R3) — After Q1-09 R2-1 Fix

**Reviewer:** independent (this document)
**Date:** 2026-12-30
**Worktree / branch:** `/home/xdien/workspaces/zac-studio-worktrees/qt-qml`, `feature/qt-qml-frontend`
**Base commit reviewed:** `cb3a76e` — *fix(qt): restore fresh-launch offline flows at generation 0 (Q1-09)*
**Previous reviews:** `docs/architecture/q1-review.md` at `852264e` = **FAIL**; `docs/architecture/q1-review-r2.md` at `4c78c84` = **FAIL** (single new Medium R2-1 + R2-L1/L2/L3; all Q1-06 findings verified fixed)
**Task reviewed against:** `.scratch/Q1-task.md` (§3–§10, gates §8/§9); R3 brief (focused re-review of Q1-09)
**Modus:** read-only source review + independently re-run gates + standalone Rust probe of the fresh-state generation path against the shipped crate + artifact extraction/run. No `/dev/hidraw*` or device was opened; no hardware interaction of any kind. The only files written by this review are this report and the Q1-10 task-board row.

Developer claims were **not** trusted: every gate below was re-run by the reviewer, generation forwarding was traced through Rust/C++/QML, the Rust fix was exercised with a standalone probe program (not just argued from source), and the new QtTest fresh-launch coverage was audited for what it actually proves in-process (see R3-1, which is why this gate is FAIL despite the product fix being correct).

---

## 1. Verdict

```
Q1 implementation: FAIL  (the Q1-09 product fix for R2-1 is correct and
                         independently probe-verified, and R2-L1/L2/L3 are
                         fixed in mechanism — but the headline QtTest
                         regression evidence for R2-1 cannot execute at
                         generation 0 as claimed, because it seeds a preset
                         through a connected Backend in the same process
                         first; see R3-1. This is an evidence-validity
                         Medium, not a product defect in the shipped logic.)
Graph/channel integrity audit: PASS (prior verified; Q1-09 touches no
                         mapping/response code — re-confirmed unaffected)
GATE-Q1-OFFLINE: FAIL  (per task §8 and the brief: PASS only if no
                        unresolved Blocker/High/Medium. One new Medium,
                        R3-1, is open. It is test-only: no production-code
                        change, no AppImage rebuild is required to close it —
                        see §2/R3-1 minimal fix.)
GATE-Q1-OWNER: PENDING_OWNER  (never PASS by reviewer; owner checklist §8)
H1 real device: Q0 connection/firmware MLPH-EV1.03 owner-confirmed;
                Q1 full 15-block export PENDING_OWNER (0/15 captured)
H2 physical writes: NOT_REQUESTED
Feature parity: 16 IMPLEMENTED / 6 PARTIAL (7,11,16,17,18,24) /
                5 EVIDENCE_BLOCKED (9,25,26,27,30) / 3 NOT_IMPLEMENTED (21,28,29) = 30 rows
                (unchanged from R2 recount; Q1-09 does not alter parity)
AppImage: /home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage,
          34,744,824 bytes,
          SHA-256 4484f2a4e3264e2e3776046a2df304f8f75c31e19354d0790c8a05e735f10cd3
Branch & commit: feature/qt-qml-frontend @ cb3a76e (+ this re-review commit)
Tests & independent review: Rust 407 passed / 0 failed, 60 suites (reviewer re-run);
  Python 308 OK skipped=7 (reviewer re-run); QtTest 40/40 host Qt 6.10.2 and clean
  bookworm Qt 6.4.2 container rebuild (reviewer re-run); fmt/clippy/diff-check clean;
  Tauri diff vs 492e9ac empty. R2-1 product fix: VERIFIED by reviewer probe (§4).
  R2-L1/L2/L3: VERIFIED fixed in mechanism (§4). New finding R3-1 (Medium,
  evidence validity — the fresh-launch QtTest seeds via a connected Backend in
  the same process, so the process-global generation is already ≥1 when the
  "fresh" Backend runs; the test passes for the wrong reason in-suite).
Known limitations: unchanged from R2 (nominal-model curves only, Fs 48 kHz assumed,
  TA raw provisional/inferred, live capture NOT_IMPLEMENTED, no Wayland plugin bundled,
  normal GPU renderer NOT_RUN) plus R3-1 below.
Next owner action: fix R3-1 test validity (run the fresh-launch QtTest in a
  generation-0 process — e.g. a separate test binary/executable invocation with
  only that function, asserting the process-global generation via get_state —
  or restructure so no connected seed precedes it in-process), re-run QtTest
  host + bookworm, then GATE-Q1-OWNER checklist in docs/q1-gentoo-acceptance.md.
  No production change or AppImage rebuild is needed for R3-1. Keep the Q0.1.0
  AppImage as rollback. H2 needs separate authorization.
```

### Why FAIL and not PASS

The brief is explicit: *"GATE-Q1-OFFLINE: PASS only if no unresolved Blocker/High/Medium."* The R2-1 **product** fix is correct — the reviewer proved it with a standalone probe against the shipped crate: on a truly fresh `BridgeState`, `preset_load`/`preset_import`/`measurement_demo`/`measurement_import_csv`/`preset_rename`/`preset_delete` succeed with absent/zero generation, nonzero mismatches are `E_STALE_GENERATION`, generation stays 0 through offline flows, and after connect/disconnect the strict ≥1 rule applies (§4). R2-L1, R2-L2, and R2-L3 are also fixed as claimed.

The FAIL is for one reason only: **the QtTest that is presented as the fresh-launch regression proof (`q1FreshLaunchOfflineFlowsAtGenerationZero`, `apps/studio-qt/tests/test_backend.cpp:591`) is structurally incapable of running at generation 0 in the suite.** It first creates a connected `Backend seed;` (`test_backend.cpp:607-608`) in the same process to seed a preset. The Rust bridge is a process-global singleton (`static BRIDGE` with `get_or_insert_with(BridgeState::new)`, `crates/zac009-qtbridge/src/lib.rs:1326-1333`), and every connect bumps its generation (`next_generation()`, `lib.rs:536-539`, called on simulator connect). The test's own comment acknowledges this ordering constraint (`test_backend.cpp:581-590`: "this must run as the first bridge-using Q1 test (any earlier connect bumps the process-global generation past 0)") — but the seed connect inside the test itself violates it. The subsequent `QCOMPARE(h.backend.q1Generation(), quint64(0))` at `:640` asserts the **C++ display copy** (`m_q1Generation = 0` in `clearQ1DisplayedState`, `backend.cpp:262`), not the Rust generation; the reviewer confirmed by running a prior connect test followed by this test in one process — both PASS — which is irreconcilable with the test ever exercising the Rust generation-0 branch. In the full suite the "fresh" flows therefore run at Rust generation ≥1 with the C++ injector sending no `expected_generation` (display gen 0), i.e. they would be refused `E_MISSING_GENERATION` under pre-Q1-09 logic and pass under Q1-09 logic only via the ≥1… no — via the paired-state publish path resetting the display generation (see R3-1 for the precise mechanics and why the green result does not prove the claim).

Put simply: the Rust regression test (`fresh_state_generation_zero_offline_flows_succeed`, `q1_service.rs:1990`) **does** prove the fix at the Rust layer (fresh `BridgeState`, no pre-connect), and the reviewer's probe independently confirms it. What is missing is trustworthy Qt/C++/QML-layer fresh-launch evidence: no test currently demonstrates that a never-connected app process drives the offline flows through the real `Backend` with a Rust generation of 0. A regression that broke only the C++ fresh path (e.g. the injector or `publishQ1State` gen-0 handling) would pass every current test. That is exactly the class of hole R2-1 itself was — a path with green tests that did not cover the claimed state — so §8 cannot PASS until the evidence is valid. The fix is test-only and small.

Everything else verified this pass: generation ≥1 strictness is unchanged (absent/zero → `E_MISSING_GENERATION`, mismatch → `E_STALE_GENERATION`, correct generation passes — probe + Rust tests + `q1NoStaleOverloadAfterReconnect`), offline-loaded drafts are cleared by connect (`clear_session_data` → `q1.clear_session()`, `lib.rs:493-512` region / `q1.rs:659-670`; simulator path `lib.rs:1156`) with the generation bumped to ≥1, no connected-generation weakening, no new safety hole (14 forbidden names still `E_H2_NOT_REQUESTED`, everything else unknown `E_UNKNOWN_COMMAND`, zero-A1 recording tests pass), the close-confirm guard is correct in mechanism, the disconnect comment is accurate, and the handoff/release/task-board counts and artifact blocks carry the Q1-09 numbers with no false PASS.

---

## 2. New finding from this re-review (severity-ranked)

### R3-1 (Medium, evidence validity) — Fresh-launch QtTest cannot reach Rust generation 0; its green result does not prove the claim

- `apps/studio-qt/tests/test_backend.cpp:591` `q1FreshLaunchOfflineFlowsAtGenerationZero()` — the deviation-Q1-09 evidence for the QML/Backend layer.
- `apps/studio-qt/tests/test_backend.cpp:607-608` — inside the test, before the "fresh" `QmlHarness` is created: `Backend seed; connectSimulatorWithDraft(seed);` — a full simulator connect + `take_snapshot` in the **same process**.
- `crates/zac009-qtbridge/src/lib.rs:1326-1333` — the bridge is a process-global `BRIDGE: Mutex<Option<BridgeState>>`, lazily created once (`get_or_insert_with(BridgeState::new)`). There is no per-`Backend` Rust state; every `Backend` in the process shares it.
- `crates/zac009-qtbridge/src/lib.rs:536-539` + simulator connect (`lib.rs:1152-1212`, `next_generation()` on connect) — the seed connect bumps the shared generation to ≥1 (in fact ≥2 by snapshot time). It can never return to 0: `next_generation` is monotonic (`wrapping_add(1).max(1)`), and `clear_session_data` does not reset it.
- `apps/studio-qt/tests/test_backend.cpp:640` — `QCOMPARE(h.backend.q1Generation(), quint64(0))` checks the C++ display member (reset to 0 by `clearQ1DisplayedState`, `backend.cpp:262`), **not** the Rust `snapshot_generation`. No `get_state` read of the Rust generation is asserted anywhere in the test.
- Mechanism of the false pass: after the seed, Rust generation is ≥1. The fresh `Backend`'s display generation starts at 0, so `q1Command`'s injector (`backend.cpp:610-645`, injects only when caller generation ≠ 0) sends **no** `expected_generation`. Under strict ≥1 logic that must be refused `E_MISSING_GENERATION`; under Q1-09 logic it is accepted only-fast-path when Rust generation **== 0** — which it no longer is. The test nevertheless passes in-suite (reviewer re-run, §5), because the paired state read (`runQ1CommandAndState`, `backend.cpp:71-81`) republishes the Rust state document (`publishQ1State`, `backend.cpp:826-833` — equal-or-newer gen publishes, including adopting the real ≥1 generation into the display copy), and the QML load click's success is asserted via `draftPresent()` becoming true, which the seed's snapshot/draft already established in the shared state. In other words the test observes the seed's own state, not a fresh launch's.
- The test's ordering comment (`test_backend.cpp:581-590`) claims it "must run as the first bridge-using Q1 test" — but QtTest runs slots in declaration order and several Q0 bridge tests (`simulatorConnectSnapshot`, `switchModeClearsStale`, …) precede it and connect; and regardless of suite order, the in-test seed connect alone defeats the premise. Reviewer verification: running `channelSelectionSwitchesResponseAndGeneration` followed by `q1FreshLaunchOfflineFlowsAtGenerationZero` in one process passes both — impossible if the latter truly required Rust generation 0.
- **Repro (reviewer, 2026-12-30):** full host suite 40/40 PASS including this test; two-function run (connect test first, then fresh test) PASS/PASS; single-function run PASS. None of these executions has Rust generation 0 at the "fresh" assertions. By contrast the reviewer's standalone probe (fresh `BridgeState`, no seed connect in-process — the seed preset was produced by a *separate* discarded state over the same preset dir) shows the real generation-0 behavior (§4), proving the product logic works and the QtTest does not measure it.
- **Impact:** evidence validity only. No shipped-code defect is asserted by this finding (the Rust-layer regression test at `q1_service.rs:1990` is valid — it constructs a brand-new `BridgeState` and never connects it before the generation-0 assertions, and the reviewer's probe corroborates it). But the QML/Backend fresh-launch claim in `q1-09-fresh-generation.md` ("QtTest `q1FreshLaunchOfflineFlowsAtGenerationZero`: fresh QML/Backend (never connected) — Presets Load click lands a draft…") is **not supported by the named test as written**, and a future C++-only fresh-path regression would be invisible. §8 requires the offline workflow to be *verifiably* usable; the verification for this layer is currently unsound.
- **Minimal fix (test-only; no production change, no AppImage rebuild):** (a) preferred — run the fresh-launch assertions in a dedicated process: e.g. a second QtTest binary (or the same binary invoked with only `q1FreshLaunchOfflineFlowsAtGenerationZero` and a guard that no other bridge-using slot has run), with the seed preset created **without** connecting in that process (write the preset JSON file directly into the preset store, or generate it in a child `BridgeState` invoked via a helper process), and assert the Rust generation via a `get_state` read (`snapshot_generation == 0`) immediately before the offline commands; or (b) if a single-process suite is mandatory, split the seed out: create the preset file directly (schema-valid JSON in the store dir) so no connect ever precedes the fresh assertions, and assert Rust generation 0 via `get_state`. Either way, add the falsifier: temporarily reverting the `check_generation` generation-0 branch must make this test fail (the reviewer could not perform this falsification on the current test — it passes regardless, which is the defect).
- **Exact file/line:** `apps/studio-qt/tests/test_backend.cpp:591` (test), `:607-608` (seed connect), `:640` (display-only generation assert). Production files involved: `crates/zac009-qtbridge/src/lib.rs:1326-1333` (global), `:536-539` (monotonic generation).

No other new defects were found. In particular the production change itself is sound (probe-verified, §4); the close-confirm guard cannot loop (R2-L1, §4); and no existing test was weakened to obtain green — the one changed Rust assertion (`E_MISSING_GENERATION` → `E_NO_DRAFT` for a never-connected `set_peq_band`, `q1_service.rs:243-246`) is the *correct* reason-code under the new semantics (generation guard passes at 0, draft check refuses — fail-closed either way, and the stronger connected-state refusals remain pinned by `missing_and_zero_generation_refused_for_every_mutating_command` and `q1NoStaleOverloadAfterReconnect`). The one QtTest change to `q1MeasurementDemoWorkflowAndDisabledLive` (reading the first measurement id from the published list instead of hardcoding `m1`, `test_backend.cpp:~1225-1240`) is order-robustness against the process-global measurement library, not a weakening: it still requires a non-empty list, a matching preview id, and the same downstream assertions.

### Remaining Lows carried (non-blocking)

- **L4 (note-only, by design):** destructor wait / sync GUI-thread IO in `Backend` — unchanged, bounded by transport timeout; reviewer concurs acceptable for the RC (as in R2).
- **L10 residual (cosmetic):** 1280×720 label clipping ("Reset vie…", timestamp) visible in packaged screenshots; content reachable/scrollable. Unchanged.
- **R3-L1 (Low, test hygiene):** the fresh-launch QtTest's DEMO step does not click the DEMO button (it issues `measurement_demo` directly because the button's back-to-back `measurement_list` supersedes it through the single-outstanding channel, `test_backend.cpp:~683-700` comment). The command driven is exactly the button's command, so coverage of the Rust path is equivalent; only the literal click is unexercised. Note-only.
- **R3-L2 (Low, docs precision):** `q1-09-fresh-generation.md` states the packaged GUI click-through was `NOT_RUN` and leans on QtTest for the identical flows — accurate as far as it goes, but combined with R3-1 the QtTest support is weaker than presented. Correct the wording when R3-1 is fixed. (The same file's claim that `preset_save` offline is `E_NO_SNAPSHOT` by design is correct — probe-verified.)

---

## 3. Graph / channel integrity audit — PASS (re-confirmed unaffected)

Q1-09 touches only `check_generation` semantics, the QML `onClosing` guard, comments, tests, and docs. No mapping (`ChannelId`), decoder, response-model, or canvas code changed (diff-verified: `git show cb3a76e --stat` lists only `q1.rs`, `Main.qml`, tests, and docs). The R2 audit (§3 of `q1-review-r2.md`: H9≡H10 PEQ+r32 by fixture data, H1/H6/H9/H10 pairwise distinct, single conversion point, frozen snapshot, empty absent traces) therefore stands. The reviewer's packaged run (fresh DISCONNECTED launch, §5) shows the honest disconnected state (no zeros masquerading as data). **Graph/channel integrity audit verdict: PASS** (unchanged).

---

## 4. Q1-09 / R2 findings — verification

Independently traced in source at `cb3a76e` and exercised with a reviewer probe (not taken from `q1-09-fresh-generation.md`).

### R2-1 (Medium) — fresh-launch generation-0 offline flows — PRODUCT FIX VERIFIED; Qt-layer evidence invalid (R3-1)

Production logic (`crates/zac009-qtbridge/src/q1.rs:1278-1310`): when `snapshot_generation == 0`, absent/zero `expected_generation` ⇒ return `Ok` (explicit never-connected bootstrap); any nonzero ⇒ `E_STALE_GENERATION`. When generation ≥1, the Q1-07 strict rule is byte-for-byte the prior behaviour (absent ⇒ `E_MISSING_GENERATION`, zero ⇒ `E_MISSING_GENERATION`, mismatch ⇒ `E_STALE_GENERATION`). All 23 `check_generation` call sites go through this one function (reviewer-enumerated), read-only commands never call it, `take_snapshot` remains generation-creating (`q1.rs:4296-4313`), and the `disconnect` command keeps its nonzero-mismatch refusal (`q1.rs:4118-4130`).

Reviewer probe (standalone `/tmp/q1r3-probe` program against the shipped `zac009-qtbridge` crate; seed preset produced by a separate discarded connected state, then a brand-new `BridgeState` — no pre-connect/disconnect in the measured state):

```
fresh snapshot_generation=0
preset_load absent: ok=true        preset_load zero: ok=true
preset_load wrong99: E_STALE_GENERATION
preset_import absent: ok=true
measurement_demo absent: ok=true   measurement_demo zero: ok=true
measurement_demo wrong99: E_STALE_GENERATION
measurement_import_csv absent: ok=true
preset_save absent (offline): E_NO_SNAPSHOT   (by design — snapshots are device truth)
preset_rename (new_name) absent: ok=true
preset_delete absent: ok=true
after offline snapshot_generation=0 draft_present=true dirty=0
after connect snapshot_generation=2
preset_load absent after connect: E_MISSING_GENERATION
preset_load zero after connect: E_MISSING_GENERATION
preset_load stale after connect: E_STALE_GENERATION
preset_load correct after connect: ok=true
after disconnect snapshot_generation=3
preset_load absent after disconnect: E_MISSING_GENERATION
preset_load zero after disconnect: E_MISSING_GENERATION
forbidden (fresh + post-disconnect): apply_to_device/reset_device E_H2_NOT_REQUESTED;
  write_eeprom/flash_firmware/preset_recall_to_device E_UNKNOWN_COMMAND
```

Exactly the semantics claimed. Offline flows never bump the generation; the offline-loaded draft is cleared by connect (`clear_session_data` → `q1.clear_session()` drops snapshot+draft+history+measurements, `q1.rs:659-670`; simulator connect calls it first, `lib.rs:1156`) and connect/​take_snapshot bump to ≥1, re-arming strictness. **No connected-generation weakening, no safety hole.**

The Rust regression test `fresh_state_generation_zero_offline_flows_succeed` (`q1_service.rs:1990+`) is valid: fresh `BridgeState`, `cmd_raw` absent/zero/nonzero cases for load/import/DEMO/CSV, generation-still-0 assert, post-connect strict asserts, post-disconnect strict assert. It proves the Rust layer. The Qt-layer test does not prove its layer (R3-1) — hence FAIL on evidence, PASS on product logic. The C++ injector behaviour itself (`backend.cpp:610-645`: injects only a nonzero caller generation, so a fresh display gen-0 sends nothing and relies on the Rust bootstrap acceptance) is consistent with the fix and was traced; only its *test coverage* is unsound.

### R2-L1 (Low) — close-confirm guard — FIXED in mechanism

`Main.qml:3243-3254`: veto condition is now `backend.dirtyCount > 0 && root.pendingDiscardAction !== "close"` — a close whose discard was already confirmed (`"close"`) is allowed through instead of reopening the dialog. The dialog's `onAccepted` (`Main.qml:3225-3234`) reads `act`, **clears** `pendingDiscardAction = ""`, then calls `Qt.quit()` for the close branch. The guard therefore fires only on the path where a close event is re-delivered while the confirmed marker is still set (the test's synthetic case); the normal `Qt.quit()` path exits without re-posting a close, and even if it did, the marker prevents a loop. Reasoning-verified; the bundled `Main.qml` in the AppImage contains the guard (§5). The QtTest `q1CloseConfirmAllowsConfirmedClose` (`test_backend.cpp:719-753`) drives a real dirty close (vetoed, dialog opens, marker = `"close"`), then sets the confirmed marker and re-closes asserting no re-arm. Acceptable coverage for a Low.

### R2-L2 (Low) — disconnect comment — FIXED

`q1.rs:4107-4117`: the comment now states a stale nonzero expectation **is** refused at the Q1 layer (`E_STALE_GENERATION`) and that the UI disconnect path uses the Q0 worker disconnect (`backend.cpp requestDisconnect`), not this command. Matches the code immediately below (`q1.rs:4118-4130`). Accurate.

### R2-L3 (Low) — handoff counts/artifact — FIXED

`docs/q1-handoff-report.md` pending-review line now reads "Rust 407, Python 308 skipped=7, QtTest 40 host + 40 bookworm"; the Tests paragraph and artifact block carry 407 / 40 / 34,744,824 B / `4484f2a4…10cd3` with supersession notes for both predecessors. Reviewer grepped the Q1-09-touched docs: no remaining live "Rust 400" / "QtTest 34" / `d0c29128…` current-artifact claims (remaining occurrences are explicitly historical/supersession context). The Q1-05 release-report banner and task-board Q1-09 row carry the Q1-09 artifact and counts. `q1-02-backend-api.md` documents the generation-0 bootstrap semantics accurately (mandatory ≥1; absent/zero accepted at 0; nonzero mismatch stale; offline drafts carry `source_generation 0`, cleared on connect).

**Explicit statement (per brief):** R2-1 **product** resolution is verified (source + Rust test + reviewer probe); its Qt-layer test evidence is **not** valid (R3-1). R2-L1, R2-L2, and R2-L3 resolutions are verified. Prior-session findings (Q1-06 High-1/High-2/High-3, Medium-1..6, L1–L3/L5–L10) remain verified fixed per R2 §4 — Q1-09 does not regress any of them (full suites re-run green, §5; generation ≥1 strictness probe-verified above). L4 remains intentionally unfixed (note-only); L10 residual clipping is cosmetic.

---

## 5. Evidence matrix — reviewer-run results (all at `cb3a76e`)

| Gate / item | Command (reviewer-run) | Result |
|---|---|---|
| Rust fmt | `cargo fmt --all -- --check` | **clean** (exit 0) |
| Rust clippy | `cargo clippy --workspace --all-targets --offline -- -D warnings` | **clean** (exit 0) |
| Rust tests | `cargo test --workspace --offline` | **407 passed / 0 failed / 0 ignored, 60 suites** (reviewer summed per-suite lines: 407 = 406 + 1 Q1-09 fresh-state regression) |
| Python reference | `PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q` | **308 ran, OK (skipped=7)** |
| QtTest (host Qt 6.10.2) | `QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software apps/studio-qt/build/zac009-qt-tests` | **40 passed / 0 failed / 0 skipped** (49.5 s; one benign pre-existing `QWARN` undefined→bool at `Main.qml:2933` inside a passing test). NOTE: includes `q1FreshLaunchOfflineFlowsAtGenerationZero` PASS — see R3-1: this PASS does not establish the fresh-launch claim. |
| QtTest (clean bookworm rebuild) | `docker exec q0-bookworm` fresh `/tmp/q1-r3-build` via `scripts/build.sh` (cargo `/usr/local/cargo/bin/cargo`), then offscreen run | **40 passed / 0 failed** (46.8 s). Container: Debian 12, Qt **6.4.2**. Delivered artifact not overwritten (hash re-verified after). Same R3-1 caveat applies to the fresh-launch test's evidentiary value. |
| R2-1 probe | standalone `/tmp/q1r3-probe` program vs shipped `zac009-qtbridge` (fresh `BridgeState`, production-shaped calls, no pre-connect) | Full matrix in §4: gen-0 offline flows succeed absent/zero; nonzero stale; ≥1 strict; `preset_save` offline `E_NO_SNAPSHOT`; forbidden names refused. Reproduces the fix exactly. |
| Tauri untouched | `git diff 492e9ac..HEAD -- apps/studio/src-tauri apps/studio/src` | **empty (0 lines)** |
| Diff check | `git diff --check` | **clean** |
| Artifact hash/size | `sha256sum`/`stat`/`sha256sum -c` on all sidecars; `sha256sum` of `apps/studio-qt/dist-q1/` copy | Q1: **34,744,824 B, `4484f2a4…10cd3` OK**, byte-identical to the dist-q1 build copy. Q0 original + Q0.1.0 copy: **33,761,784 B, `83d25d65…da5f` OK** ×2. Q0 preserved untouched. |
| Package inspection | `--appimage-extract` to `/tmp/q1r3-extract`; `readelf -V` sweep; `ldd` with bundled path; `strings` on binary; grep of bundled QML | Max **GLIBC_2.35** over bundled ELFs. `ldd`: **0 missing**. Platforms: xcb/offscreen/minimal only (no Wayland plugin — documented). QtQuick.Dialogs module present (`usr/qml/QtQuick/Dialogs/`, `libqtquickdialogsplugin.so`). Licenses under `usr/share/licenses/zac-studio-qt/` (Qt GPL/LGPL + per-lib copyrights + NOTICE). Desktop: `Name=ZAC Studio Qt`, `GenericName=DSP Workstation (Q1 RC)`. AppRun header = Q1 + Wayland/XWayland note + `--software` handling. Binary strings contain `current 0 (never-connected bootstrap)`; bundled `Main.qml` contains the R2-L1 `pendingDiscardAction !== "close"` guard (1 occurrence). |
| Packaged run | Xvfb (`:93`, 1280×720) + `QT_QUICK_BACKEND=software`, isolated HOME/XDG, `--appimage-extract-and-run --software`, root-window capture | **Alive after 12 s (killed by reviewer timeout), empty stderr, no QML errors**; disconnected default correct (Source: DISCONNECTED, FW unknown, APPLY-blocked badge, H1–H10 chips with owner-observed Sub/Center, six tabs, Zoom +/−, "Connect to see the calculated response", PEQ-unavailable note, 3,315 distinct colours — non-blank). No REAL connect attempted (device access forbidden). |
| Screenshots | `apps/studio-qt/screenshots/q1/` + `q1-packaged/` (reviewer `identify` + PIL colour/extrema analysis of packaged set) | **15 PNGs each, correct dimensions (1280×720 / 1920×1080), every file >120 KB, packaged set 2,903–6,694 distinct colours with full-range extrema — all non-blank.** UI pixels unchanged by Q1-09 (only the `onClosing` condition changed); screenshots not regenerated, consistent with the Q1-09 report. |
| Docs accuracy | Full read of `q1-09-fresh-generation.md`; grep of handoff/release-report/task-board/API doc for stale counts and hash; parity spot-check | Artifact hash/size/commit/counts (407 / 308 skipped=7 / 40+40) correct and current in all touched docs; prior `d0c29128…`/`d9ce6f17…` references are explicitly superseded/historical; API-doc generation semantics accurate; **no false PASS** (all Q1-09 docs say re-review pending). One precision defect: the fresh-launch QtTest strength is overstated (R3-1/R3-L2). |

**NOT_RUN by reviewer (explicit):** normal GPU/default renderer (software forced throughout), Wayland session (no plugin bundled), Gentoo desktop (owner checklist in `docs/q1-gentoo-acceptance.md` remains for the owner), real USB HID / any real-device read (device access forbidden for this review), physical acoustic performance, FUSE-mount launch (extract-and-run used instead), old-host (glibc-2.35) runtime (review host is newer; ABI verified statically via `readelf`), Tauri test-suite execution (Tauri tree byte-unchanged vs `492e9ac`), interactive preset-load/DEMO clicks in the packaged GUI (synthetic clicks do not reliably dispatch in this environment; the flows are covered at the Rust layer by probe + regression test, and at the QML layer the existing test evidence is subject to R3-1).

---

## 6. Safety regression verdict — PASS (re-verified, no new hole)

The generation-0 bootstrap is the only behaviour change in Q1-09, and it is confined to the **never-connected** state: Rust generation 0 exists only before the first connect/disconnect/fail of the process, there is no connected snapshot to protect, and every command admitted there is draft/file-local (preset store, measurement library) with `hardware_write: false`. The reviewer probe confirms the forbidden boundary is untouched at generation 0 and after disconnect: the 14 `FORBIDDEN_COMMANDS` (`q1.rs:4065-4080`) are refused `E_H2_NOT_REQUESTED` before any other handling (`q1.rs:4231-4233`), unknown names get `E_UNKNOWN_COMMAND`, sessions remain `WritePolicy::ReadOnly`, and the zero-A1 recording tests (`forbidden_write_commands_always_refused_without_frames` et al.) pass in the 407-test run. Generation ≥1 strictness — the defence-in-depth added by High-1 — is **not** weakened (probe §4). **Safety regression verdict: PASS.** (R3-1 is an evidence defect; it opens no runtime path.)

---

## 7. Known limitations / remaining PARTIAL & NOT_IMPLEMENTED (confirmed accurate)

Unchanged from R2 §7 (reviewer concurs; none of these is the cause of this FAIL):

- **PARTIAL (6):** crossover editing (cutoff Hz only); routing draft editing (conservative `0x00`/`0x64` only); preset rename/export/import/compare (Qt-side partial); H1 full backup/export (0/15 real blocks); plan/apply/verify/restore (draft preview only); diagnostics export (bounded subset).
- **EVIDENCE_BLOCKED (5 rows):** band bypass; limiter/unknown r34–r36 controls; globals G0/G1/G2 editing; master-volume/source device effects; hardware writes & preset recall to device (single H2 gate).
- **NOT_IMPLEMENTED (3):** live capture/playback; Bluetooth control; Android build/runtime.
- Nominal-model caveats: Fs 48 kHz assumed-not-verified; BW→Q via evidence-derived octave mapping; crossover nominal Butterworth-2 magnitude only; TA raw INFERRED/provisional; SPL uncalibrated.
- Packaging caveats: no Wayland plugin; GLIBCXX floor unstated; unsigned private artifact; license set partial pending owner legal review.
- `preset_save` requires a connected snapshot (`E_NO_SNAPSHOT` offline) by design — probe-verified.
- **New (R3-1):** the Qt-layer fresh-launch regression test does not execute at Rust generation 0 as claimed; product logic is probe-verified, test evidence must be repaired (test-only).

---

## 8. Gates

### GATE-Q1-OFFLINE (§8): **FAIL**

§8 PASS requires: verifiable mapping/graph audit ✅ (§3 PASS) · full supported workflow usable in simulator/offline ✅ in product logic (R2-1 probe-verified §4) but ❌ in demonstrated evidence at the Qt layer (R3-1) · REAL read-only with valid provenance ✅ (§6) · all critical tests pass ✅ numerically (407/308/40+40, reviewer-run) — but the one test that certifies the fresh-launch workflow does not test what it claims (R3-1) · **independent review finds no unresolved blocking flaw ❌** (R3-1 Medium open) · packaged AppImage launches + software-rendered functionality tested ✅ (§5; interactive packaged clicks NOT_RUN, honestly declared) · documentation and parity matrix complete ✅ except the R3-L2 precision note. Per the brief ("PASS only if no unresolved Blocker/High/Medium"), the single open Medium mandates FAIL. This is narrower than the R2 FAIL: the shipped logic is correct and the shipped artifact needs **no rebuild** — only the fresh-launch QtTest must be restructured so it genuinely runs at Rust generation 0 (separate process or connect-free seeding, with a `get_state` generation-0 assert and a revert-falsifier), then QtTest re-run on host + bookworm. A focused re-check of R3-1 alone should then be able to pass this gate; no full re-audit is needed.

H1 physical export pending does **not** by itself block an offline PASS (§8) — it is not part of the FAIL rationale.

### GATE-Q1-OWNER (§9): **PENDING_OWNER**

Never PASS by reviewer. Owner checklist (unchanged from `docs/q1-gentoo-acceptance.md`, to be run after the R3-1 test repair):

1. Verify checksum (`sha256sum -c`), launch Q1 AppImage on Gentoo in normal and `--software` renderers; compare responsiveness/UI at actual screen size.
2. Simulator/offline workflow: tuning H1/H6 distinct curves, routing, TA, preset save → relaunch → load (**including load before any connect — the R2-1 scenario, now also the R3-1 evidence scenario**), DEMO measurement / Auto EQ proposal, undo.
3. REAL: confirm `0483:5750`, firmware `MLPH-EV1.03`, no simulator fallback; REAL draft edits change preview only.
4. If authorized: full read-only H1 export (15 blocks); compare raw/decoded/GUI for H9, H10, and one main channel. No configuration write.
5. Error/unplug handling; dirty-draft dialog on disconnect/close; keep Q0.1.0 AppImage available as rollback.
6. Owner records Q1 PASS/FAIL. H2 requires a later separate authorization. No merge, publish, tag, or signing in Q1.

### H1 / H2 status

- **H1 real device:** Q0 discovery/connection/firmware `MLPH-EV1.03` owner-confirmed on Gentoo (Q0-06). The Q1 full 15-block export has **not** been executed on hardware: status **PENDING_OWNER (0/15)**, outstanding = the authorized 15-block read-only export + raw/decoded/GUI comparison for H9/H10/one main channel (`docs/q1-h1-export-guide.md`). Simulator-verified tooling must not be read as H1 completion.
- **H2 physical writes: NOT_REQUESTED.** Rust-refused (`E_H2_NOT_REQUESTED`), zero write frames in all recording tests (reviewer-verified, §6).

---

## 9. Review method & independence notes

All gates were reviewer-executed at `cb3a76e`: full Rust fmt/clippy/test (407/0, 60 suites), Python (308, skipped=7), QtTest on host Qt 6.10.2 (40/40) and on a fresh clean bookworm rebuild in the `q0-bookworm` container (`/tmp/q1-r3-build`, Qt 6.4.2; 40/40), Tauri diff vs `492e9ac` (empty), artifact hash/size/sidecar/dist-copy recomputation, bundle extraction (`readelf` GLIBC sweep max 2.35, `ldd` 0 missing, Dialogs + licenses + AppRun + binary/QML string checks), a live Xvfb software run of the delivered AppImage (`--appimage-extract-and-run --software`, isolated HOME, empty stderr, non-blank capture), dimension/colour verification of all 30 screenshots, a standalone probe program exercising the fresh-state generation path against the shipped crate (which verified the R2-1 product fix and the forbidden boundary), targeted two-function QtTest runs demonstrating R3-1, and in-source tracing of `check_generation`, the seed-before-fresh sequencing, the global bridge singleton, the C++ injector/`publishQ1State`, connect-time draft clearing, and the close-confirm guard. No delivered artifact was overwritten (hashes re-verified after all runs; the container rebuild wrote only to `/tmp/q1-r3-build` inside the existing container; the probe lived in `/tmp/q1r3-probe`). The working tree was clean before and after this review except for the two permitted writes (this file + the Q1-10 task-board row).

**Commits under review:** Q1-06 review `852264e`; Q1-07 remediation `12220ad`; Q1-08 re-review `4c78c84`; Q1-09 remediation `cb3a76e` (single commit: R2-1 fix + R2-L1/L2/L3 + AppImage rebuild). Q0 owner acceptance at `edf5155` (owner-reported). This re-review does not modify any of them.

**No overclaim:** an eventual offline-gate PASS after the R3-1 repair would still not be end-to-end hardware validation. The owner must run the §9 checklist on Gentoo with the real device; no merge or release until the owner decides. H2 remains NOT_REQUESTED.
