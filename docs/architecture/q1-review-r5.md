# Q1 Focused Independent Re-Review (R5) — Q1-14 R4-1 Harness Fix (Q1-15)

**Reviewer:** independent (this document)
**Date:** 2026-12-30
**Worktree / branch:** `/home/xdien/workspaces/zac-studio-worktrees/qt-qml`, `feature/qt-qml-frontend`
**Base commit reviewed:** `81cb14a` — *test(qt): make fresh-launch harness completion follow-aware (Q1-14, R4-1)*
**Previous reviews:** `q1-review.md` @ `852264e` = FAIL; `q1-review-r2.md` @ `4c78c84` = FAIL (R2-1);
`q1-review-r3.md` @ `e34912e` = FAIL (R3-1 Medium, evidence validity);
`q1-review-r4.md` @ `1a7593d` = FAIL (R4-1 Medium, bookworm harness race — the finding this review re-checks)
**Task reviewed against:** `.scratch/Q1-task.md` (§3–§10, gates §8/§9); Q1-15 brief (focused re-review of Q1-14)
**Modus:** read-only source review of the Q1-14 diff + independently re-run gates (host Qt 6.10.2 + clean
bookworm Qt 6.4.2 rebuild, repeated runs) + reviewer-executed gen-0 falsifier (scratch builds, restored
byte-identical). No `/dev/hidraw*` or device was opened; no hardware interaction of any kind; no physical
writes. The only files written by this review are this report and the Q1-15 task-board row.

Developer claims were **not** trusted: the reviewer read the full Q1-14 child-harness diff, traced the
emission order through `Backend::onQ1WorkerResult` and the QML finish handler, rebuilt the bookworm
suite from a fresh build directory, re-ran every claimed gate with exact counts/timings, and independently
re-executed the falsifier (FAIL with the gen-0 branch removed, PASS restored). All Q1-14 claims reproduce.

---

## 1. Verdict

```
Q1 implementation: PASS  (offline scope. The Q1-14 harness fix closes R4-1:
                          the fresh-launch child's completion capture is now
                          follow-aware; gen-0 guard, marker, parent checks,
                          and all flow legs are intact and were re-verified
                          by source inspection, repeated host + clean-bookworm
                          runs, and a reviewer falsifier. No Blocker/High/
                          Medium finding is open; only the carried Lows in §2.)
Graph/channel integrity audit: PASS (re-confirmed unaffected — Q1-14 touches
                          test harness only; no mapping/response/QML/production
                          code changed)
GATE-Q1-OFFLINE: PASS  (per task §8 and the Q1-15 brief: PASS only if no
                        unresolved Blocker/High/Medium. R4-1 is closed;
                        remaining Lows §2 are allowed and listed, incl.
                        L4 note-only / L10 cosmetic / R3-L1 / R4-L1 / R4-L2.
                        This PASS is the offline gate ONLY — see the
                        no-overclaim statement in §8.)
GATE-Q1-OWNER: PENDING_OWNER  (never PASS by reviewer; owner checklist §8)
H1 real device: Q0 connection/firmware MLPH-EV1.03 owner-confirmed;
                Q1 full 15-block export PENDING_OWNER (0/15 captured)
H2 physical writes: NOT_REQUESTED
Feature parity: 16 IMPLEMENTED / 6 PARTIAL (7,11,16,17,18,24) /
                5 EVIDENCE_BLOCKED (9,25,26,27,30) / 3 NOT_IMPLEMENTED (21,28,29) = 30 rows
                (unchanged; Q1-14 changes no capability)
AppImage: /home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage,
          34,748,920 bytes,
          SHA-256 f72109cb0dbfe790d51424ed7fe3e6571f47c29ecdc108a798838dfe1fa81bf4
          (unchanged from Q1-12; no rebuild in Q1-14; Q0 83d25d65…da5f untouched)
Branch & commit: feature/qt-qml-frontend @ 81cb14a (+ this re-review commit)
Tests & independent review: Rust 408 passed / 0 failed (reviewer re-run);
  Python 308 OK skipped=7 (reviewer re-run); QtTest 41/41 host Qt 6.10.2
  (fresh slot 3/3 standalone + full suite x2, reviewer re-run) AND 41/41 clean
  bookworm Qt 6.4.2 fresh rebuild (fresh slot 3/3 standalone + full suite x3,
  reviewer re-run); fmt/clippy/diff-check clean; Tauri diff vs 492e9ac empty.
  R4-1: FIXED and reviewer-verified (source + repeated runs + falsifier FAIL→PASS).
Known limitations: unchanged from R4 (nominal-model curves only, Fs 48 kHz
  assumed, TA raw provisional/inferred, live capture NOT_IMPLEMENTED, no
  Wayland plugin bundled, normal GPU renderer NOT_RUN) plus carried Lows §2.
Next owner action: GATE-Q1-OWNER checklist in docs/q1-gentoo-acceptance.md
  (verify checksum, launch on Gentoo normal + --software, simulator/offline
  workflow incl. load-before-connect, REAL confirmation, optional authorized
  H1 15-block export). Keep the Q0.1.0 AppImage as rollback. H1 export remains
  PENDING_OWNER (0/15); H2 needs separate authorization. No merge/release/
  tag/sign is authorized by this PASS.
```

