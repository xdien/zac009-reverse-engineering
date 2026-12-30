# Q1-11 — Fix R3-1 (test-only evidence validity): fresh-launch QtTest genuinely executes at Rust generation 0

Date: 2026-12-30 · Branch: `feature/qt-qml-frontend` · Base: `e34912e` (Q1-10 R3 re-review, GATE-Q1-OFFLINE FAIL on evidence-validity Medium R3-1)
Authority: `docs/architecture/q1-review-r3.md` §2/R3-1.
Scope: **test-only.** No production code change (the temporary falsifier
mutation below was reverted and is not committed), no AppImage rebuild —
the delivered artifact is byte-identical to Q1-09. No hardware/USB/HID;
no Tauri edits; no push/publish/tag/sign/merge. `q1-review.md`,
`q1-review-r2.md`, `q1-review-r3.md` untouched.

**No PASS is claimed.** Independent re-review of R3-1 is pending.

## The defect (R3-1, recap)

The Q1-09 test `q1FreshLaunchOfflineFlowsAtGenerationZero` seeded a preset
through a **connected** `Backend` in the same process (`test_backend.cpp`
former `:607-608`). The Rust bridge is a process-global singleton and every
connect bumps its monotonic generation, so the "fresh" harness ran at Rust
generation ≥1; its only generation assert read the **C++ display copy**
(reset to 0 by `clearQ1DisplayedState`), and the green result observed the
seed's own shared state. Reverting the Q1-09 generation-0 acceptance branch
would still have passed — the R3 reviewer's connect-then-fresh two-function
run passed both functions, which is irreconcilable with a true gen-0
assertion. The product fix itself was probe-verified by the R3 reviewer;
only the Qt-layer evidence was unsound.

## The repair (test-only)

`apps/studio-qt/tests/test_backend.cpp`,
`q1FreshLaunchOfflineFlowsAtGenerationZero` is now a two-mode slot:

- **Parent mode** (the normal suite process): never connects anything.
  It creates a unique temp preset dir, writes a schema-valid preset file
  **directly** (`fresh-seed.json`; zero-filled raw blocks —
  `schema_version` 1, `record_kind` `zac009.qt-preset.v1`,
  `protocol_version` 1, bank03 5×288 B / bank04 10×296 B / globals 24 B,
  per-block and per-bank SHA-256 entries exactly as
  `validate_preset_record` in `crates/zac009-qtbridge/src/q1.rs`
  requires), then spawns this same binary as a child process with
  `ZAC_QT_FRESH_CHILD=1`, `ZAC_QT_PRESET_DIR=<dir>`,
  `ZAC_QT_FRESH_PRESET_JSON=<seed text>` in its environment (set before
  the child's bridge initializes), selecting **only this slot**. The
  parent requires the child's `ZAC_Q111_RUST_GEN0_OK` stdout marker,
  exit code 0, and no `FAIL!` in the child's output.
- **Child mode**: a genuinely fresh process whose Rust bridge starts at
  generation 0. Before any mutating command it calls
  `requestQ1State(0)` (read-only; must not bump the generation) and
  asserts the **Rust** `snapshot_generation == 0` parsed from the Q1
  state JSON — failing loudly with a clear message if this process were
  ever not gen-0-clean. It then drives, still disconnected:
  `preset_list` (read-only) → asserts the seeded `fresh-seed` id is
  listed → clicks the real QML Presets **Load button** (`presetLoad_0`;
  synthetic-click fallback to `clicked()` invocation, the established
  offscreen pattern) → asserts a draft landed with
  `source_snapshot_generation == 0` → `measurement_demo` (the exact
  command the DEMO button sends; the button's back-to-back
  `measurement_list` supersedes it through the single-outstanding
  channel — R3-L1, unchanged) + `measurement_list` +
  `measurement_import_csv` → `preset_import` (seeded text, new id) →
  `preset_rename` (Rust contract `new_name`/`new_preset_id`) →
  `preset_delete`. After **every** mutating flow it re-reads state and
  asserts Rust generation is still 0, and asserts the Backend never
  connected. No connected seed exists anywhere in this path (parent or
  child); the earlier Q0 slots in the parent process connect freely —
  irrelevant, because the proof runs in the child.

`apps/studio-qt/CMakeLists.txt` additionally registers a
`zac009-qt-fresh-launch` CTest entry that runs only this slot in a fresh
process (duplicate coverage of the in-suite child spawn is intentional).

### Incidental finding (not fixed here — test-only task)

The QML Rename button sends `{preset_id, name}` but `cmd_preset_rename`
requires `new_name`; the button path fails `E_VALIDATION` at any
generation. Noted in the test comment; a production fix is out of Q1-11
scope and flagged for the reviewer/owner.
**Q1-12 update (2026-12-30):** fixed — the button now sends `new_name`,
with a connected QtTest (`q1PresetRenameAndCompareButtons`) clicking the
real button; see `q1-12-ui-arg-fixes.md`. The gen-0 assertions in this
document are unchanged.

## Falsifier proof (required by R3-1)

Exact mutation (temporary, **not committed**): in
`crates/zac009-qtbridge/src/q1.rs` `check_generation`, remove the
`snapshot_generation == 0` bootstrap branch so absent/zero
`expected_generation` at generation 0 falls into the strict ≥1 refusal —
i.e. pre-Q1-09 behaviour. Rebuild the bridge into the target dir the Qt
build actually links (`CARGO_TARGET_DIR=/tmp/q0-cargo`, per
`scripts/build.sh` / `CMakeCache.txt` `ZAC_Q0_BRIDGE_LIB`), relink
`zac009-qt-tests`, run only the fresh slot:

```
FAIL!  : TestBackend::q1FreshLaunchOfflineFlowsAtGenerationZero()
         'proc.exitCode() == 0' returned FALSE. (fresh child exit 1 ...)
QINFO  : ... ZAC_Q111_RUST_GEN0_OK gen= 0
FAIL!  : TestBackend::q1FreshLaunchOfflineFlowsAtGenerationZero()
         'waitFor([&] { return h.backend.draftPresent(); }, 15000)' returned FALSE.
Totals: 2 passed, 1 failed
```

The child saw Rust generation 0, the Load click was refused (draft never
landed), child exit 1, parent FAIL. Branch restored verbatim
(`git diff -- crates/` empty afterwards), bridge rebuilt, relinked →
standalone fresh slot **PASS** (3 passed incl. init/cleanup), child marker
`ZAC_Q111_RUST_GEN0_OK gen= 0` present. This is the falsifier the old
test could not produce.

## Reviewer repro order (R3-1: connect test, then fresh test, one process)

```
zac009-qt-tests channelSelectionSwitchesResponseAndGeneration \
                q1FreshLaunchOfflineFlowsAtGenerationZero
→ 4 passed, 0 failed  (parent connects first; the child is a separate
  gen-0 process, so the proof is order-independent by construction)
```

The in-process guard (child asserts Rust gen 0 before any mutation and
fails loudly otherwise) covers the direct-invocation case; the full
suite needs no ordering assumption because the gen-0 execution is in the
child process.

## Verification (Q1-11 gates, re-run this pass)

| Gate | Result |
|---|---|
| Rust fmt | `cargo fmt --all -- --check` clean |
| Rust clippy | `cargo clippy --workspace --all-targets --offline -- -D warnings` clean |
| Rust tests | `cargo test --workspace --offline` **407 passed / 0 failed** (unchanged; incl. `fresh_state_generation_zero_offline_flows_succeed` at `q1_service.rs:1990`) |
| Python reference | **308 ran, OK (skipped=7)** |
| QtTest (host Qt 6.10.2) | full suite **40 passed / 0 failed / 0 skipped**; fresh slot standalone PASS (~5.4 s incl. child); `ctest -R fresh` PASS |
| QtTest (clean bookworm Qt 6.4.2) | fresh `/tmp/q1-11-build` in `q0-bookworm` via `scripts/build.sh` (cargo `/usr/local/cargo/bin/cargo`): **40 passed / 0 failed**; `ctest -R fresh` PASS |
| Falsifier | mutated bridge → fresh slot FAIL (child exit 1, draft never lands); restored → PASS (see above) |
| Repro order | connect slot then fresh slot in one parent process: PASS/PASS (child isolation) |
| Tauri untouched | `git diff 492e9ac..HEAD -- apps/studio/src-tauri apps/studio/src` empty (0 lines) |
| Diff check | `git diff --check` clean |
| Production diff | **none** — `git diff` touches only the Qt test, `apps/studio-qt/CMakeLists.txt` CTest registration, and docs |
| Artifact | **unchanged**: 34,744,824 B, SHA-256 `4484f2a4e3264e2e3776046a2df304f8f75c31e19354d0790c8a05e735f10cd3` (delivered file and `dist-q1/` copy re-verified this pass; no rebuild) |

QtTest count is unchanged (**40**): the fresh-launch coverage was
repaired in place, not added. (The extra `zac009-qt-fresh-launch` CTest
entry re-runs the same slot in a fresh process; it is not a 41st QtTest
slot.)

## Honest wording corrections (R3-L2)

- `q1-09-fresh-generation.md`: the Q1-09 QtTest evidence line for R2-1 is
  now annotated: as written at Q1-09 it did **not** execute at Rust
  generation 0 (R3-1); the repaired Q1-11 two-mode test (child process,
  Rust-gen-0 guard, falsifier-verified) is the Qt-layer evidence. The
  Q1-09 packaged-GUI click-through remains `NOT_RUN` (unchanged).
- The Q1-09 claim "the identical flows are QtTest-proven against the real
  backend/QML" is corrected accordingly: at Q1-09 they were proven at the
  Rust layer only (regression test + R3 reviewer probe); the Qt-layer
  proof exists as of Q1-11.

## Gates

- **GATE-Q1-OFFLINE: PENDING independent re-review.** No PASS is claimed
  by this repair. R3-1 is addressed test-only; a focused re-check of the
  fresh-launch test (+ falsifier re-run) suffices.
- **GATE-Q1-OWNER: PENDING_OWNER** (unchanged; Gentoo checklist incl.
  preset load before any connect).

H1 full 15-block export remains **PENDING_OWNER** (0/15). H2 remains
**NOT_REQUESTED**.
