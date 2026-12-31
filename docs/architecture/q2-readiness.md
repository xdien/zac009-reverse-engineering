# Q2 readiness — plan, phase-transition checklist, and proposed task board

**Status:** planning only (this document). No Q2 task is marked done by it,
and no hardware acceptance is claimed. **Date:** 2026-12-31.
**Authorities:** `zac-studio-development-roadmap.md` (source brief),
`task-board.md` (current gates), and the owner directive
`Q1_Finalization__Q2_Readi.txt` (finish Q1 gaps; formal H1 read-only
validation; prepare H2; prepare Q2; record the power-stage repair;
autonomy limits below).
**Safety posture unchanged:** read-only toward hardware. H2 remains
`NOT_REQUESTED`; Rust refuses every physical-commit command with
`E_H2_NOT_REQUESTED`. ACK ≠ RAM readback ≠ measured audio effect ≠
verified EEPROM persistence — these states are never conflated anywhere
in this plan.

## 1. Q1 closure status (concise)

| Gate / item | State | Source |
|---|---|---|
| GATE-Q1-OFFLINE | **PASS** (offline scope only) | Q1-15 independent re-review, `q1-review-r5.md` (R4-1 verified fixed; Rust 408/0, Python 308 skipped=7, QtTest 41/41 host Qt 6.10.2 + clean bookworm Qt 6.4.2; only Low findings remain) |
| GATE-Q1-OWNER | **PASS (owner-reported)** | Q1-16, `docs/q1-owner-acceptance.md` (2026-12-30): app ran on Gentoo, connected to real ZAC-009 over USB HID, read/displayed parameters, **no write** ("chưa ghi"). §3 Gentoo checklist lines were not enumerated one-by-one, so individual lines are neither separately confirmed nor failed |
| Q1 artifact | `ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage`, 34,748,920 B, SHA-256 `f72109cb…1bf4` (private, unsigned, not published) | `q1-05-release-report.md`, R5 §5 |
| Q0 rollback artifact | `ZAC-Studio-Qt-x86_64.AppImage`, 33,761,784 B, SHA-256 `83d25d65…da5f` — **preserved** | R5 §5 |
| Feature parity (Qt vs Tauri) | 16 IMPLEMENTED / 6 PARTIAL (rows 7, 11, 16, 17, 18, 24) / 5 EVIDENCE_BLOCKED (9, 25, 26, 27, 30) / 3 NOT_IMPLEMENTED (21, 28, 29) = 30 rows | `q1-04-parity.md` |
| H1 formal (15-block real export) | **AUTHORIZED (read-only) · 0/15 captured** — owner directive 2026-12-31 authorizes the formal H1 read-only export; tooling/schema simulator-verified; real-device capture pending device availability and capture run | `docs/q1-h1-export-guide.md`; `Q1_Finalization__Q2_Readi.txt` |
| H2 (hardware writes) | **NOT_REQUESTED** — Rust-refused `E_H2_NOT_REQUESTED`, zero A1 frames in tests | `q1-02-backend-api.md` §3/§10 |
| Residual Q1 findings | Lows only: L4 (note-only, by design), L10 (cosmetic label clipping), R3-L1, R4-L1, R4-L2 | R5 §7 |
| Merge / release / tag / sign / license | **Not authorized** — separate owner decisions | R5 §8; task-board "Decisions needed from owner later" |

Q1 is therefore **closed as an offline + owner-reported-read gate**. It is
not closed as hardware-validated DSP behaviour, and nothing in Q1
authorizes H2 writes, merge, or publication.

## 2. Remaining Q1 workstreams carried into Q2 planning

These are open Q1 items that Q2 must either finish or explicitly carry;
none is silently dropped:

1. **Gentoo automation / checklist completion** — the §3 lines of
   `docs/q1-gentoo-acceptance.md` (each preset/import/export leg, Auto EQ,
   demo measurement, unplug/replug, FUSE/GPU/Wayland paths) were not
   individually enumerated in the owner report. Q2 should turn the manual
   checklist into a repeatable, log-producing run (owner-operated on the
   Gentoo desktop) so each line gets a recorded PASS/FAIL/NOT_RUN.
2. **H1 formal read-only validation (0/15)** — run the authorized 15-block
   export (group `0x03` blocks 0–4 + group `0x04` blocks 0–9, slot 0) on the
   real device and complete the guide's comparisons: raw-vs-decoded,
   GUI-vs-CLI coherence, H9/H10 + one main channel identity. Read-only;
   authorized by the owner directive (2026-12-31), pending device
   availability, capture tooling, and evidence/independent review.
