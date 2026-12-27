# ZAC Studio — Task Board

Updated: 2026-12-27
Integration owner: lead (Hermes)
Branch: `feat/zac-studio` (from `origin/main` `d61eac2`)

Status vocabulary: `NOT_STARTED`, `READY`, `IN_PROGRESS`, `IN_REVIEW`, `DONE`,
`BLOCKED`.

## Phase 0 — Audit and foundations

| ID | Task | Owner | Status | Evidence |
|---|---|---|---|---|
| P0-01 | Desktop/host environment and repository audit | Lead / Python auditor | DONE | `phase-0-audit.md`, `python-sdk-inventory.md` |
| P0-02 | Python SDK API/evidence inventory | Python auditor (worktree) | DONE | `python-sdk-inventory.md` |
| P0-03 | Architecture ADRs (layering, transport/session, safety, fixtures, app stack, integration) | Lead | DONE | `ADR-0001`..`ADR-0006` |
| P0-04 | Rust workspace skeleton, protocol + transport crates | Lead | DONE | `Cargo.toml`, `crates/`; 8 tests (7 protocol + 1 transport), fmt/clippy pass |
| P0-05 | Fixture manifest and provenance | Python auditor / Lead | DONE | `fixtures/manifest.json` (73 fixtures; 0 missing) |
| P0-06 | Track gitignored runtime fixtures and restore clean-worktree baseline | Lead | DONE | `.gitignore`, four tracked evidence fixtures; clean worktree `308 OK (skipped=7)` at `1481b15` |
| P0-07 | Local offline CI equivalent | Lead | DONE | `scripts/ci.sh`, `scripts/check_fixtures.py` |
| P0-08 | Independent review of architecture/safety model | Independent reviewer | DONE | Initial `fa8f540` CHANGES REQUIRED; fixes `e68ae90`, `0564e57`, `4cf0485`; re-review `39bf924` (`phase-0-review-r2.md`) PASS |

## Phase 1 — Rust protocol and typed DSP core SDK

| ID | Task | Owner | Status | Depends on |
|---|---|---|---|---|
| P1-01 | Protocol codecs, ACK/error parsing, golden vectors | Protocol engineer | DONE | `6f93190`; 16 new tests, 23 protocol + 1 transport tests pass |
| P1-02 | Typed fields/evidence codecs and Python parity | Field-codec engineer | DONE | `94e1b11`; 47 core tests, 55 Rust tests total |
| P1-03 | Session lifecycle, serialized transactions, timeouts | Core/safety engineer | DONE | `805995c`; version-gated read-only open, serialized reads, fault/recovery, timeouts |
| P1-04 | Dry-run plans, RMW, safety gates, snapshot schema | Core/safety engineer | DONE | `805995c`; plans/confirmation/stale predecessor/ACK-vs-readback flags, explicit restore, binary snapshot, 21 new tests |
| P1-05 | Differential/fuzz/negative tests and review | QA / reviewer | DONE | `e791ad7` CHANGES REQUIRED; re-review PASS `6368e83` (`phase-1-review-r2.md`) |
| P1-06 | Remediate Phase 1 review findings and re-review | Core/safety engineer + reviewer | DONE | `3b0e134`; all B1/H1/H2/M1/M2/L1–L4 resolved; 109 Rust tests, 308 Python tests; Phase 1 offline gate accepted |

## Phase 2 — USB HID adapter, CLI and stateful simulator

| ID | Task | Owner | Status | Depends on |
|---|---|---|---|---|
| P2-01 | Stateful pure-Rust simulator ported from reference mock semantics with faults | Simulator engineer | DONE | `c6219c4`; 38 simulator tests, 147 Rust tests total; fixtures/faults/PEQ/log/session integration |
| P2-02 | Headless CLI: devices/info/read/snapshot/diff/validate/plan/simulator/diagnostics | CLI engineer | DONE | `0d371b4`; 17 CLI tests, 164 Rust tests total; JSON + exit codes 0–5; zero A1 dry-run; explicit confirmation apply |
| P2-03 | USB HID transport adapter boundary and OS instructions | Platform engineer | DONE | `945b691`/`af6e03c`; 18 tests (19 with hidapi feature); mock backend only, no native OS backend/H1 access |
| P2-04 | CLI/simulator roundtrip QA, missed-ACK/partial-error tests, review, docs | QA / reviewer | DONE | `7b8eb3e` review CHANGES REQUIRED; remediation `0ff5b64`; re-review r2 `2aa0d51` PASS (`phase-2-review-r2.md`); gate accepted |
| P2-05 | Phase 2 review remediation (CLI scenario summary, fixture flags, error labels) | CLI engineer | DONE | `0ff5b64`; F1–F5 fixed; 186 Rust tests (187 all-features); Python 308 OK skipped=7 |