### Why PASS (and what it does not mean)

The sole blocker at R4 was R4-1: the claimed clean-bookworm QtTest 41/41 did not reproduce because the
fresh-launch child's exact-id `lastCompletedRequestId` poll could be superseded by the QML auto-follow
before observing the mutating command's completion. The Q1-14 fix removes that race at its root — it waits
on the *captured signal emission* (`q1CommandFinished(requestId, command, …)`), which is emitted exactly
once per accepted completion with its own id, so a supersede that happens *after* emission cannot lose it;
and it settles the auto-follow before issuing the next command, so no new supersede race is introduced.
The reviewer verified this by inspection (§2), by 6 fresh-slot standalone passes + 5 full suites across the
two Qt versions (§5), and by re-executing the gen-0 falsifier (§4) — the FAIL the harness now reliably
produces with the branch removed proves the fix did not weaken the guard. Per the brief ("PASS only if no
unresolved Blocker/High/Medium"), with R4-1 closed and only Lows carried, **GATE-Q1-OFFLINE: PASS**.

This PASS is the **offline gate only**. It is not hardware validation, not owner acceptance, and not a
merge/release authorization. `docs/q1-gentoo-acceptance.md` (the GATE-Q1-OWNER checklist) is still required
from the owner; H1's 15-block export is still `PENDING_OWNER (0/15)`; H2 remains `NOT_REQUESTED` and needs
separate authorization; no merge, release, tag, or signing may proceed on the basis of this verdict (§8).

---

## 2. R4-1 re-verification — the Q1-14 harness fix

### What changed (diff-verified)

`git diff 1a7593d..81cb14a --stat` = 5 files, tests/docs only:
`apps/studio-qt/tests/test_backend.cpp` (+207/−26 region), `q1-14-harness-fix.md` (new),
`q1-12-ui-arg-fixes.md` (+3, correction note), `task-board.md` (+2), `q1-handoff-report.md` (±15).
**No `crates/`, no `apps/studio-qt/src/`, no `apps/studio-qt/qml/` change** — reviewer-confirmed
(`git diff --name-only 1a7593d..HEAD -- crates apps/studio-qt/qml apps/studio-qt/src` = empty).
No AppImage rebuild (hash/size re-verified, §5). Test count unchanged at **41** (no slot added/split/skipped;
reviewer full-suite runs show `41 passed, 0 skipped` on both targets).

### Mechanism — read by the reviewer, not taken from the report

Emission order traced in source:

- `Backend::onQ1WorkerResult` (`backend.cpp:736-820`): a reply whose id ≠ `m_q1OutstandingId` is dropped
  whole (`:742-743`); an accepted reply sets `m_lastCompletedRequestId = requestId` (`:751`), clears
  outstanding/busy, then emits `q1CommandFinished(requestId, replyCommand, effectiveOk, …)` (`:814`).
  Because a mismatched id returns *before* the emit, the signal is emitted **exactly once per accepted
  completion, carrying that completion's own id** — capturing it cannot lose a mutating completion to a
  supersede issued afterwards. This is precisely the property the old poll lacked.
- QML `onQ1CommandFinished` (`Main.qml:252-295`) auto-follows a successful
  `preset_save/delete/rename/import` with `preset_list`, and `measurement_demo/delete/import_csv/import_wav`
  with `measurement_list` (`:289-294`) — issued synchronously inside the handler, i.e. after the mutating
  command's emit but before any 20 ms poll tick on Qt 6.4.2.
- Child capture (`test_backend.cpp` child mode): a single functor `QObject::connect` on
  `Backend::q1CommandFinished` inserts every completion into `QMap<quint64, CapturedCompletion>` keyed by
  request id, and flags `followUpId` when a `preset_list`/`measurement_list` completion arrives with
  `requestId > lastIssuedId`. `run(json)` parses the expected command name from the request JSON, waits for
  the captured entry for **that id + command name** (`waitForCompletion`), asserts captured `ok` and empty
  captured error code (mirrored to `lastRunErrorCode`/`lastRunErrorMessage`), then `settleFollowUp` waits
  for the auto-follow's captured completion before returning — so the next command never supersedes a
  still-pending follow-up. Diagnostics on timeout/error are explicit (`Q114_RUN_TIMEOUT` /
  `Q114_RUN_ERROR` / `Q114_FOLLOWUP_TIMEOUT`). `settleFollowUp`'s no-follow fallback (5 s wait for
  `followUpId`, then accept only if `lastCompletedRequestId > afterId` or a captured completion exists for
  it) is correctly unreachable in practice: Qt delivers connected slots in connection order on one thread,
  so the QML handler that issues the follow-up runs before the test's capture lambda sees the mutating
  completion — the follow-up id is therefore already flagged when settle runs. Even if the fallback were
  taken, it cannot pass a wrong command: the mutating completion itself was already asserted by id+command
  before settle, and a still-pending follow-up would make the *next* `run()`'s own id+command wait time out
  loudly rather than pass silently.