3. **H2 preparation (offline only)** — design and test the write path
   against simulator/recording transport (plan → confirm → execute →
   readback-verify → restore) without ever unlocking real-device writes.
   Preparation is not authorization: real H2 needs a separate,
   per-operation owner approval.
4. **Q2 readiness itself** — this plan, the task board below, and the
   phase-transition checklist in §5.

## 3. Q2 goals and scope candidates

Derived from the roadmap (Phase 4 characterization, Phase 6
stabilization) crossed with the *actual* Q1 parity gaps — not from
roadmap checkboxes alone:

- **Close the honest partials that need no new hardware evidence:**
  diagnostics op-history/trace export + raw-block inspector (parity row
  24, PARTIAL); preset-vs-preset picker / three-way compare view (row 16,
  PARTIAL — reserved `snapshot`/`draft` compare already shipped in Q1-12).
- **Formalize evidence:** complete H1 formal capture (§2.2) and record
  owner-reported hardware measurements under a written protocol (§2,
  Q2-08) so future claims rest on logs, not recollection.
- **Prepare, do not unlock, H2:** an offline write-path harness with the
  full plan/verify/restore lifecycle against the simulator (row 18's safe
  half, extended), fault injection (timeout-after-send, partial write,
  stale predecessor), and a per-operation approval template ready for the
  owner. Real-device writes stay refused (`E_H2_NOT_REQUESTED`) until a
  separate authorization.
- **Triage residual Q1 Lows** (L4 note-only, L10 cosmetic, R3-L1, R4-L1,
  R4-L2) — fix cheap ones in passing, disposition the rest; none blocks
  an offline gate.
- **Stabilize packaging/CI:** the Phase 6 backlog that still applies to
  Qt — reproducible AppImage rebuild evidence, CI workflow scope
  (`workflow` token), Studio-crate fmt drift, preset migrator only if a
  v2 schema ever appears. Release *preparation* only if/when authorized.

### Explicitly out of scope / not authorized in Q2 planning

- **Merge, release, tag, signing, publication, license decision** —
  separate owner decisions; this plan does not request or imply them.
- **Firmware flashing, EEPROM mutation, reset/power-cycle, debug attach,
  UART injection, blind probing** — never in scope.
- **Bluetooth control and Android build/runtime** — evidence-blocked
  (Phase 5 verdict: no control protocol evidenced; Android/iOS toolchains
  absent). Revisit only on new evidence + explicit owner scope.
- **Live capture/playback** — `NOT_IMPLEMENTED` historically; candidate
  only if a safe, evidence-backed capture adapter design is produced and
  separately approved. The app must never auto-play test tones.
- **Real H2 writes** — require a separate per-operation owner approval
  (identity, mode, exact record(s), predecessor bytes, restore plan).
  Offline H2 *preparation* (Q2-04/Q2-05) is planning, not execution.
- **Limiter/unknown-record (r34–r36) or globals (G0/G1/G2) writable
  controls, band bypass, crossover family/slope, routing-mode change** —
  evidence-blocked; they stay read-only raw until evidence supports them.
  No Q2 task may expose them as controls.
- **Claiming the owner-reported power-stage repair changes any verified
  DSP map/limiter/semantics** — it does not (see
  `docs/hardware/zac009-power-stage-repair.md`).

## 4. Proposed Q2 task board

IDs `Q2-01…`. "Safe offline" = can be implemented/tested/committed with
no hardware access. "HW-gated" = needs explicit owner authorization for
the exact scope before execution. Roles follow the roadmap team table
(§3 of the brief): backend, Qt/QML (frontend), packaging, validation/QA,
independent reviewer, docs/lead.

