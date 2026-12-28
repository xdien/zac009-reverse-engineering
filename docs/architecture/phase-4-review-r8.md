# ZAC Studio — Phase 4 Independent Re-Review r8 (P4-20)

- **Branch / HEAD:** `feat/zac-studio-p4-review-r8` at `832f237`
  (`docs: complete r7 hidden-tap geometry and start Phase 4 re-review r8`);
  worktree clean at start and at report time apart from this report.
- **Review scope:** P4-19 remediation window `0525100..832f237`
  (`602f77d` analysis fix, `832f237` task-board), reviewed independently
  against `docs/architecture/phase-4-review-r7.md` and the r4/r5/r6 findings.
  Prior remediation reports and task-board claims were not treated as
  evidence. Wider Phase 4 scope was rechecked for scope/security regression.
- **Out of scope / not performed:** 4D hardware characterization; H1/H2/H3
  remain NOT_REQUESTED/unauthorized. No hardware, HID, USB, UART, audio
  capture/playback, `/dev/hidraw*`, device node, network installs or live
  audio were used.
- **Reviewer:** independent QA/reviewer; only
  `docs/architecture/phase-4-review-r8.md` was written.
- **Environment:** offline Linux host, Node `v22.23.4`, npm `10.9.9`,
  rustc/cargo `1.100.1`; `CARGO_TARGET_DIR=/tmp/zac-studio-target`; frontend
  gate ran from the offline npm cache. Independent `/tmp` probe crate with own
  LCG uniform/Gaussian/one-sided/sparse noise, deltas, ideal sinc/fractional
  atoms, sampled Gaussian pulses and synthetic measurement chirps (not worker
  remediation tests); all probe crate, target dirs, FE `node_modules`/`dist`,
  `src-tauri/gen`, `__pycache__` and logs were removed.
- **Date:** 2026-12-28.

## Verdict: **CHANGES REQUIRED** — Phase 4 offline exit gate not accepted

No **Blocker** or **High** defect was found (no hardware/security path, no
fabricated ACK/readback/audio claim, proposal/refusal safety flags unchanged).
All reproduced gates pass: FE `npm ci --offline`, 18 files / 186 tests, axe
accessibility 2/2, build; Studio fmt/clippy/96 Rust tests; root CI fixtures
73/6/26, Python 308 skipped=7, Rust 310, fmt/clippy/diff clean.

The **exact r7-medium repros are fixed conservatively** and all reproduced
r4/r5/r6/clean matrices pass. However the r7 R1/R2 defects are **not closed**:
neighboring seeds/seeds and absorbed near-collinear geometry still produce
conclusive above-gate proposals and accepted below-gate PSLR overstatement.
Two **Medium-severity, blocking** defects remain:

1. **R1 (Medium, blocking) — noisy near-collinear hidden arrivals are still
   conclusively accepted above the gate** through two distinct mechanisms:
   - **R1a (delta/spurious noise tap):** a 4.5σ noise-peak second tap is
     accepted into a 2-tap fit, the true near-collinear hidden arrival stays
     absorbed in the primary, the hidden-tap bound is skipped because
     `fit.coefs.len() != 1`, and the near-collinear fail-closed check only
     inspects fitted atom pairs (correlation below `0.05`, including
     edge-truncated near-adjacent atoms). Example: delta `len=300`,
     `delta[145]=1 + 0.51*sinc(n-144.65)` (`sep=0.35`, true **5.8486 dB**)
     with Gaussian speaker noise `σ=.012 seed=4` returns **conclusive
     PSLR 23.7394 dB** (`lag=4.8876`, spurious second tap `58.479`,
     `corr=.039`); `σ=.02 seed=4` returns **19.2864 dB**.
   - **R1b (smooth non-delta absorbed-offset scan gap):** the single-tap fit
     shifts ~`0.11` samples toward the hidden secondary, so an admissible
     `0.35`-sample hidden arrival sits `~0.23–0.27` samples from the fitted
     delay. `hidden_tap_ratio_bound` skips delays within `0.35` of the fitted
     tap and scans offsets `>= 0.35` for non-delta (`HIDDEN_SCAN_OFFSETS`;
     only delta was given the `0.24` absorbed scan), so the actual absorbed
     geometry is never evaluated and the bound underestimates the hidden
     ratio. Example: smooth `len=300`, reference pulse150 σ=.8, speaker
     pulse145 + `0.51*pulse145.35` with Gaussian speaker noise `σ=.006 seed=2`
     returns **conclusive PSLR 8.0939 dB** vs true **5.8486 dB**; the same
     failure occurs across lengths 128/256/300/512, edges, `amp=.6`, and
     noisy-reference traces (`len=128`, Gaussian reference noise `.003 seed11`
     → **7.2264 dB** vs **5.8486 dB**).