- Gen-0 enforcement is preserved verbatim in substance: the initial `requestQ1State(0)` now goes through
  the same captured path (waits for the captured `get_state` completion for its id, asserts captured ok +
  empty error), then `guard.ok()` asserts Rust `snapshot_generation == 0` parsed from the state JSON and
  the `ZAC_Q111_RUST_GEN0_OK` marker prints. Every `assertGen0` re-read before/after each flow uses
  `refreshStateCaptured()` = `requestQ1State(0)` + captured `get_state` completion + the same Rust-gen-0
  assert. (The now-unused `FreshGuard::refresh` poll helper remains as dead struct code — harmless;
  `guard.ok()` is still live. Not a finding.)
- Assertions moved from `h.backend.lastErrorCode()` (mutable, overwritable by a follow-up — the old hazard)
  to the captured error of the intended command (`lastRunErrorCode`/`lastRunErrorMessage`). No assertion
  was weakened or skipped: direct-file seed, child-process isolation, parent marker/exit-code/no-`FAIL!`
  checks, QML Load click (+ synthetic-click fallback), `source_snapshot_generation == 0` draft assert,
  DEMO/CSV/import/rename/delete legs, `!connected()` asserts, and the `ZAC_Q111_FRESH_FLOWS_OK` marker are
  all present unchanged (reviewer read the full child body). One leg was *strengthened*: a stray
  `QVERIFY(waitFor([] { return true; }, 0))` no-op after `measurement_list` was dropped and replaced by the
  meaningful `measurementList` non-empty wait that follows — no coverage lost.

