# ZAC Studio architecture and phase ledger

**Program:** ZAC Studio for ZAC-009 / `MLPH-EV1.03`.
**Source brief:** [`zac-studio-development-roadmap.md`](zac-studio-development-roadmap.md).
**Current phase:** **Phase 6 complete — all roadmap phases 0–6 offline exit gates accepted** (`phase-6-review.md` PASS). Local unsigned Linux amd64 `.deb` release candidate + user manual/release report/maintainer guide are in `docs/`; release artifacts are not committed/published. Owner decisions remain: license (D1), public release/tags/signing, hardware gates H1/H2, any Bluetooth passive scan.

**Qt/QML migration Q0 (`feature/qt-qml-frontend`, not merged):** GATE-Q0-OFFLINE **PASS** after independent review
(`docs/architecture/q0-review.md`; Rust 365, Python 308 skipped=7, Qt tests 10, zero A1/write frames).
**GATE-Q0-OWNER PASS (owner-reported, 2026-12-30):** owner confirmed on Gentoo that the app ran and
connected successfully to the real amplifier, displaying correct firmware `MLPH-EV1.03`
(`docs/q0-owner-acceptance.md`); H1 connection+firmware read-only owner-confirmed, full export not
separately recorded; H2 remains **NOT_REQUESTED**. Artifact:
`ZAC-Studio-Qt-x86_64.AppImage` 33,761,784 B, SHA-256 `83d25d65…da5f`, built Qt 6.4.2 / glibc min 2.35;
private copy in `/home/xdien/Downloads/zac-studio-0.1.0/`. See `docs/q0-handoff-report.md` and
`docs/q0-gentoo-acceptance.md`; no Q1 work authorized. Tauri frontend is preserved unchanged.

**Qt/QML Q1 (`feature/qt-qml-frontend`, not merged):** Q1-01..Q1-18 complete (Q1-18 = audited read-only H1 capture tooling, mock-tested offline). Automated
Gentoo evidence added in `docs/q1-gentoo-automated-validation.md` (run 3 final: 23 PASS / 1 FAIL / 2 NOT_TESTED; OpenGL PASS via Xvfb/llvmpipe, native Wayland FAIL — bundled artifact has only xcb/offscreen/minimal; real GPU/interactive desktop NOT_TESTED). Q1 RC artifact
`ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage` 34,748,920 B, SHA-256 `f72109cb…1bf4` (bookworm/Qt 6.4.2,
glibc min 2.35), Q0 artifact preserved untouched (+ rollback-named copy).
**GATE-Q1-OFFLINE PASS** (Q1-15, `q1-review-r5.md`, offline only);
**GATE-Q1-OWNER PASS (owner-reported)** (Q1-16, `docs/q1-owner-acceptance.md` — real-device read on
Gentoo, no write; §3 checklist not enumerated line-by-line); H1 formal 15-block real export **AUTHORIZED (read-only) · 0/15 pending device** (owner directive 2026-12-31; capture tooling ready and mock-tested); H2 **NOT_REQUESTED** (`E_H2_NOT_REQUESTED`). No merge/release/tag/sign authorized.
See [`q1-05-release-report.md`](q1-05-release-report.md), [`q1-04-parity.md`](q1-04-parity.md),
[`../q1-handoff-report.md`](../q1-handoff-report.md), [`../q1-user-manual.md`](../q1-user-manual.md),
[`../q1-gentoo-acceptance.md`](../q1-gentoo-acceptance.md), [`../q1-h1-export-guide.md`](../q1-h1-export-guide.md).
Tauri frontend preserved unchanged.

**Q2 readiness/progress:** [`q2-readiness.md`](q2-readiness.md) — Q1 closure, proposed Q2-01…Q2-11
board, transition checklist, risks, autonomy rules. Offline progress: Q2-01 readiness docs DONE
and Q2-04 offline H2 harness DONE (`docs/architecture/q2-h2-write-validation-plan.md`,
`crates/zac009-h2-harness`, emulator-only; H2 remains NOT_REQUESTED, no real A1; 10 pass + 6
fault drills honest, +10 tests; workspace 426/0). Q2-03 H1 formal capture READY/HW-gated (read-only,
0/15 pending device). Owner-reported ZAC-009 power-stage repair record:
[`../hardware/zac009-power-stage-repair.md`](../hardware/zac009-power-stage-repair.md)
(owner-reported only; not hardware acceptance; lower H1–H4 volume remains a HYPOTHESIS).
Phase 6 offline exit gate is **accepted** after independent review
(`phase-6-review.md` PASS; release-profile `.deb` independently rebuilt and extracted-smoked under Xvfb; preset persistence re-verified; docs audited; not byte-identical rebuild is documented Low).
Phase 5 offline exit gate is **accepted** after independent review
(`phase-5-review.md` PASS; mobile offline responsiveness/lifecycle validated on actually tested targets only — 390px narrow-window + Linux desktop; Android/iOS native builds blocked by missing toolchains; Bluetooth control evidence-blocked, no adapter).
Phase 4 offline exit gate is **accepted** after independent re-review
(`phase-4-review-r14.md` PASS; r1–r13 remediation findings closed conservatively;
noisy acoustic Auto TA proposals are fail-closed, clean exact controls preserved).
Phase 3 offline exit gate is **accepted** after independent re-review
(`phase-3-review-r2.md` PASS; prior `phase-3-review.md` CHANGES REQUIRED
M1–M7/L1–L4 remediated in `3038da0` + `bff9afa`). Phase 3 evidence: 125 FE
tests, 76 Studio Rust tests, axe 0 violations, 38 runtime screenshots,
self-contained Linux `.deb` built/extracted/smoked under Xvfb. Phase 2 offline
exit gate is accepted after `phase-2-review-r2.md` PASS: Rust 186 tests
(187 with `--all-features`), Python 308 tests (skipped=7), fixtures 73 / 6 / 26.
Phase 1 offline gate was accepted at `phase-1-review-r2.md`.
Native OS HID backend remains unimplemented (fail-closed boundary only);
hardware gates H1/H2 remain unauthorized and were not performed.

