# ZAC Studio architecture and phase ledger

**Program:** ZAC Studio for ZAC-009 / `MLPH-EV1.03`.
**Source brief:** [`zac-studio-development-roadmap.md`](zac-studio-development-roadmap.md).
**Current phase:** Phase 0 (audit/foundations), leading into Phase 1.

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