**Race re-check (brief item 1):** the three candidate residual races were examined —
(1) *follow-up not complete before next command:* closed by `settleFollowUp` waiting on the captured
follow-up id; the next command is issued only after `run()` returns true.
(2) *actions reading state too early:* post-command state reads (`presetList`, `measurementList`,
`draftPresent()`, `q1StateJson()`) all follow a captured completion (+ settle) or their own `waitFor`
predicates; the Load-click leg's `waitFor(draftPresent)` is unchanged.
(3) *child timeout:* parent `waitForFinished(120000)` vs child internal waits (15 s per completion,
5 s settle-appear) — a genuine hang still fails loudly in the parent within 120 s; the falsifier run
completed in ~19 s. **No new test-only race found.** The harness is now strictly more robust than the
R4 state: the completion it waits for is the signal itself, not a poll of a supersede-able counter.

### Repeated runs — reviewer-executed (§5 for the full matrix)

- Host Qt 6.10.2: fresh slot standalone **3/3 PASS** (5,583 / 5,603 / 5,614 ms); full suite **41/41 ×2**
  (71,664 / 72,189 ms).
- Clean bookworm Qt 6.4.2 (fresh build dir `/tmp/q115-bookworm`, `CMAKE_BUILD_TYPE=Release`, bridge
  `/tmp/q1-cargo-bookworm/release/libzac009_qtbridge.a`): fresh slot standalone **3/3 PASS**
  (4,899 / 4,901 / 4,866 ms, +1 confirmation run 4,899 ms); full suite **41/41 ×3**
  (48,995 / 49,071 / 49,011 ms).
- **No flake in any run.** The R4 symptom (deterministic 6/6 standalone FAIL on bookworm) is gone.

---

## 3. Graph / channel integrity audit — PASS (re-confirmed unaffected)

Q1-14 touches only the QtTest harness (fresh-launch child capture/settle) and docs. No mapping
(`ChannelId`), decoder, response-model, canvas, QML, or production code changed (diff-verified above).
The R2 audit (§3 of `q1-review-r2.md`: H9≡H10 PEQ+r32 by fixture data, H1/H6/H9/H10 pairwise distinct,
single conversion point, frozen snapshot, empty absent traces) therefore stands.
**Graph/channel integrity audit verdict: PASS** (unchanged).

---

## 4. Falsifier — independently re-executed by the reviewer

The reviewer temporarily disabled the generation-0 bootstrap branch in `check_generation`
(`crates/zac009-qtbridge/src/q1.rs:1280`: `if state.snapshot_generation == 0` → `if false`),
built the mutated bridge into a scratch `CARGO_TARGET_DIR` (`/tmp/q115-falsifier-cargo`) and a scratch
Qt build (`/tmp/q115-falsifier-build` linked against it), and ran only the fresh slot on the host:

```
FAIL! : ... 'proc.exitCode() == 0' returned FALSE. (fresh child exit 1 ...)
QINFO : ... ZAC_Q111_RUST_GEN0_OK gen= 0
FAIL! : ... 'waitFor([&] { return h.backend.draftPresent(); }, 15000)' returned FALSE.
Totals: 2 passed, 1 failed   (parent FAILs on child exit 1)
```

Mutated → the slot **FAILs** (child asserts Rust gen 0, the Load click is refused with
`E_MISSING_GENERATION`, the draft never lands — exactly the FAIL the pre-Q1-11 harness could not produce).
Restored `q1.rs` verbatim from backup → md5 `6bda0558…2c1f` identical,
`git diff -- crates/` empty (0 lines), `git status` clean → fresh slot **PASS** (3 passed, 5,588 ms).
This independently confirms the worker's Q1-14 falsifier evidence and proves the follow-aware harness
genuinely exercises the Rust gen-0 child path: the capture/settle change did not weaken the guard,
the marker, or the parent checks. ✔

---

## 5. Evidence matrix — reviewer-run results (all at `81cb14a`)