2. **R2 (Medium, blocking) — accepted noisy below-gate PSLR still overstates
   the true coherent ratio** by large margins for the same two mechanisms
   (not just the adaptive-margin selection tail):
   - **R2a (multi-tap spurious noise tap / omitted absorbed coherent energy):**
     delta `len=300`, speaker `145 + 0.4*sinc(n-144.65)` (`sep=0.35`, true
     **7.9588 dB**) with Gaussian noise `σ=.02 seed=4` returns **conclusive
     PSLR 18.6600 dB** (**+10.70 dB**); `amp=.48` → **19.1196 vs 6.3752**
     (**+12.74 dB**); `amp=.3` → **18.0712 vs 10.4576** (**+7.61 dB**);
     `len=128`, `amp=.501` → **18.7549 vs 6.0032** (**+12.75 dB**). The
     reported ratio is the tiny spurious noise-tap coefficient; the hidden
     coherent secondary is absent from the fitted coefficients and from the
     margin.
   - **R2b (single-branch absorbed bound):** smooth `len=300`, speaker
     `145 + 0.3*pulse145.35` with Gaussian noise `σ=.003 seed=5` returns
     **conclusive PSLR 14.2291 dB** vs true **10.4576 dB** (**+3.77 dB**);
     `len=128`, `amp=.48`, `σ=.006 seed=3` → **8.6101 vs 6.3752**
     (**+2.23 dB**); `len=512` sign `-1`, `amp=.501`, `σ=.006 seed=3` →
     **7.4263 vs 6.0032** (**+1.42 dB**). `single_ratio` underestimates the
     true hidden/primary ratio because the absorbed offset is skipped; the
     adaptive margin is only applied in the multi-tap branch.

Residual **Low** notes (non-blocking, precise) are listed below.

## Independent probe methodology

The reviewer built a separate temporary `/tmp` Rust binary with a path
dependency on `crates/zac009-analysis` (own LCG uniform/Gaussian/positive/
sparse noise, exact delta/sinc/fractional atoms, sampled Gaussian pulses,
synthetic measurement chirps; instruments for lengths 64–1024, rates/lag
edges, fractional primaries, both signs, reference-only/both-channel noise;
removed). Signal/noise helper definitions match the repository test
conventions so cited seeds are reproducible. It reproduced the exact r7
probes/seeds and 100-seed sweeps, then attacked absorbed near-collinear
geometry, noise-peak extraction, reference noise, multi-taps, and randomized
adversarial cases, and re-ran r4/r5/r6/clean/contract matrices. All probes
were CPU-only/local.

## R1 (Medium, blocking) — noisy near-collinear hidden arrivals conclusively accepted above the gate

