# ZAC Studio — Phase 4 Independent Re-Review r14 (P4-33)

- **Branch / HEAD:** `feat/zac-studio-p4-review-r14` at `e7912f7`
  (`docs: complete r13 whole-trace clean-skip remediation and start Phase 4
  re-review r14`); worktree clean at start and at report time apart from this
  report.
- **Review scope:** P4-31 remediation `edd7d48`
  (`fix(analysis): whole-trace clean-skip and localized-noise fail-closed`,
  integrated from the worker's untracked working tree; task-board update
  `e7912f7`), reviewed independently against `phase-4-review-r13.md` and the
  r12/r11/r10/r9/r8/r7/r6/r5/r4/r3/r2 findings. Worker remediation claims,
  task-board status and the remediation test suite were not treated as
  evidence.
- **Out of scope / not performed:** 4D hardware characterization; H1/H2/H3
  remain NOT_REQUESTED/unauthorized. No hardware, HID, USB, UART, audio
  capture/playback, `/dev/hidraw*`, device node, network install or live audio
  was used. Packaging/4D scope was checked for drift only.
- **Reviewer:** independent QA/reviewer; only
  `docs/architecture/phase-4-review-r14.md` was written.
- **Environment:** offline Linux host, `CARGO_TARGET_DIR=/tmp/zac-studio-target`,
  frontend gate from the offline npm cache. Independent temporary
  `/tmp/r14-probe` release crate with a path dependency on
  `crates/zac009-analysis`, its own LCG uniform/Gaussian generators matching
  the repository convention for cited seeds plus an independent splitmix64
  Box-Muller/uniform generator, delta/sinc atoms, sampled Gaussian pulses,
  windowed-sinc pulses, chirp measurement blocks, localized/masked noise
  injection, non-finite/denormal/signed-zero edge probes, and helpers enforcing
  safety-flag, refusal-clamping, finite-PSLR and accepted-PSLR honesty checks.
  All probe crate/target, logs, repo-generated `node_modules`/`dist`/
  `src-tauri/gen` and `__pycache__` were removed.
- **Date:** 2026-12-29.

## Verdict: **PASS** — Phase 4 offline exit gate accepted

No **Blocker**, **High** or **Medium** defect was found. The r13 R1 and R2
clean-skip bypasses are **closed** by independent reproduction and by broad
independent sweeps: localized/full-trace additive/reference noise at
`1e-12`–`1e-3` (and down to `1e-9`, `1e-12`, with tiny/denormal edge probes)
no longer produces above-gate conclusive proposals, and the exact clean-skip
certificate cannot be triggered by non-exact noisy merged data. The
conservative clean-control change (clean continuous-shift smooth fractional
and clean merged delta/smooth now fail closed as safe `AmbiguousPeak` below
gate) is assessed as a **documented conservative trade (Low)**, not a
contract/regression violation under the roadmap/document scope: exact clean
model-atom controls remain accepted with preserved golden lags/PSLRs, all
contract/UI/golden suites pass, and README/tests state the scope honestly.
Residual **Low** notes are listed after verification.

All reproduced gates pass: FE `npm ci --offline`, 18 files / 186 tests, axe
2/2, build; Studio fmt/clippy/96 Rust tests; root offline CI fixtures
73/6/26, Python 308 tests `OK (skipped=7)`, Rust fmt/clippy/workspace
**354** tests; `git diff --check` clean; 54 screenshots unchanged; no
dependency/security/scope drift.

## Closure of r13 findings (independent)

### R1 (localized support noise) — CLOSED

All 23 exact r13 R1-localized cases independently reconstructed (smooth len
32/64/100 speaker/reference/both localized uniform/Gaussian `1e-6`/`1e-5`;
delta len 64/100 and delta edge len 32 localized `1e-6`/`1e-5`) now refuse
`AmbiguousPeak` clamped at `5.999999999` (0 proposals, 0 above-gate, 0
overstatement). Independent localized-pattern probe across lengths
48/64/100/256/300, patterns full/support/peak/edge/quiet/far, speaker/
reference/both, uniform/Gaussian/repository and independent splitmix
generators at `1e-12`–`1e-3`:

