# Q1 — Handoff report (offline gate PASS; owner acceptance PASS owner-reported)

**Supervisor note:** after the Q1-06…Q1-14 remediation/re-review rounds,
the independent final re-review Q1-15 (`docs/architecture/q1-review-r5.md`,
commit `1e45df0`, at `81cb14a` + test-only harness fix) recorded
**GATE-Q1-OFFLINE PASS** on the unchanged artifact below. The owner then
reported on 2026-12-30 (`docs/q1-owner-acceptance.md`) that the app ran on
Gentoo, connected to the real device and read parameters without writing:
**GATE-Q1-OWNER PASS (owner-reported)**. H1 full 15-block export remains
PENDING_OWNER (0/15); H2 NOT_REQUESTED. Earlier review verdicts remain
historical in their own untouched documents.

```
Q1 implementation: PASS (offline scope only — independent Q1-15 PASS;
                     owner acceptance PASS owner-reported)
Graph/channel integrity audit: PASS (offline) — Q1-01: mapping correct,
  no off-by-one/stale-selection; similar Q0 graphs = legitimate fixture
  equality (H9≡H10, H7≡H8 PEQ+r32 byte-identical, all gains 0 dB);
  Q0 PEQ-only JS graph replaced by Rust nominal combined traces with
  cutoff markers/excluded metadata. Evidence: docs/architecture/q1-01-audit-response.md,
  crates/zac009-analysis/src/response.rs, crates/zac009-qtbridge/tests/q1_audit.rs.
  Real-device confirmation remains H1 (below).
Q1 offline: **PASS** — independent Q1-15 final re-review at 81cb14a
  (docs/architecture/q1-review-r5.md, commit 1e45df0): Rust 408/0,
  Python 308 skipped=7, QtTest 41/41 host Qt 6.10.2 + 41/41 clean
  bookworm Qt 6.4.2 (repeated runs, no flake; fresh slot 3/3 each),
  falsifier FAIL→PASS, artifact f72109cb…1bf4 unchanged, Q0 preserved;
  remaining findings Lows only (L4 note-only, L10 cosmetic, R3-L1,
  R4-L1, R4-L2); NOT_RUN: GPU/Wayland/Gentoo/real HID/FUSE-mount.
Q1 owner acceptance: PASS (owner-reported 2026-12-30 —
  docs/q1-owner-acceptance.md: app ran on Gentoo, connected to real device,
  read parameters, no write; §3 checklist not enumerated line-by-line).
H1 real device: connection/read owner-indicated; formal 15-block export
  PENDING_OWNER — tooling/schema ready and simulator-verified
  (docs/q1-h1-export-guide.md); 0/15 real blocks captured; outstanding =
  the full authorized 15-block read-only export (group 03 x5 + group 04
  x10, slot 0) + raw/decoded/GUI comparison for H9, H10 and a main channel.
H2 physical writes: NOT_REQUESTED (Rust-refused E_H2_NOT_REQUESTED, zero A1)
Feature parity: 16 IMPLEMENTED / 6 PARTIAL (rows 7,11,16,17,18,24) /
  5 EVIDENCE_BLOCKED (rows 9,25,26,27,30) / 3 NOT_IMPLEMENTED
  (rows 21,28,29) = 30 capability rows vs Tauri Phase 0-6 (Q1-07 High-3
  recount); live capture/
  playback NOT_IMPLEMENTED, Bluetooth/Android NOT_IMPLEMENTED, all
  device writes EVIDENCE_BLOCKED (H2); crossover family/slope, routing
  mode, limiter/unknown records, globals, band bypass unsupported with
  reasons. Detail: docs/architecture/q1-04-parity.md.
AppImage: /home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage,
  34,748,920 bytes,
  SHA256 f72109cb0dbfe790d51424ed7fe3e6571f47c29ecdc108a798838dfe1fa81bf4
  (Q1-12 rebuild; supersedes the Q1-09 artifact 34,744,824 B /
  4484f2a4…10cd3, which superseded the Q1-07 artifact
  34,744,824 B / d0c29128…c8d9 and the Q1-05 artifact 34,740,728 B /
  d9ce6f17…be95 — see docs/architecture/q1-05-release-report.md banner and
  docs/architecture/q1-09-fresh-generation.md)
Q1-07 remediation: Q1-06 review findings fixed (2 High code, 1 High docs,
  6 Medium, Lows L1–L3/L5–L10; L4 note-only). Q1-06 verdict remains the
  historical FAIL in docs/architecture/q1-review.md (untouched); an
  independent RE-REVIEW of Q1-07 is pending — no re-review PASS is claimed.
  Finding→fix/test/commit matrix: docs/architecture/q1-07-remediation.md.
Q1-09 remediation (R2-1 + R2-L1/L2/L3): fresh-launch generation-0 offline
  flows fixed in check_generation; close-confirm hardened; disconnect
  comment corrected; counts/artifact updated. Q1-08 verdict remains FAIL
  (historical, q1-review-r2.md untouched); independent RE-REVIEW of Q1-09
  is pending — no re-review PASS is claimed.
  Detail: docs/architecture/q1-09-fresh-generation.md.
Q1-10 re-review: GATE-Q1-OFFLINE FAIL on one new Medium R3-1 (evidence
  validity, test-only; R2-1 product fix probe-verified) — historical in
  docs/architecture/q1-review-r3.md (untouched).
Q1-11 remediation (R3-1, test-only): fresh-launch QtTest rewritten as a
  two-mode child-process proof at true Rust generation 0 (direct preset
  file seed, no in-process connect; Rust-gen-0 guard via requestQ1State;
  revert-falsifier FAIL→PASS recorded); NO production change, NO AppImage
  rebuild — artifact unchanged (34,744,824 B, 4484f2a4…10cd3). Counts
  unchanged: Rust 407, Python 308 skipped=7, QtTest 40 host + 40 bookworm.
  Independent RE-REVIEW of Q1-11 is pending — no re-review PASS is claimed.
  Detail: docs/architecture/q1-11-fresh-test-evidence.md.
Q1-12 remediation (real QML->Rust arg mismatches): Rename button sent
  `name` (Rust requires `new_name`) — fixed in QML; `preset_compare`
  reserved `"snapshot"`/`"draft"` references implemented in Rust
  (E_NO_SNAPSHOT/E_NO_DRAFT offline, generation-independent, read-only)
  plus the previously-unassigned `presetCompareDoc` now displayed;
  systematic audit of every q1Cmd/typed helper call found + fixed the
  measurement DEMO/Delete back-to-back double-send supersede (single-
  outstanding replies were dropped). New QtTest
  q1PresetRenameAndCompareButtons clicks the real Rename/Compare
  buttons; Rust 408, QtTest 41 host + 41 bookworm; AppImage rebuilt
  (34,748,920 B, f72109cb…1bf4). Independent RE-REVIEW of Q1-12 is
  pending — no PASS is claimed. Detail:
  docs/architecture/q1-12-ui-arg-fixes.md.
Q1-13 re-review: GATE-Q1-OFFLINE FAIL on one new Medium R4-1 (bookworm
  fresh-launch test-harness supersede race; R3-1 mechanism + all Q1-12
  fixes verified, no shipped-logic defect) — `q1-review-r4.md` (untouched).
Q1-14 remediation (R4-1, test-only): fresh-launch child now captures
  q1CommandFinished by (requestId, command) and settles the QML auto-follow
  before the next command; gen-0 guard/marker/parent checks verbatim;
  NO production/QML change, NO AppImage rebuild (artifact unchanged
  34,748,920 B, f72109cb…1bf4). Host fresh 3/3 + full 41/41 x2; clean
  bookworm Qt 6.4.2 fresh 3/3 + full 41/41 x3, no flake; falsifier re-run
  FAIL→PASS with crates/ diff empty. Independent RE-REVIEW of Q1-14 is
  pending — no PASS is claimed. Detail:
  docs/architecture/q1-14-harness-fix.md.
Branch & commit: feature/qt-qml-frontend @ aae278c (Q1-01..03d) + this
  Q1-05 packaging/docs commit (hash recorded by supervisor at handoff;
  Q1 series: f58287e, b3485eb, 791ce79, bc5e2f5, 0c56f0a, 56ef858,
  341dbd9, aae278c). Q0 artifact preserved untouched (33761784 B,
  83d25d657d916d6f195075727fe4cfa1deecf3c4f216edb2606338e3a7ebda5f) +
  rollback copy ZAC-Studio-Qt-Q0.1.0-x86_64.AppImage.
Tests & independent review: Rust workspace 408 passed/0 failed (offline,
  Q1-07: +2 analysis response +4 qtbridge regression; Q1-09: +1 fresh-state
  regression; Q1-12: +1 preset_compare reserved refs); Python 308 skipped=7; QtTest 41/41 host (Qt 6.10.2) AND
  bookworm (Qt 6.4.2) builds;
  packaged AppImage Xvfb software smoke PASS incl. disconnected +
  --appimage-extract-and-run, 15+15 inspected non-blank screenshots in
  apps/studio-qt/screenshots/q1-packaged/ + screenshots/q1/; max bundled
  GLIBC_2.35, ldd clean/bundled-Qt only; git diff --check clean;
  Tauri diff vs 492e9ac empty.
  Independent review: Q1-06 FAIL (historical, q1-review.md); Q1-08 RE-REVIEW
  FAIL on R2-1 (historical, q1-review-r2.md); Q1-10 RE-REVIEW FAIL on R3-1
  (historical, q1-review-r3.md); Q1-13 RE-REVIEW FAIL on R4-1
  (historical, q1-review-r4.md); **Q1-15 final RE-REVIEW PASS — offline gate
  only** (q1-review-r5.md; R4-1 verified fixed, no unresolved Blocker/High/
  Medium; Lows listed there). Q1-07/Q1-09/Q1-11/Q1-12/Q1-14 were remediations
  whose own intermediate pending notes are historical; their findings are
  closed by the later reviews. Owner acceptance remains PENDING_OWNER.
Known limitations: nominal-model curves only (assumed 48 kHz Fs, inferred
  BW mapping, crossover family/slope unsupported); TA raw INFERRED;
  live capture NOT_IMPLEMENTED; Tauri simulator plan/execute lifecycle
  deliberately not mirrored (draft-only even in simulator); normal
  GPU/Wayland/Gentoo/real-HID NOT_RUN from build host; project license
  decision pending owner legal review; unsigned private artifact.
Next owner action: GATE-Q1-OWNER checklist in docs/q1-gentoo-acceptance.md
  (verify hash, launch normal + --software on Gentoo, simulator workflow,
  presets, DEMO/Auto EQ, then REAL discovery; authorize H1 read-only
  export if desired). Keep Q0.1.0 AppImage as rollback. H2 needs a
  separate later authorization.
```