- **Locations:** `crates/zac009-analysis/src/auto_ta/acoustic.rs`:
  `MIN_TAP_SEPARATION_SAMPLES = 0.35` `:62`;
  `HIDDEN_SCAN_OFFSETS` `:121-124` (starts at `0.35`);
  `HIDDEN_DELTA_SCAN_OFFSETS` `:128-136` and
  `HIDDEN_DELTA_MIN_SEPARATION = 0.24` `:138` (delta only);
  `NEAR_COLLINEAR_RHO_LIMIT = 0.05` `:148`;
  `OrthBasis` `:2734-2779`; `orthogonalize_atom` `:2789-2860`;
  `max_pair_atom_correlation` `:3510-3550`;
  `hidden_tap_ratio_bound` `:3556-3650`;
  extraction candidate/cost acceptance `:3690-3850`;
  `hidden_tap_ratio` computed only when `fit.coefs.len() == 1`
  `:3948-3963`;
  multi-arrival gate and `near_collinear_ambiguous` checking only fitted
  pairs `:4372-4395`; accepted reporting `:4448-4470`.
  README claims `crates/zac009-analysis/README.md:455-493`, `:582-586`.
- **Exact repro R1a — delta interior/edge, noisy spurious second tap bypass
  (true coherent ratio 0.51 = 5.8486 dB, 0.6 = 4.4370 dB):**
  - `len=300`, reference `delta[150]=1`, speaker
    `delta[145]=1 + 0.51*sinc(n-144.65) + Gaussian(σ=.012, seed=4)`:
    **PROPOSAL** `conclusive=true lag=4.8876
    peak_to_sidelobe_ratio_db=23.7394 second_lag=58.479
    second_peak_correlation_abs=.0389` (+17.9 dB overstatement).
    `σ=.02 seed=4` → **PROPOSAL** `lag=4.8894 PSLR=19.2864 second=58.477
    corr=.0639`; `amp=.6 σ=.012 seed=4` → **PROPOSAL PSLR=24.2289**.
  - Same interior construction at edge `primary p=0`, `sep=+0.35`,
    `amp=.51 σ=.012 seed=4` → **PROPOSAL** `lag=149.867 PSLR=23.7364
    second=58.483 corr=.0401`.
  - `len=64`, `primary=0`, `sep=0.36`, `amp=.6`, Gaussian `σ=.006 seed9001`
    → **PROPOSAL** `lag=31.861 PSLR=25.7317 second=30.785 corr=.0239`.
  - `len=256`, `primary=255`, inward `sep=0.4` (`secondary=254.6`),
    `amp=.51`, `σ=.006 seed=1` → **PROPOSAL** `lag=-126.869
    PSLR=21.4021 second=-125.847 corr=.0319`; `amp=.6 seed=5` →
    `PSLR=24.1976`.
  - Breadth: focused seed sweep found 122 above-gate conclusive accepts over
    117 delta parameter groups (seed4 at Gaussian `.012/.02`, plus seed1/5/
    9001 edges; amplitudes .51/.6); `amp=.51` and `.6` at `.006`/`.012`/`.02`
    all produce conclusive accepts.
- **Exact repro R1b — smooth non-delta absorbed near-collinear single-tap
  accept (true 0.51 = 5.8486 dB, 0.6 = 4.4370 dB):**
  - `len=300`, reference `gaussian_pulse(150, σ=.8)`, speaker
    `gaussian_pulse(145, .8) + 0.51*gaussian_pulse(145.35, .8)` + Gaussian
    speaker noise `σ=.006 seed=2`: **PROPOSAL** `conclusive=true
    lag=4.8818 PSLR=8.0939 second_lag=None corr=0` (reported PSLR 2.25 dB
    more optimistic than the true 5.8486 dB hidden ratio).
  - `len=128` (reference center 64, speaker center 59),
    `sep=0.35 amp=.51 σ=.006 seeds 2/3/5` → **PROPOSAL PSLR
    8.4604/8.6304/7.1000**; `amp=.6 seed=3` → **8.8386**.
  - `len=256`, speaker center 2, `sep=.35 amp=.51 σ=.006 seed=2` →
    **PSLR 6.8076**; `amp=.6 seed=2` at edge → **7.4314** (and `len=300`
    center 145 `amp=.51 seed=2` above → **8.0939**).
  - `len=512`, speaker center 251, inward `sep=.35` (`secondary=250.65`),
    `amp=.51 σ=.006 seed=3` → **PROPOSAL lag=5.1155 PSLR=7.5019**;
    `amp=.501` (below gate true 6.0032) → **PSLR 7.4263**.
  - Reference-noise variant: `len=128`, primary 59, `sep=.35`,
    `amp=.51`/`.6`, **reference** Gaussian noise `.003 seed11` → **PROPOSAL
    PSLR 7.2264 / 7.0105**.
  - Focused smooth sweep (partial length strata completed) found 59
    above-gate conclusive accepts over 42 parameter groups; `amp=.51/.6` at
    `.006` across lengths/edges/seeds all affected; not an isolated seed.
