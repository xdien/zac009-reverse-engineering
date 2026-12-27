# ZAC Studio architecture and phase ledger

**Program:** ZAC Studio for ZAC-009 / `MLPH-EV1.03`.
**Source brief:** [`zac-studio-development-roadmap.md`](zac-studio-development-roadmap.md).
**Current phase:** Phase 2 — USB HID adapter, CLI and stateful simulator.
Phase 1 offline exit gate is **accepted** after independent re-review
(`phase-1-review-r2.md` PASS): Rust 109 tests, Python 308 tests (skipped=7),
fixtures 73 fixtures / 6 metadata / 26 protocol entries. Hardware gates H1/H2
remain unauthorized and were not performed.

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