| Gate / item | Command (reviewer-run) | Result |
|---|---|---|
| Rust fmt | `cargo fmt --all -- --check` | **clean** (exit 0) |
| Rust clippy | `cargo clippy --workspace --all-targets --offline -- -D warnings` | **clean** (exit 0) |
| Rust tests | `cargo test --workspace --offline` | **408 passed / 0 failed / 0 ignored** (reviewer-summed per-suite `test result` lines) |
| Python reference | `PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q` | **308 ran, OK (skipped=7)** |
| QtTest (host Qt 6.10.2) | `QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software apps/studio-qt/build/zac009-qt-tests …` | Fresh slot standalone **3/3 PASS** (5,583/5,603/5,614 ms) + 1 confirmation PASS. Full suite **41 passed / 0 failed / 0 skipped ×2** (71,664 / 72,189 ms). |
| QtTest (clean bookworm rebuild) | `docker exec q0-bookworm`: fresh `/tmp/q115-bookworm` (Qt **6.4.2**, `CMAKE_BUILD_TYPE=Release`, bridge `/tmp/q1-cargo-bookworm/release/libzac009_qtbridge.a`), offscreen run | Fresh slot standalone **3/3 PASS** (4,899/4,901/4,866 ms) + 1 confirmation PASS (4,899 ms). Full suite **41 passed / 0 failed / 0 skipped ×3** (48,995/49,071/49,011 ms). |
| R4-1 falsifier | reviewer mutation of `check_generation` (gen-0 branch → `if false`) in scratch `CARGO_TARGET_DIR=/tmp/q115-falsifier-cargo` + scratch Qt build `/tmp/q115-falsifier-build`; repo file restored (md5 `6bda0558…2c1f` identical, `git diff -- crates/` = 0 lines) | Mutated → fresh slot **FAIL** (child exit 1, draft never lands). Restored → **PASS**. Confirms worker's Q1-14 falsifier. Harness genuinely exercises gen-0 child. |
| Tauri untouched | `git diff 492e9ac..HEAD -- apps/studio/src-tauri apps/studio/src` | **empty (0 lines)** |
| Diff check | `git diff --check` | **clean** |
| Diff scope (Q1-14) | `git diff 1a7593d..81cb14a --stat`; `git diff --name-only … -- crates apps/studio-qt/qml apps/studio-qt/src` | **tests/docs only** (5 files); **no production/QML/crates change**. |
| Artifact hash/size | `sha256sum` + `stat` + `sha256sum -c` (from artifact dir) | Q1: **34,748,920 B, `f72109cb…1bf4` OK** (unchanged from Q1-12; no rebuild). Q0 original + Q0.1.0 copy: **33,761,784 B, `83d25d65…da5f` OK** ×2. Q0 preserved untouched. |
| Safety (re-confirmed) | source spot-check + 408-test run | Forbidden names still `E_H2_NOT_REQUESTED` (`q1.rs` reply advertising + dispatcher refusal; zero-A1 recording tests pass in the 408); `WritePolicy::ReadOnly` sessions unchanged (Q1-14 touches no production code); generation ≥1 strictness unchanged (falsifier + `q1NoStaleOverloadAfterReconnect` in both 41/41 suites). |
| Docs accuracy | Full read of `q1-14-harness-fix.md`; handoff/task-board/Q1-12-note diff read; prior-reviews touched-check | Counts (408 / 308 skipped=7 / 41) and artifact hash current; Q1-12's bookworm claim now carries the Q1-14 correction note (accurate, not a false PASS); handoff says re-review pending with `Q1 offline: PENDING independent review` governing (historical supervisor-draft phrasing, as noted in R4 — not a gate claim); prior reviews `q1-review.md`/`-r2`/`-r3`/`-r4` **untouched by Q1-14** (last committed at their own review commits; Q1-14's diff lists none of them). No false PASS anywhere. |

**Packaged smoke/screenshots:** not re-run by the reviewer — the artifact is byte-identical to the Q1-12
artifact whose `--appimage-extract-and-run --software` Xvfb smoke and 15+15 screenshots R4 verified
(hash equality is the evidence; re-running an identical binary would prove nothing new). This scoping is
explicit per the Q1-15 brief.

