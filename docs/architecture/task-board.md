# ZAC Studio — Task Board

Updated: 2026-12-28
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
| P3-06 | Simulator E2E, visual QA desktop/mobile widths, build/demo docs, independent review | QA / reviewer | DONE | `03eb05c` review CHANGES REQUIRED M1–M7/L1–L4; remediated P3-07; closed by P3-08 PASS |
| P3-07 | Phase 3 review remediation (copy/badge/screenshots, diagnostics log/export, persisted presets restore, E2E/a11y, packaging/self-contained fixtures) | Backend/FE/QA engineers | DONE | `3038da0` backend + `bff9afa` frontend: M1–M7/L1–L4 addressed; 76 Rust + 125 FE tests; axe 0 violations; 38 runtime screenshots; self-contained deb |
| P3-08 | Phase 3 re-review (`phase-3-review-r2.md`) | QA / reviewer | DONE | `292370e` (`phase-3-review-r2.md`) PASS: no Blocker/High/Medium; M1–M7/L1–L4 closed; residual Low notes non-blocking; 125 FE, 76 Studio Rust, 186 workspace Rust, 308 Python skipped=7, `.deb` smoke; gate accepted |

## Phase 4 — Measurement engine, Auto EQ and Auto Time Alignment

| ID | Task | Owner | Status | Depends on |
|---|---|---|---|---|
| P4-01 | 4A analysis foundation: numerical PEQ response matching documented RBJ/Python oracle, frequency grid/cascade, FFT/windowing/transfer response, WAV/CSV import validation, synthetic calibration fixtures, stability/edge tests | Analysis engineer | DONE | `a7a796f`/`cafd56b`; new std-only `zac009-analysis`; oracle parity ≤1e-12; 44 new tests; workspace 230 Rust, 308 Python skipped=7 |
| P4-02 | 4B deterministic Auto EQ optimizer library: editable target, constrained per-channel PEQ, cuts preference/boost + narrow notch limits, headroom/uncertainty/rejected-band reasons, baseline-vs-proposal residual; export proposal only | Analysis engineer | DONE | `6ff3aab`/`585c450`; greedy matching-pursuit + bounded refine, typed refusals, deterministic JSON/CSV proposal, proposal-only flags; 17 new tests (workspace 247) |
| P4-03 | 4C Auto Time Alignment library: shared manual distance calculator + impulse correlation/confidence/peak ambiguity/reference gating; separate electronic/acoustic/group-delay concepts; refuse unreliable automation | Analysis engineer | DONE | `803d4ff`/`95ff35e`; manual calc c(T)/farthest/tie/raw policy + gated acoustic correlation fractional interpolation/ambiguity/drift/calibration; 24 new tests (workspace 271) |
| P4-04 | Desktop UI: measurement import/preview, Auto EQ proposal/review/export, Auto TA proposal manual fallback; no auto-apply, validated ranges + hardware gate before writes | FE/BE engineers | DONE | `cdf0c29`: Analysis workspace (Measurements/Auto EQ/Auto TA), 179 FE + 94 Studio Rust tests, axe 0, 16 new runtime screenshots; bridge `0ae0ab7`/`2fa781e` |
| P4-05 | Phase 4 offline QA/visual/docs + independent review; 4D hardware characterization remain operator-gated (H2/H3 not requested) | QA / reviewer | CHANGES_REQUIRED | `a8c9f77` review: Medium M1–M3 (unscoped offline claims, self-attested calibration, acoustic false-confidence), Low L1–L8; no Blocker/High |
| P4-06 | Phase 4 review remediation backend/library: force Studio proposals uncalibrated (M2), acoustic peak/SNR/single-repeat gating regressions (M3), residual taxonomy/target validation (L6), duplicate exports (L2) | Analysis/backend engineer | DONE | `6a9f7a8`/`9840a50`: M3 plateau/close-peak refusal + SnrNotMeasurable + SequentialDriftUnmeasurable; M2 reject self-attested calibration/force uncalibrated; L6 CutCap/taxonomy/Nyquist; L2 drop duplicate exportJson; 281 workspace + 96 Studio Rust tests |
| P4-07 | Phase 4 review remediation UI/QA: scope offline/header claims accurately (M1), remove calibration controls/update copy (M2), UI/regression/contract tests, warning/export dedupe, capture cleanup, state/active-tag fixes (L1–L5/L7), screenshots/docs refresh | FE/QA engineer | DONE | `158f57e`/`352ee87` UI + `e2fa308` backend note: M1 scoped claims/header + note; M2 controls removed/false flags/error; M3 refusal UX/limits; L1/L2/L4/L5/L7; 186 FE tests, axe 0, 16 screenshots regen, capture exit 0, 96/281 Rust |
| P4-08 | Phase 4 re-review (`phase-4-review-r2.md`) | QA / reviewer | CHANGES_REQUIRED | `15a3e78`: M1/M2/L1/L2/L4–L7 closed; M3 partial — **R1 Medium** sep=1 unequal secondary A=0.501–0.539 bypasses PSLR via interpolation overshoot/PSLR 315+ dB; plus R2–R5 Low |
| P4-09 | Phase 4 r2 remediation: R1 honest peak/PSLR ratio from integer/non-overshooting peak + adjacent shoulder counting + regression matrix; R2 stale README bullet; R3 SNR floor boundary explicit; R4 resolution-limit doc; R5 reference drift N/A labeling | Analysis/docs engineer | DONE | `5290c5e`/`cc73fc2`: R1 integer floor/shoulder detector + honest PSLR + integer lag when secondary; A matrix sep=1 0.40/0.50 propose ~7.96/6.02 dB, 0.51–0.54 refuse, ±noise; R3 noiseless min outside-window 9 + noiseless_floor_assumed; R4 docs; R5 reference_drift_not_applicable warning; 285 workspace + 96 Studio Rust tests |
| P4-10 | Phase 4 re-review r3 (`phase-4-review-r3.md`) | QA / reviewer | CHANGES_REQUIRED | `894da58`: R2–R5 closed; **R1 Medium still open** — single-outward-sample cliff test bypassed by multi-tap shoulder/noise (e.g. [1,0.52,0.15] gives proposal lag 4.815 PSLR 317.75 dB; [1,0.51,0.11], [1,0.9,0.19], [1,0.52,0.5], [1,0.6,0.5]; noise cliff A=0.51 amplitude-0.1); accepted [1,0.40,0.20] reports 316.9 dB/garbage lag |
| P4-11 | Phase 4 r3 remediation: replace local cliff heuristic with principled single-arrival residual/least-squares detector (residual amplitude ratio vs PSLR gate, honest PSLR from residual) robust to multi-tap/noise; adversarial/property regression matrix | Analysis engineer | DONE | `f0abdeb`: residual-model gate (noise-aware structured residual, integer-lag residual for multi-arrival, conservative 2× noise margin); r3 repros [1,0.52,0.15] refuse 5.333 dB, [1,0.9,0.19] refuse 0.726, noise cliff refuse 5.571; [1,0.4,0.2] accept 6.990 dB lag 5/second 4; 179 above-gate refusals + 144 pure single combos; 289 workspace + 96 Studio Rust |
| P4-12 | Phase 4 re-review r4 (`phase-4-review-r4.md`) | QA / reviewer | CHANGES_REQUIRED | `344db1a`: **R1 Medium** residual 3.5σ gate lets above-gate taps pass under noise (len300 deltas 145+0.51·146 + noise 0.08 → proposal lag 4.737 PSLR 23.832 dB; A=0.9/1.0; near-threshold; chirp block); **R2 Medium** fractional-shift integer-separated taps bypass via destructive integer residual ([1,0.9] half-sample → proposal 6.251 dB true 0.915; [1,0.6] offset .1 → 6.282 true 4.437; offset .01 A=.51 → 6.062); R3/R4 Low |
| P4-13 | Phase 4 r4 remediation: residual OMP/matched-filter secondary detection on fractional delays + noise-aware coherent amplitude bounds; fix noisy multi-tap/fractional interference false confidence; cleanup README/semantics; regression + adversarial matrix | Analysis engineer | DONE | `ca9a475`: coherent OMP matched filter over fractional shifted-reference atoms (±32 local lag, greedy taps, joint LM refinement, noise covariance gate with conservative k·σ); r4 noisy A=.51 refuse 5.116, fractional offsets .01–.75 A=.51/.6/.9/1 refuse honest 5.849/4.437/0.915/0; pure Gaussian accepted 10.154 dB; 293 workspace + 96 Studio Rust |
| P4-14 | Phase 4 re-review r5 (`phase-4-review-r5.md`) | QA / reviewer | CHANGES_REQUIRED | `ff7403d`: **R1 Medium** far/edge secondary beyond ±32 window false-accept (ref150, speaker 145+0.51·112, sep 38 → proposal PSLR 30.488 dB; sep 33–50; edge 0/299; noise estimator counts far tap as noise); **R2 Medium** noisy measurement chirp false-accept (uniform .05 A=.51 8/20 seeds → 8.768 dB; Gaussian 17/30; pure noisy singles 30/30 fake taps; sigma scaled from deconvolved IR); **R3 Medium** fractional near-threshold/noisy false-accept (off .01 A=.502 uniform .005 21/50 conclusive; off .1 A=.51 noise .01 → 7.032 vs true 5.849; off .25 A=.6 Gaussian .05 → 10.646; lattice snapping under noise biasing ratio); L1–L4 low |
| P4-15 | Phase 4 r5 remediation: fail-closed full-range/edge coherent residual gate, raw-domain measurement noise scaling, remove noisy lattice snapping/underestimated uncertainty, gate single branch & conclusive policy; adversarial matrix incl exact r5 repros; docs | Analysis engineer | DONE | `bbdb82f`: full valid-lag residual OMP incl truncated edges; residual/MAD noise never counts arrivals as noise; single/legacy branches gated; joint covariance 5σ + ill-conditioned refuse; raw measurement-domain sigma; noisy snapping removed; r1 sep38 refuse 5.849, sep32–50/edges refuse, noisy far refuse; r2 measurement noisy 30/30+180 pure singles accepted no fake; r3 fractional noisy 50/50 refuse; 298 workspace + 96 Studio Rust |
| P4-16 | Phase 4 re-review r6 (`phase-4-review-r6.md`) | QA / reviewer | CHANGES_REQUIRED | `3c3fd65`: 2 Medium — **R1** smooth non-delta noisy far secondary false-accept via single-branch 4.5σ hidden bound vs 8σ non-delta extraction (Gaussian ref pulse150 + speaker145+0.51 pulse105 + noise σ.08 → proposal PSLR 24.13 dB; 14/20 seeds; chirp raw output noise .2/.4/.8 → 14/20,16/20,11/20 false accept from deconvolved-SNR gate); **R2** accepted below-gate noisy taps overstate PSLR (A=.4/σ.08 → 20.826 vs true 7.959; A=.48 → 21.95 vs 6.375; smooth A=.4 → 26.547); L1–L4 low; r5 far/edge/fractional fixed; gates Rust 96/298/Python 308 OK, FE blocked missing npm cache |
| P4-17 | Phase 4 r6 remediation: unify smooth/delta coherent hidden-tap detection (same threshold/orthogonalized energy, raw-domain measurement noise gate), honest below-gate PSLR reporting; adversarial smooth/measurement/noisy PSLR matrix | Analysis engineer | DONE | `2681cbe`: unified hidden-tap geometry gate (4.5σ delta/8σ smooth, perp_min orthogonalized vs atom+delay derivative, truncated-edge floor), single branch requires noise+hidden bound below gate; raw-output residual SNR for measurement; accepted PSLR from structural bound + 1.645σ; r6 smooth seed500 refuse 6.0, 0/20 seeds A=.51/.55/.6, measurement .2/.4/.8 0/60 proposals, accepted low-noise PSLR err ≤.46 dB, max overstatement +.10 dB/180; 303 workspace + 96 Studio Rust |
| P4-18 | Phase 4 re-review r7 (`phase-4-review-r7.md`) | QA / reviewer | CHANGES_REQUIRED | `f1ef4ec`: 2 Medium — **R1** near-collinear/edge-truncated hidden arrivals conclusively accepted (clean smooth ref pulse150, speaker145+0.51@144.65 sep0.35 → PROPOSAL 19.203 dB; sep0.5 → 11.706; noisy smooth/edge; delta interior sep.35 σ.012 → 9.428; edge p=0/299 sep+.35 → 13.93; hard-coded edge floor `.01*E` overestimates actual perp 9.57e-4–5.56e-3; hidden bound/derivative vs candidate_score mismatch); **R2** accepted noisy below-gate multi-tap PSLR overstates (measurement chirp [1,.3] σ.02 → +1.98 dB, 100-seed mean +.505, 19 accepted; direct delta/smooth +1.13 dB; margin fails conditional selection); Lows; r6 probes fixed; gates FE 186/build/axe, Studio 96, root 303, Python 308 all pass |
| P4-19 | Phase 4 r7 remediation: exact near-collinear/edge hidden-tap geometry (same orthogonalization atom+derivative, actual truncated perp, no .01 floor, account primary inflation), unbiased/conservative accepted below-gate PSLR (calibrated margin/clamp/refuse), exact r7 repros + randomized sweeps | Analysis engineer | DONE | `602f77d`: unified OrthBasis atom+delay derivatives + exact truncated perp; hidden_ratio with primary lower bound; near-collinear noisy multi-tap fail-closed; adaptive conservative PSLR margin; r7 near-collinear clean/noisy/edge all refuse; 0/100 measurement sweep accepted; direct sweeps max error +0.055 dB; 310 workspace + 96 Studio Rust |
| P4-20 | Phase 4 re-review r8 (`phase-4-review-r8.md`) | QA / reviewer | CHANGES_REQUIRED | `9c32102`/`4de33ed`: r8 2 Medium — **R1** noisy near-collinear hidden arrivals conclusive accept: delta spurious-noise-tap bypass (len300 145+0.51·sinc(144.65) σ.012 seed4 → PSLR 23.739; σ.02 → 19.286; edges seeds; 122 accepts/117 groups; hidden bound only single fits, correlation guard misses truncated edges); smooth absorbed-offset scan gap (145+0.51·pulse(145.35) σ.006 seed2 → 8.094; true separation relative fitted ~.23–.27 < .35 non-delta scan); **R2** accepted noisy below-gate PSLR overstates (delta .4 sep.35 σ.02 → 18.66 vs 7.96; smooth .3→14.23 vs 10.46; omitted absorbed energy/spurious coefficients); r7 exact + r6/r5/r4 693-run + gates all pass; Lows |
| P4-21 | Phase 4 r8 remediation: apply hidden/absorbed bounds to multi-tap branch, robust extra-tap resolution, fix truncated edge correlation normalization, extend non-delta absorbed scan grid, exclude absorbed energy in PSLR or fail closed; exact r8 repros/sweeps; docs | Analysis engineer | DONE | `41e2ad3`/`282e5a9`: unified hidden scan .22 dense grid delta+smooth; robust extra-tap rule (1.5x threshold or ≥25% primary) so noise peaks can't disable hidden; hidden bound in multi-tap; untruncated autocorrelation + atom/derivative edge pair detection; r8 exact R1a/R1b/R2a/R2b all refuse 6.0; delta/smooth sweeps 96+96 zero above-gate, R2 sweep 0 accepted/81 refused; clean singles/far controls honest; 316 workspace + 96 Studio Rust |
| P4-22 | Phase 4 re-review r9 (`phase-4-review-r9.md`) | QA / reviewer | CHANGES_REQUIRED | `a2210a6`/`b6f2da1`: 3 Medium — **R1** strong far tap disables hidden bound (smooth hidden .51@sep.35 + far .2@lag-35 σ.006 seed2 → 16.840 vs true 5.227; delta σ.012 seed4 → 15.510); **R2** measurement hidden scan keeps .35 floor missing .22–.35 absorbed (chirp len128 sep.35 A=.51 σ.01 seed1 → 11.765 vs 5.849, 5/5 seeds; both-channel; below-gate overstate +5.4 dB); **R3** low-noise/wide-pulse smooth hidden understated + fixed .22 floor skips absorbed (σpulse1.5 sep.35 σ.001 len64 A.6 seed20 → 7.533 vs 4.437; σpulse.8 edge → 6.287 vs 5.849; delta sep .22/.25 A.6 → 8.06/9.29 vs 5.85/4.44); r8 exact/repro sweeps + r4 693-run + gates all pass; Lows refusal trade/README |
| P4-23 | Phase 4 r9 remediation: apply hidden bound to every fit including strong-resolved multi; uniform full-range dense absorbed scan (no .35/.22 floor) for delta/smooth/measurement/ref-noise; fix wide-pulse hidden ratio/perp; fail closed when noisy hidden cannot be bounded; exact r9 repros/sweeps; docs | Analysis engineer | DONE | `6d52b00`/`dddcbd2`: unconditional hidden bound (strong_multi bypass removed), identical floorless .10–.35 dense scan for impulse/measurement, residual coherent amplitude + primary inflation compensation; r9 exact R1/R2/R3 all refuse; measurement matrix 80 above 0 accepts, R3 60 above/0 below accepted, randomized 57/63 0 accepted, overstate 0; clean controls honest; 326 workspace + 96 Studio Rust |
| P4-24 | Phase 4 re-review r10 (`phase-4-review-r10.md`) | QA / reviewer | IN_PROGRESS | `dddcbd2`; independent re-review on dev |

## Later phases (not started)

| Phase | Scope | Gate |
|---|---|---|
| P2 | USB HID adapter, CLI, pure-Rust stateful simulator | **DONE — offline gate accepted (`phase-2-review-r2.md`)** |
| P3 | Tauri 2 + React/TS Studio UI against simulator | **DONE — offline gate accepted (`phase-3-review-r2.md`)** |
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