- delta above-gate matrix: **2,880/2,880 refused** (all clamped), 0
  proposals, 0 accepted PSLR overstatement.
- smooth above-gate matrix: **3,840/3,840 refused** (3,838 clamped, 2 honest
  below-gate), 0 proposals, 0 overstatement.

### R2 (full-trace tiny noise) — CLOSED

All 5 exact r13 R2 cases independently reconstructed (delta len 100 sep
0.01/0.005 Gaussian `1e-9`; smooth len 100 sep 0.004 uniform `1e-9`, len 64
sep 0.02 Gaussian `1e-9`, len 100 sep 0.01 reference uniform `1e-9`) refuse
`AmbiguousPeak` clamped at `5.999999999`. Independent full-trace and
localized tiny-noise probes (`1e-15`–`1e-12`, uniform/Gaussian/independent)
on the above-gate smooth/delta merged geometries and on clean non-exact
fractional/merged controls: **48/48 refused**; denormal/subnormal noise
(`1e-310`, `1e-320`, `f64::MIN_POSITIVE`) refused.

### Root-cause verification

- The clean skip is now a literal whole-trace roundoff certificate:
  `exact_model_match_residual` (`crates/zac009-analysis/src/auto_ta/acoustic.rs:3871-3918`)
  re-solves fitted atoms at fitted delays without the `1e-12` Gram jitter and
  requires `residual_rms <= 1e-13 * y_rms` over every observation sample
  (`CLEAN_EXACT_RESIDUAL_RELATIVE_LIMIT = 1e-13`, `:207`; gate
  `:4240-4251`). No quiet-region, far-region or residual-magnitude allowance
  remains; `dense_smooth_fit_is_noiseless`,
  `delta_fit_far_residual_is_noiseless`, `needs_fractional_absorbed_scan`,
  `HIDDEN_GEOMETRY_NOISE_FLOOR` and the `HIDDEN_CLEAN_*` /
  `CLEAN_DELTA_*` constants are absent from code.
- Hidden bound always runs for non-clean fits (`:4280-4291`), including
  zero-sigma / residual-only fits; non-finite gate noise returns an infinite
  bound; refusal clamping and non-finite guards remain in both single and
  multi branches.
- The hidden atom orthogonal vector is explicit (`orthogonal: Vec<f64>`,
  `:2840`; `orthogonal_noise_kernel :2849-2883`; explicit
  `atom - basis * coords` norm at `:2937-2956`), removing the previous
  nearly-equal-energy cancellation floor; all 18 fractional low-floor scan
  offsets remain evaluated for every noisy fit (`HIDDEN_FRACTIONAL_MIN_SEPARATION
  = 0.001`; filtered scan `:3756-3762`).
- Legacy/noiseless single diagnostics are guarded by `fit.clean_exact` both
  for the legacy branch (`:4870-4873`) and for the missing-PSLR conclusive
  exception (`:4694-4697`, `:4983`), so localized in-support noise cannot take
  the legacy path.

## Exact clean-certificate attack / edge probes

- **Exact clean golden noise attack:** clean delta integer/fractional single
  and smooth integer single with noise at `1e-15, 1e-14, 3e-14, 5e-14, 1e-13,
  5e-13, 1e-12, 1e-11, 1e-10, 1e-9, 1e-7, 1e-6, 1e-4, 1e-3` (uniform/Gaussian/
  independent splitmix; full/support/peak-window/edge/quiet-far masks;
  speaker, reference and both channels; 1,456 variants) produced **0**
  matches to the clean legacy/model baseline PSLR; above-gate/legacy
  diagnostics were denied or converted to honest single-arrival reporting.