- **Root cause:**
  1. **R1a:** `hidden_tap_ratio` is computed/used only for single-tap fits
     (`acoustic.rs:3948-3963`, single branch `:4478-4560`). A 4.5σ (delta) /
     8σ (smooth) noise-peak candidate accepted into a multi-tap fit makes
     `fit.coefs.len() >= 2`; the fit's true secondary is either absorbed into
     the primary/delay ridge or not extractable at the `0.35` guard, while the
     spurious far noise tap has fitted-atom correlation below `0.05`.
     `near_collinear_ambiguous` (`:4378-4381`) only checks fitted atom pairs,
     not absorbed residual/near-collinear energy, and `max_pair_atom_correlation`
     (`:3510-3550`) is normalized with truncated edge atoms: near-adjacent
     truncated atoms at trace edges give ~`0.03–0.04` (< `0.05`), so even the
     edge-adjacent noise taps pass. The multi-tap branch then reports PSLR from
     the tiny spurious coefficient with no hidden bound.
  2. **R1b:** a single LM fit absorbs part of a near-collinear secondary and
     shifts the fitted delay toward it (e.g. `len=300` true primary lag `5.0`,
     fitted lag `4.8818`, hidden true lag `4.65` → relative separation
     `0.2318 < MIN_TAP_SEPARATION_SAMPLES=0.35`). `hidden_tap_ratio_bound`
     skips any candidate delay within `min_separation` of a fitted delay
     (`:3609-3618`), and for non-delta its candidate grid is only
     `base ± HIDDEN_SCAN_OFFSETS` with offsets `>= 0.35`; the absorbed range
     `(0.24,0.35)` is never evaluated for non-delta (only delta got
     `HIDDEN_DELTA_MIN_SEPARATION=0.24`). Evaluating at `base ± 0.35` has
     larger orthogonalized energy / smaller `B(d)`, so `hidden_ratio` falls
     below the gate and a noisy single fit accepts conclusively. This also
     occurs with reference-only noise because the same delay shift is present.
- **Minimal fix:**
  1. Do not allow a weak/noise-peak extra tap to disable hidden confidence:
     apply a conservative hidden/absorbed-secondary bound in the multi-tap
     branch too (against all fitted atoms/derivatives and residual energy),
     require any rejected/extra tap to be robustly resolved (not a single
     threshold-crossing noise peak), and make the near-collinear fail-closed
     test cover absorbed residual energy and truncated edge geometry rather
     than only fitted-pair correlation `> 0.05`. Fail closed `AmbiguousPeak`
     whenever an above-gate near-collinear/absorbed arrival cannot be
     excluded.
  2. Extend the non-delta hidden scan to absorbed offsets (e.g. a dense grid
     down to the maximum single-fit absorption range consistent with
     admissible secondary amplitudes; delta already scans from `0.24`, but
     absorption for `amp>=.51` at `sep=.35` can reach ~`0.22` relative
     separation) and derive the scan floor/accepted-length tradeoff
     consistently with extraction separation; recalibrate single-branch
     conservatism so clean/low-noise smooth singles still accept.
  3. Add regressions for noisy near-collinear hidden above-gate smooth/delta
     at interior/edges/fractional/reference-noise across seeds
     (`seed4` delta `.012/.02`, `seed9001`, smooth seed2/3/5 `.006`, etc.),
     requiring no conclusive proposal above gate and refusals below gate;
     update README `:465-493` and `:582-586` claims (currently "absorbed
     offsets around the 0.35-sample resolution guard are deliberately refused"
     and "near-collinear clean/noisy smooth/delta pairs deliberately refused"
     are contradicted).

