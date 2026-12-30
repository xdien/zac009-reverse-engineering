# Q1-09 — Fix R2-1 fresh-launch generation regression + R2-L1/L2/L3, rebuild Q1 AppImage

Date: 2026-12-30 · Branch: `feature/qt-qml-frontend` · Base: `4c78c84` (Q1-08 re-review FAIL)
Authority: `docs/architecture/q1-review-r2.md` (one Medium R2-1 + three Lows; all prior findings verified fixed).
Scope: offline only. No hardware/USB/HID access, no physical writes, no Tauri
changes, no publish/tag/sign/merge, no push. `q1-review.md` and
`q1-review-r2.md` preserved untouched.

**Verdict wording:** Q1-09 remediation is complete and ready for independent
re-review. **No re-review PASS is claimed.** The Q1-08 `FAIL` remains the
historical verdict until a reviewer re-runs the gates.

## Artifact

| Item | Value |
|---|---|
| File | `ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage` |
| Delivered path | `/home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage` (+ `.sha256`) |
| Size | **34,744,824 bytes** |
| SHA-256 | `4484f2a4e3264e2e3776046a2df304f8f75c31e19354d0790c8a05e735f10cd3` |
| Supersedes | Q1-07 artifact 34,744,824 B / `d0c291289d981a14c8218b1ce29c7d0e53c59c41606f88b456a4a90aa9b5c8d9` (same size, different bytes — must not be used for verification) |
| Build | bookworm container `q0-bookworm`, Qt 6.4.2, cargo 1.101.0, fresh `build-release` via `scripts/build-appimage.sh …/dist-q1` |
| Bundle checks | GLIBC max **2.35** (`readelf -V` sweep of extracted bundle); platforms xcb/offscreen/minimal (no Wayland plugin — XWayland on Wayland hosts); QtQuick.Dialogs module present; `ldd` with bundled `LD_LIBRARY_PATH`: **0 missing**; binary strings contain the Q1-09 bootstrap text; bundled `Main.qml` contains the R2-L1 guard |
| Q0 preservation | `ZAC-Studio-Qt-x86_64.AppImage` and `ZAC-Studio-Qt-Q0.1.0-x86_64.AppImage` both still SHA-256 `83d25d657d916d6f195075727fe4cfa1deecf3c4f216edb2606338e3a7ebda5f` — untouched |

Provenance: the delivered file is the container build in
`apps/studio-qt/dist-q1/` (git-ignored), copied to the Downloads directory;
`sha256sum -c` passes on the delivered sidecar. Rebuilds reproduce
**behavior, not byte-identical binaries** (Q1-07 L6).

## Finding matrix

| Finding | Fix (location) | Test evidence | Status |
|---|---|---|---|
| **R2-1** (Medium) fresh-launch offline mutating commands refused `E_MISSING_GENERATION` | `check_generation` (`crates/zac009-qtbridge/src/q1.rs`): when `snapshot_generation == 0` (never-connected/offline-only state), absent/zero `expected_generation` is accepted as the explicit bootstrapped generation; any nonzero mismatch → `E_STALE_GENERATION`. When `snapshot_generation >= 1` the strict Q1-07 rule is unchanged (absent/zero → `E_MISSING_GENERATION`, mismatch → `E_STALE_GENERATION`). No C++/QML change needed; semantics documented in `docs/architecture/q1-02-backend-api.md`. An offline-loaded draft carries `source_generation 0`; a later connect clears it and bumps the generation, so connected stale protection is unaffected. Offline flows never bump the generation. | Rust `fresh_state_generation_zero_offline_flows_succeed`: `preset_load` (absent/zero/helper), `preset_import`, `measurement_demo`, `measurement_import_csv` succeed at generation 0; nonzero wrong → stale; after connect/disconnect `>= 1` strict absent/zero → missing, stale unchanged. QtTest `q1FreshLaunchOfflineFlowsAtGenerationZero`: fresh QML/Backend (never connected) — Presets Load click lands a draft, DEMO measurement loads, `preset_import` succeeds, still disconnected. **CORRECTED by Q1-11 (R3-1):** as written at Q1-09 this test seeded via a connected Backend in-process, so it did NOT execute at Rust generation 0 and proved nothing at the Qt layer (the R2-1 product fix itself was and remains probe-verified at the Rust layer: regression test + R3 reviewer probe). The repaired Q1-11 two-mode test (child process, Rust-gen-0 guard via `requestQ1State`, falsifier-verified) is the Qt-layer evidence — see `q1-11-fresh-test-evidence.md`. `lifecycle_connect_snapshot_disconnect_and_stale_generation` updated to assert the new `E_NO_DRAFT` reason path (draft check, fail-closed either way) | FIXED |
| **R2-L1** (Low) close-confirm relies on `Qt.quit()` bypassing `onClosing` | `Main.qml` `onClosing`: veto condition now `backend.dirtyCount > 0 && root.pendingDiscardAction !== "close"` — a close whose discard was already confirmed is allowed through instead of reopening the dialog forever. `Qt.quit()` path unchanged | QtTest `q1CloseConfirmAllowsConfirmedClose`: first close vetoed + dialog opens (`pendingDiscardAction == "close"`); confirmed close is not re-vetoed/re-armed | FIXED |
| **R2-L2** (Low) `disconnect` command comment overclaims | Comment at the `disconnect` dispatch arm corrected: a stale nonzero expectation **is** refused at the Q1 layer (`E_STALE_GENERATION`); the UI disconnect path uses the Q0 disconnect on the worker (`backend.cpp requestDisconnect`), not this command. Behavior unchanged | Doc-only; no behavior change | FIXED |
| **R2-L3** (Low) handoff stale counts + artifact wording | `docs/q1-handoff-report.md` pending-review sentence updated to current counts (Rust 407, Python 308 skipped=7, QtTest 40/40 host+bookworm); artifact block updated to the Q1-09 hash/size with supersession note; tests/review lines updated; this file added; `q1-05-release-report.md` banner + task-board Q1-09 row updated | Docs review (this pass) | FIXED |