- **Signed zero / scaling / near-zero RMS:** `-0.0` zeros in an otherwise
  clean delta single accepted with preserved lag and PSLR; amplitude scaling
  `1e-5`–`1e100` accepted with identical lag (`1e-10` correctly refused
  `LowEnergy`); all-zero, empty, short (4 samples) and NaN sample-rate inputs
  refused safely (`LowEnergy`, `EmptyTrace`, `TraceTooShort`,
  `InvalidSampleRate`).
- **Non-finite:** 18 NaN/±Inf variants on reference peak/zero/edge, speaker
  peak/zero/end, measurement reference/speaker outputs and test input all
  refused with `NonFiniteSample`/`NonFiniteResult` and safe refusal flags;
  no panic, NaN leak or acceptance. NaN sample-rate config refused
  `InvalidSampleRate`.
- **No `conclusive=false` low-PSLR proposal / missing finite PSLR:** every
  proposal across all probes was `conclusive=true` with safety flags fixed
  (`proposal_only=true`, `requires_user_review=true`, `auto_apply=false`,
  `hardware_gate_required=true`, measured/DSP/hardware-validated false), a
  finite PSLR `>= 6 dB` when present (missing PSLR only permitted for the
  documented noiseless single legacy contract), and every refusal was
  non-proposal/zero-write with finite PSLR `< 6 dB` when `AmbiguousPeak`.

### Residual Low — literal clean-certificate wording vs in-span/roundoff noise (non-blocking)