## R2 (Medium, blocking) — accepted noisy below-gate PSLR overstates the true coherent ratio

- **Locations:** multi-arrival ratio/reporting `:4318-4470` (ratio from fitted
  `coefs`, adaptive k at `:4453-4468`), single-branch reporting
  `:4478-4560`, hidden bound `:3556-3650`. README claims `:470-493`,
  `:576-586` ("accepted PSLR is a conservative lower bound ... max error
  ≤0.1 dB and mean ≤0").
- **Exact repros:**
  - **R2a multi-tap noise peak (delta `len=300`, reference `delta[150]=1`):**
    - speaker `delta[145]=1 + 0.4*sinc(n-144.65)`, Gaussian speaker noise
      `σ=.02 seed=4`: true **7.9588 dB** → **PROPOSAL PSLR 18.6600 dB
      (+10.70)**, `second=58.476 corr=.0684`.
    - `amp=.48` same noise: true **6.3752** → **19.1196 (+12.74)**.
    - `amp=.3`: true **10.4576** → **18.0712 (+7.61)**.
    - `sep=.5 amp=.4`: true **7.9588** → **18.3232 (+10.36)**.
    - `len=128`, primary 59, `sep=.35 amp=.501`, Gaussian `σ=.02 seed=4`:
      true **6.0032** → **18.7549 (+12.75)**, second `-27.528 corr=.0686`.
  - **R2b single-branch absorbed smooth:**
    - `len=300`, speaker `145 + 0.3*pulse(145.35,.8)`, Gaussian `σ=.003
      seed=5`: true **10.4576** → **PSLR 14.2291 (+3.77)**, fit lag `4.9226`.
    - `len=128`, primary 59, `amp=.48`, Gaussian `σ=.006 seed=3`: true
      **6.3752** → **PSLR 8.6101 (+2.23)**.
    - `len=512`, center 251, inward `sep=.35`, `amp=.501`, Gaussian `.006
      seed=3`: true **6.0032** → **PSLR 7.4263 (+1.42)**.
  - The far-separated direct 100-seed sweeps match the worker claims exactly
    (all accepted errors ≤ +0.072 dB/max, mean ≤0; e.g. smooth .3 σ.02 mean
    −1.202 max −.157; smooth .2 max −.250; delta .3 σ.02 mean −1.411 max
    −.058; delta .4 σ.01 max +.055; no accepted >+.2 dB; 0/1200 measurement
    noisy multi accepted), so the adaptive margin works for resolved
    far-separated multi-taps; the failure is omitted coherent/absorbed energy
    and spurious candidates in the near-collinear geometries above, not the
    margin arithmetic alone.
- **Root cause:** accepted PSLR is derived from fitted coefficients
  (`ratio_point_gate = ratio_point.hypot(structural_ratio)`) plus statistical
  `sigma_ratio`. In R2a the fitted coefficients are primary + small spurious
  noise tap; the hidden near-collinear coherent amplitude is absorbed and
  absent, so the adaptive margin cannot recover it. In R2b `single_ratio`
  takes `max(fitted_single_ratio, hidden_ratio)` but `hidden_ratio` is
  underestimated by the missed absorbed offset, and no selection/absorption
  correction is applied to that branch. Both directly contradict the README
  conservative lower-bound claim.
- **Minimal fix:** include absorbed/residual coherent energy in both the
  acceptance gate and the reported ratio (or fail closed when near-collinear
  absorbed coherent energy cannot be excluded); compute multi-tap ratio
  bounds from the full coherent model including hidden/absorbed components
  (not only fitted coefficients), and apply the same absorbed-offset bound
  fix from R1b to the single branch. Add accepted-PSLR honesty regressions
  for near-collinear below-gate noisy delta/smooth (including these seed4/3/5
  repros across lengths/edges/reference noise) asserting no accepted error
  above ~0.2 dB; correct README `:470-493`/`:576-586` claims.

## Prior r7 / r6 / r5 / r4 closure verification

- **r7 exact R1 repros now fixed conservatively:** smooth clean `sep=.35/.5`
  refused `AmbiguousPeak` (6.0); smooth noisy seed1 `.001/.006` refused;
  smooth edge seed5/1 refused; positive-only/sparse noise seeds 1–3 refused;
  clean smooth single accepted (`lag≈5`, PSLR ~240, no second tap); delta
  interior `σ=.012/.015 seed2` refused (`1.5555`/`6.0`), clean interior
  refused honest `5.8486`; delta edges `p=0/299 sep+0.35 seed9001` refused
  `6.0`; interior p=150 refused `6.0`.
- **r7 exact R2 repros:** measurement chirp Gaussian `.02 seed4` A=.3,
  Gaussian `.01 seed4` A=.4, uniform `.05 seed21`, Gaussian `.05 seed10`,
  both-channel `.02 seed14` all refused `AmbiguousPeak 6.0`; 100-seed sweeps
  for 12 measurement noise/amplitude/both-channel configurations all 0/100
  accepted (1200 refused); direct delta/smooth 100-seed sweeps reproduced
  conservative results above; 0 accepted >+.2 dB in those far-separated
  sweeps. **New near-collinear sweeps break both R1/R2 as detailed above.**
- **r6:** smooth seed500 refused; 20-seed sweep 2000–2019 0 proposals/20
  refusals; measurement uniform `.2/.4/.8` seeds 200–219 0/60 proposals;
  Gaussian `.2/.4` seeds 300–319 0/40 proposals; exact seeds refused; clean
  measurement single accepted (`lag 4.996`, PSLR 259.57) and clean below-gate
  A=.4 accepted exact `7.9588`.
- **r5:** clean far `A=.51` sep32–50 both sides 38/38 refused honest
  (`5.848596`, max abs error 0.0005); `A=.6/1.0` far 8/8 refused honest;
  length sweep 100/128/256/300/512/1000 refused; exact delta edges
  `0/1/2/297/298/299` 6/6 refused honest `5.8486`; fractional edges
  `.5/2/5/290/295/299.5` 6/6 refused `<gate`; noisy far 36/36 refused; clean
  far below-gate A=.4 sep38 accepted exact `7.9588` lag 5 second 43.
- **r4 fractional matrix:** independent 693-run matrix (offsets
  `0/.001/.01/.05/.1/.25/.5/.75/1/1.5/2`, amplitudes
  `.48/.49/.5/.501/.502/.505/.51/.52/.6`, clean/uniform `.005`/Gaussian `.05`
  ×3 seeds) reproduced: 385 above-gate runs, **0 conclusive false accepts**,
  0 above-gate refusal PSLR, 0 other errors; 44 below-gate accepted with max
  error 0.000; clean below-gate exact `6.3752/6.1961/6.0206/6.0032`, clean
  above-gate exact refusals `5.9859/5.9342/5.8486/5.6799/4.4370`.
- **clean/r3/r2 controls:** clean smooth singles σ .8/1.5/2, lengths
  128/256/512 accepted honest PSLR ~240; clean delta single accepted; clean
  measurement single accepted PSLR 259.57; clean measurement multi-taps
  A=.2/.3/.4/.48/.49/.5/.501 accepted exact PSLR and A=.502/.51/.6 refused
  honest; clean equal-close delta sep 1/2/5/12 both signs 8/8 refused at 0 dB;
  clean smooth/delta below-gate far/edge exact; clean delta sub-0.35 merged
  class documented (below).
- **Safety/typing:** every inconclusive/refusal was a typed refusal
  (`AmbiguousPeak` or other typed refusal); no `conclusive=false` proposal,
  no accepted PSLR below gate, no refusal PSLR ≥ gate, no low-PSLR proposal
  observed across all matrices; flags `proposal_only=true`,
  `requires_user_review=true`, `auto_apply=false`,
  `hardware_gate_required=true`, measured/dsp/hardware flags false.
  Workspace contract/golden tests pass; JSON/CSV shapes unchanged.

## Residual Low notes (non-blocking, precise)

- **L1 — clean sub-0.35 merged/resolution-limit accepts documented.**
  Clean delta `sep=.01 amp=.51` (primary 145) returns conclusive Proposal
  PSLR 79.955 with no second tap (similar at edge p=0 → 88.018); README
  `:548-553` explicitly documents overlapping arrivals closer than the
  0.35-sample guard as a merged model-relative class (not an exact hidden-tap
  gate). The stale illustrative range "0.20-0.27" is not exhaustive but the
  class/claim is documented Low, not this review's blocking finding.
- **L2 — conservative refusal trade (non-vacuous and documented).**
  Noisy measurement multi-taps are now refused 1200/1200 across 12
  amplitude/noise/both-channel 100-seed configurations even at low noise
  (`.005`/`.01`); README `:592-596` documents this as intentional (adjacent
  collinear chirp atoms exceed the noisy correlation limit). Pure noisy
  measurement singles remain non-vacuous: uniform `.005/.01/.02` and
  Gaussian `.01` accepted 20/20 each with bounded PSLR `[8.63,24.18]`,
  uniform/Gaussian `.05/.2` refused 20/20. Clean below-gate measurement
  multi-taps still accept honest exact PSLR. Over-refusal is truthful and
  non-blocking, but should be documented/traded after R1/R2 fixes.
- **L3 — README/test claim alignment tied to R1/R2.** README `:465-493`,
  `:582-586` claims near-collinear clean/noisy smooth/delta pairs are
  deliberately refused, that absorbed offsets around 0.35 are covered, and
  that dense-Gaussian spurious low-amplitude second taps are "not a false
  above-gate accept"; our R1/R2 repros contradict those claims. Internal
  remediation tests were loosened to `pslr <= true + 0.5` / `>= true - 5.0`
  in `tests/auto_ta_acoustic.rs` and `<= +0.5` tolerances in
  `tests/auto_ta_phase4_r6_remediation.rs`; their seed sets do not cover
  seed4/seed2/3/5 cases and therefore missed these defects. Update README
  and add the focused regressions after fixing.
- **L4 — r7 L1 dense-Gaussian spurious second tap is causal here.** The
  prior Low note ("rare spurious second tap on dense Gaussian direct delta
  singles ... not a false accept") becomes the mechanism for R1a/R2a when a
  near-collinear coherent secondary is present; it should be hardened along
  with the R1/R2 fix rather than kept as a bare Low note.
- **L5 — refusal clamping verified.** Single- and multi-branch refusals
  report `< gate` (`6.0` displayed via `gate - 1e-9` when fitted/honest
  values are above gate); no above-gate refusal value observed.

## Gates reproduced independently

| Gate | Command | Result |
|---|---|---|
| Frontend install | `cd apps/studio && npm ci --offline` | exit 0; 150 packages, 0 vulnerabilities |
| Frontend tests | `npm test -- --run` + targeted `npx vitest run src/test/accessibility.test.tsx` | **18 files / 186 tests passed**; axe file **2/2 passed** |
| Frontend build | `npm run build` | exit 0; Vite 66 modules, chunk-size warning only (`dist` removed) |
| Studio Rust format | `cd apps/studio/src-tauri && cargo fmt --all -- --check` | exit 0 |
| Studio Rust clippy | `cargo clippy --all-targets --offline -- -D warnings` | exit 0 |
| Studio Rust tests | `cargo test --offline` | **96 passed**, 0 failed |
| Root offline CI | `PYTHON_BIN=python3 CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/tmp/zac-studio-target ./scripts/ci.sh` | exit 0; fixtures `73 fixtures, 6 metadata, 26 protocol entries`; Python `Ran 308 tests — OK (skipped=7)`; Rust fmt/clippy clean; workspace Rust **310 passed**, 0 failed |
| Diff whitespace | `git diff --check` | exit 0 |
| Independent probe harness | temporary `/tmp` crate (own signals/noise; removed) | r7 exact fixes confirmed; new R1a/R1b/R2a/R2b repros found; r4/r5/r6 matrices passed |

## Scope, security, packaging, 4D

- **Changed files in remediation window `0525100..832f237`:**
  `crates/zac009-analysis/README.md`,
  `crates/zac009-analysis/src/auto_ta/acoustic.rs`,
  `crates/zac009-analysis/tests/auto_ta_acoustic.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r6_remediation.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r7_remediation.rs`,
  `docs/architecture/task-board.md`. No changes to `apps/studio/src/**`,
  `apps/studio/src-tauri/**`, contracts, screenshots, `package.json`/lock,
  Cargo files/lock, Tauri config/capabilities, `python-zac009/**` or
  `fixtures/**`.
- **No dependency/config/security drift:** no new dependencies/lockfiles;
  no new plugins/capabilities/permissions; proposal/refusal safety flags
  unchanged; no apply/stage/write action added; contract JSON/CSV shapes
  unchanged (contract tests pass). Static scan of added analysis code finds
  no `std::fs`, `std::net`, `std::process`/`Command`, `File::open`, `/dev/`,
  hidraw/hidapi/cpal/alsa, socket, audio/playback/capture, `unsafe`, FFI or
  hardware access.
- **Screenshots/docs:** screenshots unchanged: 54 PNG files, 54 README table
  rows; no UI change in this window. Packaging notes in
  `apps/studio/README.md` remain honest: Linux debug `.deb` documented;
  Windows/macOS/signed/release untested/unconfigured.
- **4D:** not performed and not authorized; H1/H2/H3 remain NOT_REQUESTED.
  No ACK, RAM readback, measured audio effect or verified EEPROM persistence
  equivalence is claimed; no real acoustic/hardware capture or live audio
  adapter exists in this change.

## Roadmap Phase 4 scope / exit

- **4A analysis foundation:** delivered/verified; no regression.
- **4B Auto EQ:** M1/M2/L2/L6 closure retained; no regression.
- **4C Auto Time Alignment:** exact r7 R1/R2 repros and r4/r5/r6/clean
  matrices pass, but **R1a/R1b noisy near-collinear hidden false accepts** and
  **R2a/R2b accepted noisy below-gate PSLR overstatement** remain; Low
  residuals L1–L5 listed above.
- **4D hardware characterization:** not performed/authorized; any future real
  measurement/write requires explicit owner authorization with scope,
  hardware gate/baseline, reversible A/B/A tests, write/restore confirmation,
  operator measurements and a separately approved live audio capture adapter.
- **Exit gate P4 offline:** **CHANGES REQUIRED** until R1 (near-collinear/
  absorbed/noise-peak hidden above-gate conclusive accepts across delta and
  smooth, edges/reference noise) and R2 (accepted below-gate PSLR
  overstatement from the same geometries) are fixed, regression-tested, and
  README claims corrected. No Blocker/High found; all reproduced gates pass.

## Residual verification limitations

- Independent probes are synthetic (deltas, ideal sinc/fractional atoms,
  sampled Gaussian pulses, synthetic chirp measurement blocks, deterministic
  LCG uniform/Gaussian/one-sided/sparse noise); they are not hardware or real
  acoustic captures, and 4D/live audio remains intentionally absent.
- Probe sweeps are stratified/partial in places (e.g. focused smooth sweep
  lengths/positions were stopped after the cited sections due to the
  background time limit); the cited exact repros were independently rerun in
  a separate detail pass and are deterministic.
- All generated `node_modules`, `dist`, `src-tauri/gen`, target dirs,
  `__pycache__`, `/tmp` probe crate and logs were removed; worktree clean
  apart from this report.