## Verification (Q1-09 gates, re-run this pass)

| Gate | Result |
|---|---|
| Rust fmt | `cargo fmt --all -- --check` clean |
| Rust clippy | `cargo clippy --workspace --all-targets --offline -- -D warnings` clean |
| Rust tests | `cargo test --workspace --offline` **407 passed / 0 failed** (406 + 1 Q1-09 fresh-state regression; one existing assertion updated for the semantics change) |
| Python reference | `PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q` — **308 ran, OK (skipped=7)** |
| QtTest (host Qt 6.10.2) | offscreen/software: **40 passed / 0 failed / 0 skipped** (38 + 2 Q1-09: fresh-launch offline flows, close-confirm guard; one pre-existing hardcoded measurement-id assumption in `q1MeasurementDemoWorkflowAndDisabledLive` made order-robust) |
| QtTest (clean bookworm rebuild, Qt 6.4.2) | fresh `/tmp/q1-09-build` in `q0-bookworm`: **40 passed / 0 failed** |
| Tauri untouched | `git diff 492e9ac -- apps/studio/src-tauri apps/studio/src` empty |
| Diff check | `git diff --check` clean |
| Artifact | Q1: **34,744,824 B, `4484f2a4…10cd3`** (`sha256sum -c` OK on delivered sidecar); Q0 original + Q0.1.0 copy: **33,761,784 B, `83d25d65…da5f`** preserved untouched |
| Package inspection | `--appimage-extract`: max **GLIBC_2.35** over bundled ELFs; `ldd` **0 missing**; platforms xcb/offscreen/minimal; binary strings contain the Q1-09 bootstrap text; bundled `Main.qml` contains the R2-L1 `pendingDiscardAction !== "close"` guard |
| Packaged run | Xvfb + `QT_QUICK_BACKEND=software`, isolated HOME/XDG, `--appimage-extract-and-run --software`: fresh launch alive, disconnected default correct (`Source: DISCONNECTED`, APPLY-blocked badge, no QML errors), 125 KB non-blank capture. Interactive preset-load/DEMO clicks in the packaged GUI NOT_RUN (offscreen synthetic clicks did not reliably dispatch in this environment); the identical flows were QtTest-proven against the real backend/QML **as of the Q1-11 repair** (at Q1-09 the named test did not run at Rust generation 0 — R3-1; see the R2-1 row correction above) |

## Known limitations / remaining

- Unchanged from Q1-07/Q1-08: nominal-model curves only, Fs 48 kHz assumed,
  TA raw provisional/inferred, live capture NOT_IMPLEMENTED, no Wayland
  plugin bundled, normal GPU renderer NOT_RUN, unsigned private artifact,
  license decision pending owner legal review.
- `preset_save` still requires a connected snapshot by design
  (`E_NO_SNAPSHOT` offline) — snapshots are device truth; offline flows
  fixed by R2-1 are load/import/measurement, which never needed a session.
- Packaged screenshots not regenerated (UI pixels unchanged by this pass;
  the only QML change is the `onClosing` guard condition).

## Gates

- **GATE-Q1-OFFLINE: PENDING independent re-review.** No PASS is claimed by
  this remediation. The Q1-08 FAIL (single Medium R2-1) is addressed by the
  fix above; a focused re-check of R2-1 + the affected suites suffices.
- **GATE-Q1-OWNER: PENDING_OWNER** (never PASS by implementer; Gentoo
  checklist in `docs/q1-gentoo-acceptance.md`, including the R2-1 scenario:
  preset load before any connect).

H1 full 15-block export remains **PENDING_OWNER** (0/15). H2 remains
**NOT_REQUESTED** (Rust-refused `E_H2_NOT_REQUESTED`, zero A1 frames).