The certificate is a residual-threshold test, so additive noise that lies in
the fitted atom span is absorbed by least squares and does not raise the
residual: adding a scalar multiple of the exact fitted sinc atom or scaling
the single exact delta peak sample (speaker or reference peak only) still
takes the clean path at arbitrary amplitude (e.g. speaker peak-only `1e-3`
and `1.0`, reference peak-only `1e-3`, in-span atom coefficient `0.001/0.1/
1.0`). Observed outcomes remain valid exact single-arrival diagnostics (lag 5,
PSLR `239.999`/`319.366`, no secondary arrival, no above-gate claim), and
noise below the `1e-13` roundoff threshold (`1e-15`–`1e-13`) also cannot be
distinguished numerically; `1e-12`–`1e-3` noise outside the atom span was
denied/refused as above. README wording at
`crates/zac009-analysis/README.md:527-550` ("any additive or reference noise
anywhere in either trace ... perturbs the whole-trace residual above the
limit and denies the skip") is therefore slightly stronger than the literal
implementation; recommend qualifying it as noise that perturbs the residual
outside roundoff (`>= 1e-12` observed in sweeps) and noting that signal-
proportional/in-span perturbations are indistinguishable from amplitude
changes. This is a wording/precision Low, not a false-confidence or
gate failure.

## Always-on scan, prior matrices, honesty and conservative trade

- **Prior exact repros independently re-run:** r12 R1 8 delta + 2 smooth and
  R2 15 smooth/delta exact cases all refused; r10 F1–F3/F5 clamped and
  F4/F6 refused clamped; r11 7 exact edge/fractional repros clamped; r11
  fractional-edge matrix subset 150 cases: 0 proposals, 0 above-gate, 0
  overstatement (139 clamped, 11 honest). r2–r13 workspace suites all pass
  in the root gate (below).
- **Measurement/raw-output matrix:** 330 cases across clean single, below-
  gate A=0.4 and above-gate A=0.51/0.6 multi-taps at 1/2/4-sample separations,
  noise `1e-12`–`0.2`, uniform/Gaussian, speaker/reference/both: **0**
  above-gate conclusive accepts, **0** accepted PSLR overstatement (max
  overstatement ~`-7e-13` dB); 36 accepted proposals were clean/single/
  below-gate only, 111 clamped and 183 honest refusals. Clean measurement
  single and below-gate A=0.4 accepted with golden PSLR `7.9588` for the
  below-gate control.
- **Below-gate honesty matrix (560 cases, delta+smooth, A
  0.2/0.3/0.4/0.48, clean and noise `1e-9`–`3e-3`, seps 0.01–4):** 98
  accepted proposals, 0 overstatements (max overstatement ~`-7.5e-13` dB),
  453 clamped + 9 honest refusals. Pure single controls: 24 accepted
  (safe/finite PSLR), 88 conservatively refused; no fake large secondary.
  Far multi-taps: clean A=0.4 accepted with exact `7.9588 dB`; noisy
  A=0.4/0.2/0.1 at `1e-6`/`1e-4` conservatively refused `AmbiguousPeak`
  (documented r12 trade).
- **Randomized honesty (3,000 cases; own splitmix generator; lengths
  32–300, delta/smooth, pulse widths 0.8/1.5/2, interior/edge/fractional
  primaries, seps `0.0005`–`~1.85`, amps 0.1–0.9, clean and noise
  `1e-12`–`1e-2`, full/support localized/ref/both):** 294 accepted (236
  below-gate; 58 above-gate all at true separation `<= 0.0013` — the
  documented sub-0.001 merged/fitted-offset boundary where model-relative
  PSLR may reach +21.45 dB; max fitted lag offset 0.197 at the boundary),
  2,706 refused, **0 accepted above-gate outside the sub-0.001 boundary, 0
  accepted PSLR overstatement > +0.2 dB outside the boundary**.
- **Conservative refusal trade quantified:** above-gate noisy delta/smooth
  matrices refused 6,720/6,720; measurement above-gate 0 accepted; random
  2,706/3,000 refused; low-noise far multi refused. This is conservative
  refusal rather than false confidence; clean exact controls remain
  non-vacuous.
- **Sub-0.001 boundary:** explicit probes at sep `0.0005/0.001/0.002`
  (noisy A=0.51/0.6) all refused; the only above-gate accepts in the random
  matrix are true seps `< 0.0013` where the fitted-relative hidden offset is
  below the `0.001` scan floor, matching the documented README boundary
  (`README.md:650-670`).

## Clean-control regression judgment (assessed Low, non-blocking)

- **Remains accepted and non-vacuous (independent run):** exact clean delta
  integer single (lag `5.000000`, PSLR `319.366`), exact clean fractional
  delta single (lag `4.500000`, PSLR `240.192`), clean delta far multi A=0.4
  (lag `5.0`, PSLR `7.958800`), exact clean smooth integer single (lag
  `5.000000`, PSLR `240.000`), clean smooth integer far multi A=0.4 (lag
  `5.0`, PSLR `7.958800`), clean measurement single (lag `4.996443`, PSLR
  `259.571`), clean measurement below-gate multi (lag `5.0`, PSLR
  `7.958800`).
- **Now fails closed conservatively:** clean continuous-shift smooth
  fractional singles (len 64/100/128/256, offsets 0.25/0.5/0.75), clean
  merged delta (len 64 sep 0.01 A=0.51) and clean merged smooth (len 32 sep
  0.01 A=0.51), plus narrowband windowed-sinc fractional offset 0.5 — all
  `AmbiguousPeak` clamped at `5.999999999`, while integer-shift narrowband
  pulses remain accepted.
- **Assessment:** The deterministic interpolation/absorption mismatch
  (`~1e-6`) of sampled non-bandlimited Gaussian/windowed pulses and merged
  near-collinear atoms is numerically indistinguishable from `~1e-9` additive
  noise; the r13 R2/clean-skip guarantee ("any measurable noise denies the
  skip") and preservation of these non-exact clean accepts cannot both hold
  under a finite residual floor. The remediation chose the fail-closed
  certificate and updated README (`README.md:518-550`, `:631-670`,
  `:694-758`, `:993-1030`) and tests honestly (asserting safe
  `AmbiguousPeak` below gate rather than deleting coverage). Phase 4C
  roadmap/exit requirements (manual calculator, gated acoustic proposal,
  fractional exact-model recovery, reproducible synthetic examples, offline
  regression passing, no contract shape change) do not mandate acceptance of
  continuous-shift sampled smooth pulses; exact fractional recovery remains
  covered by delta/sinc atoms and the measurement/UI/contract suites pass
  unchanged. This is a documented conservative trade (functionality
  reduction for zero-noise non-exact smooth synthetic pulses only), not a
  preserved-contract violation or false-confidence bug. If product later
  requires clean Gaussian fractional singleton acceptance, a future
  deterministic-mismatch-subspace certificate (projecting residual orthogonal
  to the known sampled-waveform mismatch direction at roundoff tolerance)
  could preserve it without reopening the noise bypass; that is a non-blocking
  enhancement, not an r14 requirement.

## Gates reproduced independently

| Gate | Command | Result |
|---|---|---|
| Frontend install | `cd apps/studio && npm ci --offline` | exit 0; 150 packages, 0 vulnerabilities |
| Frontend tests | `npm test -- --run` + `npx vitest run src/test/accessibility.test.tsx` | **18 files / 186 tests passed**; axe **1 file / 2 tests passed** |
| Frontend build | `npm run build` | exit 0; 66 modules, Vite build succeeded, chunk-size warning only (`dist` removed) |
| Studio Rust format | `cd apps/studio/src-tauri && cargo fmt --all -- --check` | exit 0 |
| Studio Rust clippy | `CARGO_TARGET_DIR=/tmp/zac-studio-target cargo clippy --all-targets --offline -- -D warnings` | exit 0 |
| Studio Rust tests | `CARGO_TARGET_DIR=/tmp/zac-studio-target cargo test --offline` | **96 passed**, 0 failed (sum across 10 test binaries) |
| Root offline CI | `PYTHON_BIN=python3 CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/tmp/zac-studio-target ./scripts/ci.sh` | exit 0; fixtures **73 fixtures, 6 metadata, 26 protocol entries**; Python **308 tests, OK (skipped=7)**; Rust fmt/clippy clean; workspace **354 passed**, 0 failed (54 result lines) |
| Diff whitespace | `git diff --check` | exit 0 |
| Independent probe harness | temporary `/tmp/r14-probe` release crate (removed) | r13 R1/R2 exact fixed; sweeps/random/measurement/edges/honesty all pass with 0 above-gate/overstatement outside documented sub-0.001 boundary |

## Scope, security, packaging, 4D

- **Changed files in remediation window `74ec122..e7912f7`:** only
  `crates/zac009-analysis/README.md`,
  `crates/zac009-analysis/src/auto_ta/acoustic.rs`,
  `crates/zac009-analysis/tests/auto_ta_acoustic.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r5_remediation.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r9_remediation.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r12_remediation.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r13_remediation.rs` (new 1413
  lines / 6 tests) and `docs/architecture/task-board.md`. No changes to
  `apps/studio/src/**`, `apps/studio/src-tauri/**`, contracts/JSON/CSV
  goldens, screenshots, `package.json`/lock, Cargo files/lock, Tauri config/
  capabilities, `python-zac009/**` or `fixtures/**`.
- **No dependency/config/security drift:** no new dependencies, lockfiles,
  plugins, capabilities or permissions; proposal/refusal safety flags
  unchanged; no apply/stage/write action added; contract/golden tests pass.
  Added-line static scan of analysis source/tests finds no `std::fs`,
  `std::net`, `std::process`/`Command`, `File::open`, `/dev/`, hidraw/
  hidapi/cpal/alsa, socket, audio/playback/capture, `unsafe`, FFI or hardware
  access (only a test calibration `sequential_capture: false` field).
- **Screenshots/docs:** 54 UI PNG files under `apps/studio/screenshots/`
  unchanged; no UI change in this window. Packaging notes remain honest:
  Linux debug `.deb` documented; Windows/macOS/signed/release
  untested/unconfigured.
- **4D:** not performed and not authorized; H1/H2/H3 remain NOT_REQUESTED.
  No ACK, RAM readback, measured audio effect or verified EEPROM persistence
  equivalence is claimed.

## Residual Low notes (non-blocking, precise)

- **L1 — Clean-certificate wording vs in-span/roundoff noise.**
  `README.md:527-550` says any additive/reference noise anywhere in either
  trace perturbs the whole-trace residual and denies the skip. Noise lying in
  the fitted atom span (a multiple of the exact sinc atom or scaling the
  exact single peak sample) is absorbed by LS and keeps the residual at
  roundoff; sub-`1e-13` noise likewise cannot be distinguished. Observed
  outcomes are safe exact single-arrival diagnostics (no above-gate
  secondary/overstatement); qualify the wording as residual-perturbing noise
  outside roundoff/in-span.
- **L2 — Conservative clean-control fail-closed (documented trade).** Clean
  continuous-shift smooth fractional goldens and clean merged delta/smooth
  controls now refuse `AmbiguousPeak` below gate while exact clean model-atom
  controls remain accepted (details above). README and updated tests document
  this honestly; judged a Low conservative trade rather than a contract
  regression. Clean exact legacy/model-relative PSLRs (`319.4`/`240.2`/
  `259.6` dB) remain documented roundoff/model diagnostics, not hidden-tap
  resolution claims.
- **L3 — Conservative refusal volume.** Above-gate noisy delta/smooth
  matrices refuse 100% (6,720/6,720), measurement above-gate 0 accepted,
  low-noise far multi refused, and random matrix 2,706/3,000 refused. This is
  the intended fail-closed policy; accepted proposals remain non-vacuous
  (exact clean controls, below-gate A<=0.48 honest accepts, and boundary
  sub-0.001 merged accepts).
- **L4 — Sub-0.001 merged boundary remains inherently model-relative.**
  Accepted above-gate random cases at true sep `< 0.0013` report
  model-relative PSLR (up to +21.45 dB over true ratio) within the documented
  fitted-offset `< 0.001` scan-floor class; no accepts at sep `>= 0.002`.
  Keep this boundary wording aligned with the README.

## Roadmap Phase 4 scope / exit

- **4A analysis foundation:** delivered/verified; no regression.
- **4B Auto EQ:** M1/M2/L2/L6 closure retained; no regression.
- **4C Auto Time Alignment:** r13 R1 localized-noise and R2 full-trace
  tiny-noise clean-skip bypasses verified closed; exact whole-trace clean
  certificate and always-on low-floor hidden bound verified; prior r2–r12
  matrices and clean/golden/contract controls pass; conservative clean-control
  change documented and accepted as Low trade.
- **4D hardware characterization:** not performed/authorized; any future real
  measurement/write requires explicit owner authorization with scope,
  hardware gate/baseline, reversible A/B/A tests, write/restore confirmation,
  operator measurements and a separately approved live audio capture adapter.
- **Exit gate P4 offline:** **PASS** — no Blocker/High/Medium defect remains;
  offline analysis/optimization regression passes, reproducible synthetic
  examples and UI proposal/export contracts are intact, and residual Lows are
  non-blocking.

## Residual verification limitations

- Independent probes are synthetic (deltas, sinc atoms, sampled Gaussian and
  windowed-sinc pulses, chirp measurement blocks, deterministic LCG/splitmix
  uniform and Gaussian noise); they are not hardware or real acoustic
  captures, and 4D/live audio remains intentionally absent.
- Sweeps are stratified samples, not exhaustive proofs; exact cited r13/r12/
  r11/r10 repros are deterministic and reproducible with the repository's LCG
  convention.
- All generated probe crates/targets, logs, repo `node_modules`, `dist`,
  `src-tauri/gen` and `__pycache__` were removed; worktree clean apart from
  this report.