## Phase 3 — ZAC Studio desktop application

| ID | Task | Owner | Status | Depends on |
|---|---|---|---|---|
| P3-01 | Offline toolchain/dependency feasibility audit (Tauri 2, React/TS/Vite, UI test tooling) | Platform/FE engineer | DONE | `f523235`; Tauri 2.13/React 19/Vite 7 pinned; Linux WebKitGTK build + Xvfb runtime smoke; 12 FE + 19 Rust tests; no network needed after install |
| P3-02 | Tauri command boundary + typed DTOs over simulator/core session (no unrestricted shell/raw bridge) | Desktop backend engineer | DONE | `f523235`; read-only `studio_connection`/`studio_diagnostics`/`studio_read_channel`; contract goldens + boundary tests; capabilities only `core:default` |
| P3-03 | Studio shell: connection status/offline demo, overview H1–H10, diagnostics | Frontend engineer | DONE | `7033c0d`; `studio_overview` + Overview UI + local labels; mobile nav/footer/contrast/LIVE fixes; 18 FE + 23 Rust tests; Xvfb screenshots |
| P3-04 | PEQ, mixer/routing, crossover and time-alignment editors with evidence labels | Frontend engineer | DONE | `89ab945`; read-only PEQ/Mixer/Crossover/Time Alignment screens, local drafts, policy validation, nominal models; 57 FE + 23 Rust tests; 8 screenshots |
| P3-05 | Presets save/load/compare, explicit apply/verify/restore UI and failure states | Backend/FE engineers | DONE | `89e22ae`; presets UI + staged drafts + confirmed apply/verify/separate restore; 103 FE + 53 Rust tests; 8 screenshots; real Xvfb apply→verify→restore smoke |
| P3-06 | Simulator E2E, visual QA desktop/mobile widths, build/demo docs, independent review | QA / reviewer | CHANGES_REQUIRED | `03eb05c` review (`phase-3-review.md`): no Blocker/High; Medium M1–M7 + Low L1–L4; gate not accepted |
| P3-07 | Phase 3 review remediation (copy/badge/screenshots, diagnostics log/export, persisted presets restore, E2E/a11y, packaging/self-contained fixtures) | Backend/FE/QA engineers | IN_PROGRESS | `3038da0` backend done: diagnostics trace/export, preset_load_snapshot + cross-session restore, Tauri mock IPC fault tests, embedded fixtures, deb build/smoke, L2/L4; 76 Rust + 108 FE; UI/QA remediation pending |
| P3-08 | Phase 3 re-review (`phase-3-review-r2.md`) | QA / reviewer | NOT_STARTED | P3-07 |

## Later phases (not started)

| Phase | Scope | Gate |
|---|---|---|
| P2 | USB HID adapter, CLI, pure-Rust stateful simulator | **DONE — offline gate accepted (`phase-2-review-r2.md`)** |
| P3 | Tauri 2 + React/TS Studio UI against simulator | P2 offline; visual/UI QA |
| P4 | Measurement, Auto EQ, Auto Time Alignment, characterization | P3; H2 per-operation owner approval for real writes |
| P5 | Mobile readiness and separate Bluetooth control discovery | P4; no protocol assumption |
| P6 | Stabilization, packaging/docs/release candidate | All gates; no publish without owner approval |

## Hardware gates

- **H1 (read-only real-device comparison):** NOT_REQUESTED.
- **H2 (minimal write/readback/restore):** NOT_REQUESTED.
- **Hardware operations performed in Phase 0:** NONE.

## Decisions needed from owner later

- License choice before any public release (no license file currently).
- Optional real-device read-only gate H1 after CLI/simulator complete.
- Any Bluetooth control research scope after ATS2825 evidence review.