| ID | Title | Role | Depends on | Deliverable | Type | Acceptance criteria |
|---|---|---|---|---|---|---|
| Q2-01 | Q2 readiness plan + task board + repair record (this work) | Docs / Lead | Q1-15, Q1-16 | `q2-readiness.md`, `docs/hardware/zac009-power-stage-repair.md`, task-board Q2 section | Safe offline (docs) | Docs committed locally; `git diff --check` clean; no production code changed; no gate overclaimed |
| Q2-02 | Gentoo acceptance automation: scripted §3 checklist run with per-leg logs | Packaging + Validation | Q1 artifact `f72109cb…1bf4` | Script + log template producing PASS/FAIL/NOT_RUN per checklist line | Safe offline to build; owner-operated run on Gentoo | Each `q1-gentoo-acceptance.md` §3 line recorded once; failures surface as explicit FAIL, never default PASS |
| Q2-03 | H1 formal capture: authorized 15-block real export + raw/decoded/GUI comparison | Validation (agent capture; independent review) | Capture tooling + device availability | Real-device `zac009-h1-export-v1` document (0/15 → 15/15 or explicit partial/invalid) + comparison note per `q1-h1-export-guide.md` | **Read-only, owner-authorized by directive (device availability pending)** | All 15 blocks `ok` under one `snapshot_generation`, or partial/invalid preserved verbatim; GUI-vs-CLI hashes agree or are labelled non-coherent; H9/H10 + ≥1 main channel traced raw→decoded→plotted; zero writes |
| Q2-04 | H2 offline harness: plan → confirm → execute → readback-verify → restore against simulator/recording transport | Backend | Q1-02 service; Q1-15 PASS | Simulator-only write lifecycle in Rust service behind a test-only gate; real-device path still `E_H2_NOT_REQUESTED` | Safe offline | Fault matrix passes: wrong ACK, timeout-before/after-send ⇒ UNKNOWN (no blind retry/rollback), stale predecessor rejected, partial completion reported per-record; zero A1 frames to any real transport in tests; real-device refusal tests unchanged |
| Q2-05 | H2 approval package: per-operation scope template (identity, records, predecessor, restore, measurements) | Docs / Lead + Independent reviewer | Q2-04 | Written approval template + worked example using only simulator data | Safe offline (docs) | Template names exact scope required before any real write; reviewer signs the *template* (not any real operation); nothing unlocked |
| Q2-06 | Diagnostics completeness: op-history trace + sanitized export bundle + raw-block inspector (parity row 24) | Backend + Qt/QML | Q1-02 diagnostics command | Trace/export/inspector UI + service commands, sanitized (no host paths/secrets) | Safe offline | Export reproduces a session's operations; inspector shows raw bytes + SHA-256 per block; incomplete data labelled, never synthesised |
| Q2-07 | Preset compare completeness: preset-vs-preset picker + three-way view (parity row 16) | Qt/QML + Backend | Q1-12 reserved refs | Picker UI over existing `preset_compare`; three-way diff display | Safe offline | Any two presets + snapshot/draft comparable; reserved-name shadowing documented in UI; row 16 re-scored honestly in parity matrix |
| Q2-08 | Owner-reported repair measurement protocol (plan only; execution owner-operated) | Validation + Docs | `zac009-power-stage-repair.md` | Written measurement protocol: DC offset at H1–H4 outputs, per-channel gain H1–H4 vs H5–H10, temperature, instruments, pass-recording format | HW-gated when executed (owner-operated) | Protocol reviewed before any measurement; results recorded as owner-reported unless independently instrumented; gain-difference stays HYPOTHESIS until measured |
| Q2-09 | Residual Q1 Low triage (L4, L10, R3-L1, R4-L1, R4-L2) | Backend/Qt (per item) + Reviewer | R5 §7 | Finding-by-finding disposition: fixed / wontfix-with-reason / deferred | Safe offline | Each Low has a recorded disposition; any code fix lands with its own test; note-only items stay note-only (no churn) |
| Q2-10 | Independent Q2 offline gate review | Independent reviewer | Q2-02…Q2-09 (as applicable) | Review report with gate verdict (PASS only if no unresolved Blocker/High/Medium) | Safe offline | Reviewer re-runs gates independently; verdict scoped to offline evidence; HW items not implied |
| Q2-11 | Release preparation (**only if owner authorizes**) | Packaging | Q2-10 PASS, license decision | Version/changelog/SBOM/license pack, reproducible-build evidence | Safe offline to prepare; publication HW/owner-gated | No tag/sign/publish without separate explicit authorization; Q0/Q1 artifacts preserved |

Sequencing note: Q2-02 and Q2-04/Q2-06/Q2-07/Q2-09 are independent and
parallelizable. Q2-03 needs the owner's H1 authorization (read-only) and
benefits from Q2-02's logging. Q2-05 needs Q2-04. Q2-10 reviews whatever
has landed. Q2-11 must not start its publication steps without a fresh
owner decision.

## 5. Dependency and phase-transition checklist

### Before Q2 implementation starts

- [x] GATE-Q1-OFFLINE PASS (Q1-15/R5) — recorded.
- [x] GATE-Q1-OWNER PASS owner-reported (Q1-16) — recorded, with its
  stated limitation (checklist not enumerated line-by-line).
- [x] Q1 artifact hash/size and Q0 rollback artifact verified (R5).
- [x] Parity matrix current (16/6/5/3 = 30 rows).
- [ ] Owner confirms Q2 scope from owner directive (this plan proposes;
  owner disposes). No Q2 task starts on hardware without its own gate.