**NOT_RUN by reviewer (explicit):** normal GPU/default renderer (software forced throughout), Wayland
session (no plugin bundled), Gentoo desktop (owner checklist in `docs/q1-gentoo-acceptance.md` remains for
the owner), real USB HID / any real-device read (device access forbidden for this review), physical acoustic
performance, FUSE-mount launch (extract-and-run is the established fallback), old-host (glibc-2.35) runtime
(ABI verified statically in R4; artifact unchanged), Tauri test-suite execution (Tauri tree byte-unchanged
vs `492e9ac`), interactive clicks in the packaged GUI (covered at Rust/QtTest layers).

---

## 6. Safety regression verdict — PASS (re-verified, no new hole)

Q1-14 changes no production code, so the safety boundary is untouched by construction and re-verified by
the diff: the 14 forbidden names remain `E_H2_NOT_REQUESTED` with zero-A1 recording tests passing in the
408-test run; sessions remain `WritePolicy::ReadOnly`; generation ≥1 strictness is unweakened
(falsifier §4 + `q1NoStaleOverloadAfterReconnect` passing in both 41/41 suites); no network/telemetry
paths added; no license files changed. The child harness still never connects (`!connected()` asserted
after every flow) and still performs no hardware access. **Safety regression verdict: PASS.**

---

## 7. Known limitations / remaining PARTIAL & NOT_IMPLEMENTED (confirmed accurate)

Unchanged from R4 §7 (reviewer concurs; none of these blocks the offline gate):

- **PARTIAL (6):** crossover editing (cutoff Hz only); routing draft editing (conservative `0x00`/`0x64`
  only); preset rename/export/import/compare (no preset-vs-preset picker/three-way view); H1 full
  backup/export (0/15 real blocks); plan/apply/verify/restore (draft preview only); diagnostics export
  (bounded subset).
- **EVIDENCE_BLOCKED (5 rows):** band bypass; limiter/unknown r34–r36 controls; globals G0/G1/G2 editing;
  master-volume/source device effects; hardware writes & preset recall to device (single H2 gate).
- **NOT_IMPLEMENTED (3):** live capture/playback; Bluetooth control; Android build/runtime.
- Nominal-model caveats: Fs 48 kHz assumed-not-verified; BW→Q via evidence-derived octave mapping;
  crossover nominal Butterworth-2 magnitude only; TA raw INFERRED/provisional; SPL uncalibrated.
- Packaging caveats: no Wayland plugin; GLIBCXX floor unstated; unsigned private artifact; license set
  partial pending owner legal review.
- `preset_save` requires a connected snapshot (`E_NO_SNAPSHOT` offline) by design.

### Remaining Lows carried (non-blocking, per brief)

- **L4 (note-only, by design):** destructor wait / sync GUI-thread IO in `Backend` — unchanged, bounded by
  transport timeout; acceptable for the RC (as in R2/R3/R4).
- **L10 residual (cosmetic):** 1280×720 label clipping ("Reset vie…", timestamp) in shipped screenshots;
  content reachable/scrollable. Unchanged.
- **R3-L1 residual (Low, test hygiene):** the fresh-launch child drives `measurement_demo` by direct
  command rather than the DEMO button click (coverage of the Rust path identical; the
  `q1MeasurementDemoWorkflowAndDisabledLive` slot exercises the button-side flows on both targets).
  Note-only.
- **R4-L1 (Low, test robustness, non-blocking):** connected Rename/Compare QtTest relies on the
  synthetic-click `clicked()` fallback offscreen (`Q112_*_CLICK_FALLBACK`); the fallback invokes the
  identical QML handler and the test still asserts the renamed row and compare doc/label. Note-only.
- **R4-L2 (Low, cosmetic):** benign pre-existing `QWARN … Unable to assign [undefined] to bool` at
  `Main.qml:2962` (Auto EQ "Propose (selected)" `enabled` binding with no preview) inside passing tests.
  Harmless but noisy. Unchanged.