- Phase 1 coverage matrix: [`phase-1-coverage.md`](phase-1-coverage.md).

## Architecture decisions

- [ADR-0001 — Workspace layering and Rust stack](ADR-0001-workspace-and-layering.md)
- [ADR-0002 — Transport contract and session concurrency](ADR-0002-transport-and-session.md)
- [ADR-0003 — Evidence, safety and write semantics](ADR-0003-evidence-and-safety.md)
- [ADR-0004 — Fixture versioning and provenance](ADR-0004-fixture-provenance.md)
- [ADR-0005 — Application stack and platform boundary](ADR-0005-application-stack.md)
- [ADR-0006 — Worktrees, branch integration and task ownership](ADR-0006-worktrees-and-integration.md)

## Reviews

- [`phase-0-review.md`](phase-0-review.md) — independent Phase 0 review
  (initial verdict: CHANGES REQUIRED; fixes applied).
- [`phase-0-review-r2.md`](phase-0-review-r2.md) — independent Phase 0
  re-review (verdict: PASS; non-blocking test-count drift later corrected).
- [`phase-1-review.md`](phase-1-review.md) — independent Phase 1 review
  (verdict: CHANGES REQUIRED for B1/H1/H2/M1/M2; remediation applied).
- [`phase-1-review-r2.md`](phase-1-review-r2.md) — independent Phase 1
  re-review (verdict: PASS; Phase 1 offline exit gate accepted).
- [`phase-2-review.md`](phase-2-review.md) — independent Phase 2 review
  (verdict: CHANGES REQUIRED for F1–F5; remediation applied in `0ff5b64`).
- [`phase-2-review-r2.md`](phase-2-review-r2.md) — independent Phase 2
  re-review (verdict: PASS; Phase 2 offline exit gate accepted).
- [`phase-3-review.md`](phase-3-review.md) — independent Phase 3 review
  (verdict: CHANGES REQUIRED M1–M7/L1–L4; remediation in `3038da0` + `bff9afa`).
- [`phase-3-review-r2.md`](phase-3-review-r2.md) — independent Phase 3
  re-review (verdict: PASS; Phase 3 offline exit gate accepted).

## Phase 3 artifacts

- `apps/studio` — Tauri 2 + React 19/TypeScript/Vite original ZAC Studio UI:
  overview, editors, local drafts/staging, versioned presets/compare,
  explicit-confirm simulator apply/verify, separate restore, diagnostics
  raw-frame/log + sanitized export, accessible keyboard/mobile flows.
- `apps/studio/src-tauri` — typed command layer over simulator/core: 18
  `studio_*` commands, embedded fixtures, read-only device/simulator write
  boundary; Linux `.deb` bundle config (`docs`/README packaging commands).
- `apps/studio/screenshots` — 38 current runtime captures + README/capture
  script; `docs/architecture/phase-3-review-r2.md` PASS record.

## Phase 2 artifacts

- [`phase-2-usb-adapter.md`](phase-2-usb-adapter.md) — offline USB HID
  boundary, OS permission guidance and unresolved H1 verification checklist.
- `crates/zac009-simulator` — pure-Rust stateful simulator, fault queue,
  deterministic JSONL logs and nominal-unmeasured PEQ response model.
- `crates/zac009-cli` — headless `zac009` CLI (JSON, exit codes 0–5,
  simulator-only, explicit confirmation apply).
- `crates/zac009-usb` — fail-closed HID adapter boundary with mock backend;
  native OS backend deliberately deferred pending H1/dependency availability.

## Phase 1 artifacts

- [`phase-1-coverage.md`](phase-1-coverage.md) — Phase 1 implementation,
  evidence, deferred/unsupported/UNKNOWN coverage and hardware-gate status.
- `crates/zac009-core` — typed field codecs, evidence metadata, channel/lane
  normalization, session safety gates, write plans, binary snapshots and
  stepwise restore helpers.

## Phase 0 artifacts

- [`phase-0-audit.md`](phase-0-audit.md) — baseline, environment, constraints and open items.
- [`python-sdk-inventory.md`](python-sdk-inventory.md) — Python reference API inventory (from the audit workstream).
- [`task-board.md`](task-board.md) — task ownership and phase status.
- `fixtures/manifest.json` — fixture provenance/hash manifest.
- `crates/zac009-protocol` — pure USB HID long-frame codec, golden tests.
- `crates/zac009-transport` — transport trait/error/identity skeleton, mock test.
- `scripts/ci.sh` — local offline CI equivalent.

## Status rule

No hardware writes, debug attachment, UART injection, firmware flashing or
parameter experiment is authorized by the architecture docs. Any hardware gate
requires a separate owner-approved task and restore plan.