## What Q1-05 changed (packaging/docs only — no Rust business logic)

- Built `ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage` on the proven bookworm /
  Qt 6.4.2 baseline (`docker exec q0-bookworm … build-appimage.sh …
  dist-q1`); Q0 compile was clean under 6.4.2 — no source compatibility
  fix. One real packaging defect found & fixed: missing
  `qml6-module-qtquick-dialogs` in the bookworm recipe (packaged app
  failed with “module QtQuick.Dialogs is not installed”); plus
  stale-artifact selection and screenshot window-picker fixes in the
  scripts. CMake version → 1.0.0; desktop metadata → Q1 RC; versioned
  output name (env-overridable).
- Packaged smoke from the actual AppImage (Xvfb, software renderer,
  isolated HOME/XDG): disconnected default, simulator Tuning H1/H6,
  Routing, TA, Presets (saved/reloaded in scenario), Measurement DEMO +
  Auto EQ proposal, Diagnostics, labelled mock-REAL fixture; `--software`
  and `--appimage-extract-and-run` both exercised.
- Docs: `docs/architecture/q1-05-release-report.md`,
  `docs/architecture/q1-04-parity.md`, `docs/q1-user-manual.md`,
  `docs/q1-gentoo-acceptance.md`, `docs/q1-h1-export-guide.md`, this
  handoff; additive Q1 sections in `docs/user-manual.md` (§8) and
  `docs/maintainer-guide.md` (§9); Q1-04/Q1-05 rows in
  `docs/architecture/task-board.md`; Q1 paragraph in
  `docs/architecture/README.md`; small pointer in root `README.md`.
  Q0 records/history preserved (additive only).

## Explicitly not claimed

Independent-review PASS, Gentoo/GPU/Wayland runtime, real USB HID
connection in Q1 packaging, H1 completion, H2 readiness, measured
acoustic response, licence decision, publication/signing/tagging.