No new Low or higher finding was introduced by Q1-14. (Reviewer note, not a finding: the child harness now
leaves `FreshGuard::refresh` unused — dead test code, zero behavioral effect.)

---

## 8. Gates

### GATE-Q1-OFFLINE (§8): **PASS**

§8 PASS requires: verifiable mapping/graph audit ✅ (§3 PASS) · full supported workflow usable in
simulator/offline ✅ (R3-1 falsifier-verified in R4; R4-1 harness race now fixed and reviewer-verified by
repeated host + clean-bookworm 41/41 runs, §2/§5) · REAL read-only with valid provenance ✅ (§6) · all
critical tests pass ✅ (Rust 408/0, Python 308 skipped=7, QtTest 41/41 host + 41/41 clean bookworm ×3,
fmt/clippy/diff-check clean) · **independent review finds no unresolved blocking flaw ✅** (R4-1, the sole
open Medium at R4, is closed; only Lows remain, listed in §7) · packaged AppImage launches +
software-rendered functionality tested ✅ (R4-verified on the byte-identical artifact; hash re-verified
here) · documentation and parity matrix complete ✅ (no false PASS; Q1-12 note corrected; counts current).
Per the brief ("PASS only if no unresolved Blocker/High/Medium"), the gate passes. H1 physical export
pending does **not** block an offline PASS (§8) — it is not part of the PASS rationale.

### GATE-Q1-OWNER (§9): **PENDING_OWNER**

Never PASS by reviewer. Owner checklist (unchanged from `docs/q1-gentoo-acceptance.md`; still required
before any merge/release/tag/sign):

1. Verify checksum (`sha256sum -c`), launch Q1 AppImage on Gentoo in normal and `--software` renderers;
   compare responsiveness/UI at actual screen size.
2. Simulator/offline workflow: tuning H1/H6 distinct curves, routing, TA, preset save → relaunch → load
   (**including load before any connect — the R2-1/R3-1 scenario**), preset Rename + Compare vs snapshot,
   DEMO measurement / Auto EQ proposal, undo.
3. REAL: confirm `0483:5750`, firmware `MLPH-EV1.03`, no simulator fallback; REAL draft edits change
   preview only, device untouched.
4. H1 full 15-block read-only export + comparison (only if owner authorizes); keep Q0.1.0 as rollback
   until owner accepts.

### H1 / H2

- **H1 real device:** Q0 connection/firmware `MLPH-EV1.03` owner-confirmed (Q0-06). Q1 full 15-block
  export **PENDING_OWNER (0/15 captured)** — tooling/simulator-verified only. This offline PASS does not
  complete, imply, or substitute for H1.
- **H2 physical writes:** **NOT_REQUESTED**. No hardware write, reset/power-cycle, debug attach, UART
  injection, flashing, or EEPROM mutation was performed or is authorized by this review. H2 remains a
  separate, later owner authorization.
- **Parity:** 16 IMPLEMENTED / 6 PARTIAL (7,11,16,17,18,24) / 5 EVIDENCE_BLOCKED (9,25,26,27,30) /
  3 NOT_IMPLEMENTED (21,28,29) = 30 (unchanged).

### No-overclaim statement

This PASS is an **offline-evidence** verdict only: the Q1 offline gate criteria of task §8 are met on the
host and clean-bookworm targets with the artifact byte-identical to the R4-verified Q1-12 build. It is not
a hardware validation, not an owner acceptance (`GATE-Q1-OWNER` stays `PENDING_OWNER` until the owner
runs `docs/q1-gentoo-acceptance.md`), and not a merge/release authorization — no merge, release,
publication, tagging, or signing may proceed until the owner completes the §9 checklist. H1's 15-block
export remains `PENDING_OWNER (0/15)` and H2 remains `NOT_REQUESTED` under separate authorization.

---

*End of Q1 re-review R5. Files written by this review: this report (`docs/architecture/q1-review-r5.md`) and the Q1-15 task-board row. No production code, tests, or other docs were modified (the temporary falsifier mutation was restored byte-identical; `git status` clean apart from this review's two files).*
