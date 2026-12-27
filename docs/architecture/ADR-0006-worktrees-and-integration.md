# ADR-0006 — Worktrees, branch integration and task ownership

- Status: Accepted (Phase 0)
- Date: 2026-12-27
- Owners: Lead

## Context

The roadmap asks for parallel workstreams, isolated git worktrees, one
integration owner and independent review. The repository historically received
direct commits on `main`; this program will use a long-lived feature branch so
routine offline work can proceed without destabilizing `main`.

## Decision

- Integration branch for the initial ZAC Studio program: `feat/zac-studio`,
  created from `origin/main`.
- Each delegated workstream uses its own git worktree and branch, with a
  non-overlapping file scope. A worker commits only its owned files; the lead
  reviews, cherry-picks or merges into `feat/zac-studio` and resolves conflicts.
- The lead is the single integration owner; no two agents mutate the same files
  or a physical device concurrently.
- Preserve Python reference behavior and evidence files. Do not rewrite
  history, force-push or delete branches.
- Hardware-touching work is out of scope for offline Phase 0/P1 workers and
  requires explicit owner approval.
- Commit messages use conventional prefixes (`docs:`, `feat:`, `fix:`,
  `test:`, `build:`, `chore:`). Do not commit scratch files, secrets or
  unreviewed generated artifacts.
- Push only when repository/approval policy permits. No package publication.
- Every phase report states commits, test counts/skip reasons, artifacts,
  unresolved risks and whether any hardware operation occurred (`NONE` by
  default).

## Consequences

- The main branch stays stable while the core/UI work is integrated.
- A worker branch can be reviewed and partially integrated without blocking
  other independent tracks.
- The lead must keep a task board (`docs/architecture/task-board.md`) current
  and report phase gates explicitly.
