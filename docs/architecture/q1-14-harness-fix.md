# Q1-14 — R4-1 harness fix (test-only): fresh-launch child tolerates QML auto-follow supersede

**Scope:** test-only. One file changed (`apps/studio-qt/tests/test_backend.cpp`,
fresh-launch child harness only). No production code, no QML, no AppImage
rebuild. Artifact unchanged: **34,748,920 B,
SHA-256 `f72109cb0dbfe790d51424ed7fe3e6571f47c29ecdc108a798838dfe1fa81bf4`**
(re-verified after this change). Base `1a7593d`; fix for the Medium R4-1 in
`docs/architecture/q1-review-r4.md` §2. **No gate PASS is claimed — independent
re-review pending.** Test count unchanged: **41** (no slot added/split/skipped).

## Root cause (R4-1)

The fresh-launch child `run()` waited for exact
`lastCompletedRequestId() == id` with a 20 ms poll. Backend is
single-outstanding (`backend.cpp`: a second `q1Command` supersedes the
outstanding id; superseded replies are dropped). On a successful mutating
command the QML `onQ1CommandFinished` handler (`Main.qml:289-294`) immediately
issues an auto-follow (`preset_list` after `preset_save`/`preset_delete`/
`preset_rename`/`preset_import`; `measurement_list` after
`measurement_demo`/`measurement_delete`/`measurement_import_csv`/
`measurement_import_wav`). On Qt 6.4.2 that follow-up is issued before the
child's next poll tick, so `lastCompletedRequestId` jumps past the mutating
id to the follow-up id and `run()` timed out after 15 s on
`measurement_demo`/`preset_rename` even though Rust succeeded. Host Qt 6.10.2
polls raced favourably (41/41); clean bookworm Qt 6.4.2 replayed 40/41,
deterministically (reviewer R4: 6/6 standalone FAIL).

## Fix (harness only)

In the fresh child (`q1FreshLaunchOfflineFlowsAtGenerationZero`, child mode):

- A single functor `QObject::connect` on
  `Backend::q1CommandFinished(requestId, command, ok, errorCode,
  errorMessage, responseJson)` captures every completion into
  `QMap<quint64, CapturedCompletion>` keyed by request id. The signal is
  emitted once per accepted completion with its own id — capture cannot lose
  a mutating completion to a supersede that happens afterwards.
- `run(json)` parses the expected command name from the request JSON, issues
  the command, and waits for the captured entry for **that id + command**
  (`waitForCompletion`). It asserts captured `ok` and empty captured error
  code (stored in `lastRunErrorCode`/`lastRunErrorMessage`); `run()` returns
  false with a `qWarning` diagnostic (`Q114_RUN_TIMEOUT`/`Q114_RUN_ERROR`/
  `Q114_FOLLOWUP_TIMEOUT`) on timeout or error.
- After a successful completion of a command that triggers a QML auto-follow
  (`preset_save`/`preset_delete`/`preset_rename`/`preset_import`/
  `measurement_demo`/`measurement_delete`/`measurement_import_csv`/
  `measurement_import_wav`), `settleFollowUp` waits for the follow-up
  (`preset_list`/`measurement_list`) completion captured by the same map
  before returning, so the next command never supersedes a still-pending
  follow-up. Non-follow commands (incl. `get_state`) settle immediately.
- `requestQ1State(0)` gen-0 re-reads (`assertGen0`, initial guard) use the
  same captured-completion path (`get_state` command name; the reply's
  `command` field is `get_state`).
- Where the child asserted `h.backend.lastErrorCode()` after `run()`, it now
  asserts the **captured** error of the intended command
  (`lastRunErrorCode`/`lastRunErrorMessage`). No assertion was weakened and
  no leg was skipped: direct-file seed, child-process isolation, QML Load
  click (+ synthetic-click fallback), DEMO/CSV/import/rename/delete legs,
  the Rust generation-0 guard before/after each flow
  (`requestQ1State(0)` + `rustGenerationFromStateJson == 0`), the
  `ZAC_Q111_RUST_GEN0_OK` marker, and the parent marker/exit/no-`FAIL!`
  checks are all unchanged.