### Before any hardware H2 (real write)

- [ ] Q2-04 offline harness passes its full fault matrix, independently
  reviewed (Q2-10 scope or focused review).
- [ ] Q2-05 approval package exists and names: device identity
  (`0483:5750`, firmware `MLPH-EV1.03`), mode, exact bank/block/record(s),
  current raw predecessor bytes, desired byte diff, expected readback,
  restore plan, and the measurement that will distinguish ACK / RAM
  readback / audible effect / EEPROM persistence.
- [ ] Explicit owner approval for **that exact operation** (one approval
  does not extend to the next).
- [ ] Fresh predecessor re-read immediately before the write; stale plan
  rejected. Timeout-after-send ⇒ state UNKNOWN until readback; no blind
  retry or rollback.
- [ ] Restore path rehearsed offline (Q2-04) and its plan recorded before
  execution.

### Before any release (merge/tag/sign/publish)

- [ ] Q2 offline gate PASS by an independent reviewer (Q2-10).
- [ ] License decision by the owner (no license file currently — Q1/P6
  backlog).
- [ ] Publication/tag/signing explicitly authorized by the owner — never
  inferred from a review PASS (R5 §8 no-overclaim rule).
- [ ] Q0 rollback artifact (`83d25d65…da5f`) still preserved and runnable.

## 6. Sequencing, parallelization, and risks

**Parallelizable now (safe offline):** Q2-02 (Gentoo automation build),
Q2-04 (H2 offline harness), Q2-06 (diagnostics), Q2-07 (preset compare),
Q2-09 (Low triage), Q2-08 protocol drafting. Each lands on its own
branch/worktree per ADR-0006; one integration owner merges; the reviewer
never reviews their own implementation.

**Serialized by gates:** Q2-03 (device availability → read-only capture →
comparison; owner directive already authorizes the read-only H1 export)
and Q2-08 execution (owner-operated measurements) wait on hardware/owner,
but their *preparation* does not. Q2-05 waits on Q2-04; Q2-10
waits on landed work; Q2-11 waits on Q2-10 + owner decisions.

| Risk | Mitigation |
|---|---|
| Overclaim: owner-reported read/repair treated as verified hardware acceptance | Provenance labels everywhere (`q1-owner-acceptance.md`, `zac009-power-stage-repair.md`); Q2-08 protocol before any measurement claim |
| Scope creep into H2 real writes during "harness" work | Q2-04 is simulator/recording-transport only; real path stays `E_H2_NOT_REQUESTED` with regression tests; Q2-05 template precedes any approval request |
| H1 partial export mistaken for complete evidence | Guide rules: partial/invalid preserved verbatim, never completed from fixtures; coherence = single generation + hashes |
| Test-harness false PASS (the R2-1/R3-1/R4-1 lesson) | Falsifier required for harness-evidence tasks; reviewer re-runs, developer claims not trusted |
| Gentoo-only failure modes (GPU/Wayland/FUSE/udev) unseen from build host | Q2-02 records every §3 line on the real desktop; software-renderer fallback documented, never silent |
| Repair-record drift: hypothesis (H1–H4 gain) hardening into "fact" | Record states HYPOTHESIS explicitly; Q2-08 measures before anyone upgrades the label |
| Branch/worktree collisions | ADR-0006: separate worktrees, single integrator, never two agents on one device or same files |

## 7. Autonomy rules and stop conditions

Per the owner directive `Q1_Finalization__Q2_Readi.txt`, carried verbatim
in substance:

**Agents may, without stopping:** implement and test offline; commit
locally on the working branch; push the dev branch and prepare a PR
(where current repository policy permits); continue independent work
when one item is blocked on hardware/owner input.

**Agents may not:** merge; tag; publish; sign; flash firmware; unlock or
perform real DSP writes; perform reset/power-cycle, debug attach, or
UART injection; bypass repository/approval policy. Real H2 writes need a
separate per-operation owner approval (§5). Merge/release/tag/sign are
separate owner decisions.

**Stop and report when:** reaching a milestone or phase gate; a real
blocker appears (missing authorization, contradictory evidence, failing
gate); or a release-scope decision is needed. Do not stop for
independent offline work that is unblocked.

**Reporting:** at each milestone, state task IDs, commits, exact test
counts and skip reasons, artifact hashes, hardware operations performed
(`NONE` unless specifically approved — and then exact authorization +
evidence), open risks, and the smallest owner decision required, if any.
ACK / RAM readback / measured effect / verified persistence are always
reported as distinct states.