- Note: `Backend::busy()` is the Q0 transport flag; Q1 completion state is
  tracked by `m_q1Busy` internally with no public getter. Settle therefore
  uses captured follow-up completions rather than `busy()` (read-only
  production surface preserved — no new getter was added).

## Repeated-run evidence (exact)

Host Qt 6.10.2 (`apps/studio-qt/build`, debug bridge):

```
QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
  apps/studio-qt/build/zac009-qt-tests q1FreshLaunchOfflineFlowsAtGenerationZero
# 3 consecutive standalone runs: PASS (3 passed, 0 failed) each
QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
  apps/studio-qt/build/zac009-qt-tests
# 2 full runs: Totals: 41 passed, 0 failed, 0 skipped (70,697 ms / 71,421 ms)
```

Clean bookworm Qt 6.4.2 (`q0-bookworm` container, fresh build dir
`/tmp/q1-14-bookworm`, `CMAKE_BUILD_TYPE=Release`, bridge
`/tmp/q1-cargo-bookworm/release/libzac009_qtbridge.a`):

```
cmake -S /src/apps/studio-qt -B /tmp/q1-14-bookworm -G Ninja \
  -DCMAKE_BUILD_TYPE=Release \
  -DZAC_Q0_BRIDGE_LIB=/tmp/q1-cargo-bookworm/release/libzac009_qtbridge.a
cmake --build /tmp/q1-14-bookworm --target zac009-qt-tests --parallel
# fresh slot standalone: 3 consecutive PASS (4,886 / 4,907 / 4,908 ms)
# full suite: 41 passed, 0 failed x3 (48,347 / 48,418 / 48,479 ms)
```

No flake observed in any run. (A single intermediate build error during
development — an accidental global replace that also rewrote other tests'
identical `run` lambdas — was detected by the compiler, reverted to verbatim
from `HEAD`, and the final diff is confined to the fresh-launch child region
plus `#include <QMap>`; verified by `git diff` hunks.)

## Falsifier (gen-0 guard still bites)

Temporarily disabled the generation-0 bootstrap branch in `check_generation`
(`crates/zac009-qtbridge/src/q1.rs`: `if state.snapshot_generation == 0` →
`if false`), built the mutated bridge into a scratch `CARGO_TARGET_DIR`
(`/tmp/q114-falsifier-cargo`) and a scratch Qt build
(`/tmp/q114-falsifier-build`), ran only the fresh slot on the host:

```
FAIL! : ... 'proc.exitCode() == 0' returned FALSE. (fresh child exit 1 ...)
QINFO : ... ZAC_Q111_RUST_GEN0_OK gen= 0
FAIL! : ... 'waitFor([&] { return h.backend.draftPresent(); }, 15000)' returned FALSE.
Totals: 2 passed, 1 failed
```

Restored `q1.rs` verbatim (md5 `6bda0558…2c1f` identical,
`git diff -- crates/` empty) → fresh slot **PASS** (3 passed). The captured-
completion harness still FAILs when the Rust gen-0 branch is removed: the
guard, marker, and parent checks were not weakened.

## Other gates (unchanged)

- Rust: `cargo fmt --all -- --check` clean; `cargo clippy --workspace
  --all-targets --offline -- -D warnings` clean; `cargo test --workspace
  --offline`: **408 passed / 0 failed**.
- Python: **308 tests, OK (skipped=7)**.
- Tauri diff vs `492e9ac`: empty. `git diff --check`: clean.
- Artifact: **34,748,920 B, `f72109cb…1bf4` — unchanged** (no rebuild).
  Q0 untouched.
- Prior review docs (`q1-review*.md`) untouched.

**Status:** R4-1 harness repair complete; independent re-review pending.
No PASS claim. H1 PENDING_OWNER (0/15), H2 NOT_REQUESTED.
