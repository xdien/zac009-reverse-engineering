# ZAC Studio — Phase 4 Independent Re-Review r7 (P4-18)

- **Branch / HEAD:** `feat/zac-studio-p4-review-r7` at `7a56483`
  (`docs: complete hidden-tap geometry remediation and start Phase 4 re-review r7`);
  worktree clean at start and at report time apart from this report.
- **Review scope:** P4-17 remediation window `9f9dad4..7a56483`
  (`9d95e22` analysis fix, `7a56483` task-board), reviewed independently
  against `docs/architecture/phase-4-review-r6.md` and the r4/r5 findings.
  Prior remediation reports/task-board claims were not treated as evidence.
  Wider Phase 4 scope was rechecked for scope/security regression.
- **Out of scope / not performed:** 4D hardware characterization; H1/H2/H3
  remain NOT_REQUESTED/unauthorized. No hardware, HID, USB, UART, audio
  capture/playback, `/dev/hidraw*`, device node, network installs or live
  audio were used.
- **Reviewer:** independent QA/reviewer; only
  `docs/architecture/phase-4-review-r7.md` was written.
- **Environment:** offline Linux host, Node `v22.23.4`, npm `10.9.9`,
  rustc/cargo `1.100.1`; `CARGO_TARGET_DIR=/tmp/zac-studio-target`; npm cache
  restored (~84 MB), so the frontend gate ran this round. Independent `/tmp`
  probe crate; all probe crate, target dirs, FE `node_modules`/`dist`,
  `src-tauri/gen`/target, `__pycache__` and logs were removed.
- **Date:** 2026-12-28.

## Verdict: **CHANGES REQUIRED** — Phase 4 offline exit gate not accepted

No **Blocker** or **High** defect was found (no hardware/security path, no
fabricated ACK/readback/audio claim; proposal/refusal safety flags unchanged).
All reproduced gates now pass, including the previously blocked frontend gate:
`npm ci --offline`, 18 FE files / 186 tests (including axe accessibility),
build, 96 Studio Rust, 303 workspace Rust, 308 Python skipped=7, fixtures
73/6/26, fmt/clippy/diff clean.

The r6 exact R1/R2 repros are fixed **conservatively** (smooth seed 500 and
raw-noise measurement chirp refuse `AmbiguousPeak`; r6 R2 exact seeds refuse),
and all independently reproduced r5/r4 far/edge/fractional/clean matrices pass.
However the new unified hidden-tap geometry gate and the accepted-PSLR
reporting still contain two **Medium-severity false-confidence/correctness
defects**:

1. **R1 (Medium, blocking):** the hidden-tap confidence bound does not match
   the actual near-collinear extraction/screen geometry, and the delta branch
   hard-codes a floor that overestimates edge-truncated orthogonalized atom
   energy. Above-gate hidden second arrivals at admissible near-collinear
   separations (`0.35`/`0.5` samples) still return **conclusive proposals with
   PSLR far above the true 5.8486 dB** — including **clean, noise-free smooth
   Gaussian pairs** (`sep=0.35` → conclusive PSLR **19.2026 dB**; `sep=0.5` →
   **11.7059 dB**), noisy smooth/delta near-collinear cases, and delta
   fractional edge-truncated cases (`len=300`, primary at sample 0/299,
   `sep=+0.35`, noise σ=.006 → conclusive PSLR **13.93/13.89 dB**).
2. **R2 (Medium, blocking):** accepted noisy below-gate coherent multi-taps
   can still report PSLR **above the true coherent ratio** despite the new
   `1.645*sigma_ratio` margin, systematically for near-collinear raw
   measurement chirp pairs: e.g. measurement chirp `[1,0.3]` at Gaussian
   speaker noise .02 seed 4 reports **12.4398 dB vs true 10.4576 dB**
   (+1.98 dB), accepted 19/100 seeds with mean error +0.505 dB (12 seeds
   >+0.2 dB, 8 >+0.5 dB); direct delta/smooth tails reach +0.74/+1.13 dB on
   individual accepted proposals. This contradicts the README claim that
   accepted noisy multi-arrival PSLR is a conservative lower bound and never
   more optimistic than the uncertainty supports.

Residual **Low** notes (non-blocking, precise) are listed below.

## Independent probe methodology

The reviewer wrote a separate temporary `/tmp` Rust binary/crate with a path
dependency on `crates/zac009-analysis` (own LCG uniform/Gaussian/one-sided/
sparse noise, exact deltas, ideal sinc/fractional atoms, sampled Gaussian
pulses, synthetic measurement chirps, all lengths/rates/edges/offsets; not
worker remediation tests; removed). It reproduced the r6 exact repros and r5
far/edge/fractional matrices, then attacked the new `perp_min` / hidden-bound
geometry at separations 0.35/0.5/1.0, interior/edges, fractional atoms, clean
and noisy, smooth/delta/measurement, and ran 100-seed accepted-PSLR honesty
sweeps. All probes were CPU-only/local.

## R1 (Medium, blocking) — hidden-tap bound underestimates near-collinear and edge-truncated hidden arrivals; clean and noisy conclusive false accepts

- **Locations:** `crates/zac009-analysis/src/auto_ta/acoustic.rs`:
  `COHERENT_CANDIDATE_SCREEN_SIGMA = 3.0` `:77`;
  `ACCEPTED_PSLR_CONFIDENCE_K` `:87`;
  `HIDDEN_TRUNCATED_OVERLAP_FRACTION` `:113`;
  `candidate_score` orthogonalization against `existing_atoms` only
  `:3004-3065` (uses `gram_inv`/`overlap` at `:3036-3052`, no delay
  derivative); `hidden_tap_orthogonal_energy_min` `:3348-3407`, delta early
  return fixed floor `:3352-3359`; extraction candidate screen/cost check
  `:3464-3579`; `hidden_tap_ratio = significance_threshold * gate_noise_sigma
  / (max_coef * perp_min.sqrt())` `:3699-3712`; single-arrival gate
  `:4256-4282`. README claims `README.md:474-501`, `:555-575`.
- **Exact repro R1a — clean smooth Gaussian reference, near-collinear hidden above-gate secondary (`len=256`, default config):**
  - Reference = `gaussian_pulse(150.0, sigma=0.8, amp=1.0)`;
    speaker = `gaussian_pulse(145.0, 0.8, 1.0)` +
    `0.51 * gaussian_pulse(145.0 - sep, 0.8, 1.0)` (no noise).
    True secondary/primary coherent ratio is `0.51` = **5.848596 dB**
    (below the 6 dB gate; must refuse `AmbiguousPeak`).
  - `sep=0.35`: **PROPOSAL** `lag=5.0603`,
    `peak_to_sidelobe_ratio_db=19.2026`, `second_peak_lag_samples=5.73808`,
    `second_peak_correlation_abs=0.0915`, **`conclusive=true`** (+13.35 dB
    overstatement vs true 5.8486).
  - `sep=0.5`: **PROPOSAL** `lag=5.0000`, `PSLR=11.7059`,
    `second_peak_lag_samples=5.70122`, `second_peak_correlation_abs=0.2009`,
    **`conclusive=true`**.
  - Clean control `sep=1.0` refuses honestly `AmbiguousPeak 5.8486`; clean
    smooth single (`sep=0`) accepts.
  - With Gaussian speaker-only noise: `sep=0.35, σ=.001, seed=1` →
    **PROPOSAL** `lag=5.0603 PSLR=18.3816 2nd=5.77406 corr=.0877
    conclusive=true`; `sep=0.5, σ=.001, seed=1` → **PROPOSAL**
    `lag=5.0000 PSLR=11.2866 2nd=5.72291 corr=.1941 conclusive=true`;
    `sep=0.35, σ=.006, seed=1` → single-branch **PROPOSAL**
    `lag=5.1096 PSLR=6.6905 2nd=None corr=0 conclusive=true`. Seed sweep
    σ=.0005–.004 accepts most seeds at sep .35/.5; σ=.006 accepts single
    branch in the near-gate window. `sep=1.0/1.5/2.0` refused honestly.
  - Smooth edge: `len=256`, primary center `2.0`, secondary
    `center=2.35 A=.51`, Gaussian σ=.003 seed 5 → **PROPOSAL** `lag=148.0
    PSLR=12.1824 2nd=147.37 corr=.1225 conclusive=true`.
  - One-sided/sparse noise near-collinear smooth `sep=.35` (σ=.001, seeds
    1–3, positive-only uniform, sparse Gaussian, reference-only positive)
    all return conclusive proposals PSLR ~17.3–19.1 dB.
- **Exact repro R1b — delta interior near-collinear hidden above-gate secondary (`len=300`):**
  - Reference `delta[150]=1`; speaker `delta[145]=1 +
    0.51*sinc(n-144.65)` (secondary delay 5.35, separation .35), Gaussian
    speaker noise σ=.012 seed 2 → **PROPOSAL** `lag=5.0966 PSLR=9.4281
    2nd=None concl=true`; σ=.015 seed 2 → **PROPOSAL** `lag=5.0948
    PSLR=7.4918 2nd=None concl=true` (true 5.8486). Clean counterpart
    refuses honestly 5.8486.
- **Exact repro R1c — delta edge-truncated fractional hidden secondary (`len=300`):**
  - Reference `delta[150]=1`; speaker `delta[p]=1 +
    0.51*sinc(n-(p+0.35))`; primary lag interior but at sample boundary:
    - `p=0`, Gaussian noise σ=.006 seed 9001 → **PROPOSAL**
      `lag=149.9273 PSLR=13.9294 2nd=None corr=0 concl=true`;
    - `p=299`, same noise → **PROPOSAL** `lag=-149.0000 PSLR=13.8857`.
    - Same construction interior `p=150` refuses `AmbiguousPeak 6.0000`.
  - Breadth: lengths 128/256/512, both edges, separations ±.35, amplitudes
    .51/.55/.6, Gaussian/uniform .012, fractional primary centers .35/.5/
    `len-0.5` all produced conclusive proposals PSLR ~10.3–16.4 dB vs true
    5.8486; clean at sep .5 edge likewise. Sparse noise edge seed 1 →
    `PROPOSAL pslr=6.9772 2nd=149.635 corr=.3237 concl=true`.
- **Root cause:**
  1. The hidden bound uses the cost-improvement threshold
     `threshold*sigma/sqrt(perp_min)` with `perp_min` orthogonalized against
     the fitted atom **and its delay derivative**, but the extraction
     pipeline's `candidate_score`/significance orthogonalizes the candidate
     only against the existing atom(s) (`gram_inv`), while the single LM fit
     absorbs part of a near-collinear secondary into the delay/amplitude
     ridge. The actual residual after single fit is along the atom+derivative
     orthogonal complement, so the candidate matched-filter numerator/scaling
     is mismatched and the amplitude needed to pass the 3σ candidate screen/
     cost check can be much larger than the hidden-bound amplitude; the
     fitted `a_primary` is also inflated by the absorbed hidden tap, reducing
     `hidden_ratio` relative to the true primary amplitude. Therefore
     `hidden_ratio` can sit below the gate while an above-gate near-collinear
     secondary is silently missed or replaced by a spurious small tap (clean
     smooth `sep=.35` extracts a bogus `lag≈5.74` coefficient `.0915` and the
     multi branch accepts).
  2. For `model.delta`, `hidden_tap_orthogonal_energy_min` returns the fixed
     `truncated_floor = 0.01 * reference_energy` without scanning
     (`acoustic.rs:3352-3359`). Actual orthogonalized energies at trace edges
     are below that floor: for base center 0 / separation -0.35, `perp ≈
     9.57e-4 * reference_energy`; inward separation +0.35 `perp ≈ 5.56e-3`;
     fractional primary centers near edges are smaller still (e.g. center
     0.10 `≈5.9e-4`, center 0.35 `≈5.9e-3`, center N-0.5 `≈1e-5` for
     admissible truncated atoms). The bound therefore overestimates the
     hidden orthogonal energy at edges and makes `hidden_ratio` optimistic.
     README `:479-481` "delta sinc kernels use that truncated-overlap floor
     bound analytically" is false for edge-truncated atoms.
  3. R6 regression probes only used far separations (`20–80` samples) and
     edges without near-collinear fractional separations, so `sep=.35/.5`
     near-collinear clean/noisy smooth/delta cases were untested.
- **Minimal fix:**
  1. Make extraction and the hidden bound share the same geometric
     confidence criterion: orthogonalize candidate scoring/significance
     against existing atoms **and their delay derivatives** (or otherwise
     account for the derivative-ridge absorption), and derive the hidden
     ratio with a conservative lower bound on primary amplitude (not the
     absorbed single-fit coefficient) and a conservative upper bound on the
     undetectable hidden amplitude consistent with the 3σ screen and
     threshold/cost test. Fail closed (`AmbiguousPeak`) whenever an
     admissible above-gate hidden arrival cannot be excluded.
  2. Remove the delta analytic-floor shortcut: evaluate actual (or a rigorous
     truncated lower bound of) orthogonalized energy for admissible
     edge-truncated delta atoms, including fractional base delays and both
     separation signs; never return an energy above the true minimum.
  3. Add regressions for clean and noisy near-collinear hidden above-gate
     secondaries at separations 0.35/0.5/1.0, interior and edges, smooth
     Gaussian and delta, fractional primary/secondary offsets, uniform/
     Gaussian/one-sided/sparse noise, requiring `AmbiguousPeak` with reported
     PSLR `< gate` and no conclusive proposal; retain clean `sep=1.0`
     honest refusal and update README claims.

## R2 (Medium, blocking) — accepted noisy below-gate multi-tap PSLR still overstates the true coherent ratio (measurement near-collinear systematic)

- **Locations:** `crates/zac009-analysis/src/auto_ta/acoustic.rs` reported
  multi-arrival ratio `:4197-4206`
  (`ratio_point_gate + ACCEPTED_PSLR_CONFIDENCE_K * sigma_ratio`,
  `ACCEPTED_PSLR_CONFIDENCE_K = 1.645` `:87`) while acceptance uses the 5σ
  joint-covariance margin `:4130-4160`; README claims `README.md:470-473`,
  `:497-501`.
- **Exact repros — synthetic measurement chirp `len=128`, 500→16000 Hz amp
  0.8, reference output `shift(chirp,10)`, speaker output
  `shift(chirp,5) + A*shift(chirp,6)`, default config (true coherent ratio
  `A`, so true PSLR `-20 log10 A`; all true ratios below gate, acceptance
  allowed but PSLR must be honest):**
  - Gaussian speaker noise 0.02 seed 4, `A=0.3` (true 10.4576 dB) →
    **PROPOSAL** `lag=4.9399 PSLR=12.4398 2nd=3.75421 corr=.1696
    concl=true` (**+1.98 dB** overstatement).
  - Uniform speaker noise 0.02 seed 21, `A=0.3` → **PROPOSAL**
    `lag=5.0000 PSLR=10.8395` (+0.38 dB).
  - Gaussian 0.01 seed 4, `A=0.4` (true 7.9588 dB) → **PROPOSAL**
    `lag=5.0000 PSLR=8.6158 2nd=3.91112 corr=.2731 concl=true` (+0.66 dB).
  - Uniform 0.05 seed 21, `A=0.3` → **PROPOSAL** `lag=4.9441
    PSLR=11.9302` (+1.47 dB); Gaussian 0.05 seed 10, `A=0.3` →
    **PROPOSAL** `lag=4.9410 PSLR=11.8990` (+1.44 dB).
  - Both-channel noise (uniform reference output 0.02 seed 14, Gaussian
    speaker 0.02 seed 14), `A=0.3` → **PROPOSAL** `lag=4.9470
    PSLR=11.4369 2nd=3.78585 corr=.1809 concl=true` (+0.98 dB).
  - 100-seed sweeps (speaker-only unless noted, seeds 1–100):
    - Gaussian .02 `A=.3`: accepted 19/100, mean error **+0.505 dB**, max
      **+1.98 dB**; 12 accepted >+0.2 dB, 8 >+0.5 dB.
    - Gaussian .01 `A=.4`: accepted 10/100, mean +0.319 dB, max +0.66 dB;
      6 >+0.2, 3 >+0.5.
    - Uniform .05 `A=.3`: accepted 18/100, mean +0.443 dB, max +1.47 dB;
      12 >+0.2, 6 >+0.5.
    - Uniform .02 `A=.3`: accepted 56/100, mean −0.790 dB, max +0.38 dB;
      2 >+0.2.
    - Uniform .02 `A=.4`: accepted 2/100, mean +0.254 dB, max +0.27 dB.
    - Reference-only noise cases were conservative (negative errors), but
      both-channel noise also overstates (+0.98 dB example).
  - Direct delta/smooth accepted noisy below-gate taps are mostly
    conservative (negative mean) but have positive tails: delta `A=.3`
    σ=.02 accepted 100/100, mean −0.93 dB, max **+0.74 dB** (2 >+0.5);
    delta `A=.3` σ=.03 accepted 87/100, mean −1.16 dB, max **+1.13 dB**;
    delta `A=.4` σ=.01 max +0.28 dB; smooth `A=.3` σ=.02 accepted 100/100,
    mean −0.81 dB, max +0.45 dB; smooth `A=.4` σ=.01/0.005 max +0.16/+0.08
    dB. No inflated 20+ dB noise-floor PSLRs (r6 R2 exact regression holds).
- **Root cause:** the reported `ratio_point + 1.645*sigma_ratio` margin is a
  95% one-sided bound, not a valid upper bound conditional on passing the
  `ratio_point + 5*sigma_ratio < gate` acceptance test. For near-collinear
  measurement chirps (adjacent lag-1 atoms) the joint covariance `sigma_ratio`
  is large, so acceptance conditions on downward ratio point fluctuations
  larger than 1.645σ (selection bias); the point ratio is also biased low by
  near-collinear primary absorption. Accepted proposals therefore report PSLR
  optimistically above the true coherent ratio. The 100-seed sweeps also show
  a systematic positive accepted-error mean for measurement cases, beyond the
  ~0.2 dB honest tolerance. No safety-gate bypass: true ratios of the
  overstating examples are below 6 dB and all reported PSLRs remain above the
  gate; refusals clamp below gate correctly.
- **Minimal fix:** derive the reported accepted ratio from a confidence bound
  that remains conservative **conditional on acceptance** (e.g. use the same
  effective margin/selection-accounted upper bound as the gate, or report a
  bound no lower than the gate margin allows while still above the point
  estimate), and/or eliminate the near-collinear point-ratio downward bias in
  the joint fit. Add accepted-PSLR honesty sweeps for measurement chirp
  multi-taps at `A=.3/.4`, noise .01–.05 uniform/Gaussian and both-channel
  noise (plus direct delta/smooth near-gate noise) asserting no systematic
  overstatement (`error <= ~0.2 dB` mean/max tolerance) and no acceptance of
  above-gate ratios; correct README `:471-473`/`:497-501` to match.

## Prior r6 / r5 / r4 closure verification

- **r6 R1/R2 exact repros fixed conservatively:** smooth Gaussian seed 500
  (`A=.51 σ=.08`) refused `AmbiguousPeak 6.0000`; 20-seed seed sweep
  0 proposals / 19 Ambiguous / 1 safe pre-gate refusal; measurement chirp
  uniform 0.2/0.4/0.8 and Gaussian 0.2/0.4 exact seeds and 20-seed sweeps
  0 proposals (20/20 `AmbiguousPeak` each); r6 R2 exact delta `A=.4/.48/.3`
  σ=.08 and smooth `A=.4` σ=.05/.08, `A=.3` σ=.05 seeds refused, low-noise counterparts
  accepted with PSLR near true (delta A=.4 σ=.001–.01 mean error negative,
  range −0.93..−0.01 dB; smooth A=.4 σ=.0005–.001 −0.08..+0.02 dB); smooth
  pure noisy single accepts low noise / refuses high noise.
- **r5 far/edge regressions:** clean `A=.51` far sweep sep 32–50 both sides
  38/38 refused honest `5.848596`; clean `A=.4` far sweep 38/38 accepted
  honest `7.9588` with lag 5; clean delta edges `0/1/2/297/298/299` and
  fractional edge atoms `0.5/2/5/290/295/299.5` 12/12 refused honest
  `5.848596`; noisy far/edge (uniform .02/Gaussian .05, 5 seeds × 7
  positions × 2 levels × 2 noise types = 140) 0 proposals; lengths
  100/128/256/512/1024 and rates 44.1/48/96/192 kHz far sep 38 refused honest;
  noisy far/edge refusals all `< gate`.
- **r4 fractional near-gate matrix:** independent matrix offsets
  `0/.001/.01/.05/.1/.25/.5/.75/1/1.5/2`, amplitudes
  `.48/.49/.5/.501/.502/.505/.51/.52/.6`, clean / uniform .005 / Gaussian
  .05 (3 seeds) = 693 runs (385 above-gate): **0 conclusive false accepts**,
  0 above-gate refusal values, 0 other errors; 44 below-gate accepted with
  honest PSLR/lag; clean near-gate `A=.48/.49/.5/.501` accepted exact
  `6.3752/6.1961/6.0206/6.0032`, `A=.502+` refused exact
  `5.9859/5.9342/5.8486/5.6799/5.1927/4.4370/0.9151/0.0000`.
- **Clean controls/goldens/contracts:** equal-close sep 1–12 both sides
  24/24 refused honest 0 dB; clean narrowband Gaussian-pulse single accepted
  `PSLR=240.0016`; clean delta/smooth singles accepted; `cargo test` contract/
  golden suites pass (303 workspace / 96 Studio). All probes checked that no
  `conclusive=false` proposal or low-PSLR proposal was returned; every
  inconclusive/refusal case was a typed `AmbiguousPeak` or safe pre-gate
  refusal, except the R1 false accepts above.
- **Source note:** clean smooth near-collinear `sep=.35/.5` is **not** a
  passing clean control — it is part of R1 above; other clean controls and
  all contracts/goldens pass.

## Residual Low notes (non-blocking, precise)

- **L1 — rare spurious second tap on dense-Gaussian direct delta singles.**
  Pure delta single (`len=300`, clean reference, speaker delta[145]=1 +
  Gaussian noise σ=.0005/.005/.01/.02) with fixed seeds 4 and 20 extracts a
  spurious second fitted tap at lags `58.4748` / `89.1751` with
  `second_peak_correlation_abs` .0005 (σ=.0001) scaling to ~.09 (σ=.02) and
  conclusive PSLR 63.8/64.6 dB (no low-PSLR proposal; 2/100 seeds). This is a
  noise-peak extraction at the 4.5σ threshold with MAD/candidate residual
  variance, not a false accept; README `:557-561` attributes noise-peak
  residuals only to non-Gaussian/sparse/non-stationary noise, so wording
  should include dense Gaussian or the extraction threshold should be
  hardened. Measurement pure singles (30 seeds/level across uniform
  .005/.01/.02/.05/.1/.2 and Gaussian .01/.05/.08/.2) and smooth pure singles
  had 0 fake second taps.
- **L2 — README/claim alignment tied to R1/R2 fixes:** `README.md:479-481`
  delta analytic floor claim is false at edges (actual perp 9.57e-4–5.56e-3
  < 0.01 floor); `:471-473` and `:497-501` "conservative ... never more
  optimistic" are contradicted by R2 measurement/direct tails; `:555-561`
  near-collinear/clean separation limits and dense-Gaussian fake-tap residual
  should be documented after remediation; r6 test claim of all smooth edge/
  fractional sweeps refused did not cover near-collinear separations .35/.5.
- **L3 — conservative refusal trade (verified non-vacuous and documented).**
  Pure noisy measurement singles accept 30/30 at uniform .005/.01/.02 and
  Gaussian .01 with no fake taps, and conservatively refuse 30/30 at uniform
  .05/.1/.2 and Gaussian .05/.08/.2 (`AmbiguousPeak`, PSLR < gate). Direct
  smooth singles accept σ up to .002 (PSLR 35→9 dB also on both-channel
  noise) and refuse σ≥.005; direct delta singles accept up to σ≈.01
  (19/20 at .01) and mostly refuse at .02. Accepted single PSLR is the
  conservative hidden bound (≥ gate, up to ~35–65 dB at low noise), not a
  bare noise floor; conservative refusals are documented and acceptable
  non-blocking. Measurement noisy above-gate `A=.51` refused 20/20 across
  uniform/Gaussian .01–.8; `A=.6/.9/1` at .2/.8 refused 20/20; `A=.3` at
  uniform .02 accepted below gate with honest-or-overstated (R2) PSLR.
- **L4 — refusal clamping semantics verified.** Single-branch
  hidden-bound refusals report `gate - 1e-9` (e.g. `6.0000` printed) when the
  fitted ratio is below gate, and honest `< gate` values when fitted above;
  multi-arrival refusals clamp similarly; no above-gate refusal value was
  observed across probes.

## Gates reproduced independently

| Gate | Command | Result |
|---|---|---|
| Frontend install | `cd apps/studio && npm ci --offline` | exit 0 (cache restored, 0 vulnerabilities) |
| Frontend tests | `npm test -- --run` (plus targeted `src/test/accessibility.test.tsx`) | **18 files / 186 tests passed**; axe accessibility file 2/2 passed |
| Frontend build | `npm run build` | exit 0; Vite built 66 modules (`dist` removed; chunk-size warning only) |
| Studio Rust format | `cd apps/studio/src-tauri && cargo fmt --all -- --check` | exit 0 |
| Studio Rust clippy | `cargo clippy --all-targets --offline -- -D warnings` | exit 0 |
| Studio Rust tests | `cargo test --offline` | **96 passed**, 0 failed |
| Root offline CI | `PYTHON_BIN=python3 CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/tmp/zac-studio-target ./scripts/ci.sh` | exit 0; fixtures `73 fixtures, 6 metadata, 26 protocol entries`; Python `Ran 308 tests — OK (skipped=7)`; workspace Rust **303 passed**, 0 failed; fmt/clippy clean |
| Diff whitespace | `git diff --check` | exit 0 |
| Independent acoustic probe harness | temporary `/tmp` crate (own signals/noise; removed) | r6 exact fixes confirmed; R1 near-collinear/edge false accepts and R2 accepted-PSLR overstatement reproduced; r5/r4/clean matrices probed |

## Scope, security, packaging, 4D

- **Changed files in remediation window `9f9dad4..7a56483`:**
  `crates/zac009-analysis/README.md`,
  `crates/zac009-analysis/src/auto_ta/acoustic.rs`,
  `crates/zac009-analysis/tests/auto_ta_acoustic.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r4_remediation.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r5_remediation.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r6_remediation.rs`, and
  `docs/architecture/task-board.md`. No changes to `apps/studio/src/**`,
  `apps/studio/src-tauri/**`, contracts, screenshots, `package.json`/lock,
  Cargo files/lock, Tauri config/capabilities, `python-zac009/**` or
  `fixtures/**`.
- **No dependency/config/security drift:** no new dependencies or lockfiles;
  no new plugins/capabilities/permissions; proposal/refusal safety flags
  unchanged (`proposal_only`, `requires_user_review`, `auto_apply=false`,
  `hardware_write_attempted=false`); no apply/stage/write action added; no
  contract JSON/CSV shape changes (contract tests pass). Static scan of added
  analysis code finds no `std::fs`, `std::net`, `std::process`/`Command`,
  `File::open`, `/dev/`, hidraw/hidapi/cpal/alsa, socket, audio/playback/
  capture, `unsafe`, ffi or hardware access.
- **Screenshots/docs:** screenshots unchanged: 54 PNG files, 54 README table
  rows (`apps/studio/screenshots/README.md`); no UI changed in this window.
  Packaging notes in `apps/studio/README.md` (`:1035`, `:1148-1149`,
  `:1190`) remain honest: Linux debug `.deb` documented; Windows/macOS/
  signed/release untested/unconfigured; full `.deb` rebuild not rerun
  (config unchanged).
- **4D:** **not performed and not authorized**; H1/H2/H3 remain
  NOT_REQUESTED. No ACK, RAM readback, measured audio effect or verified
  EEPROM persistence equivalence is claimed anywhere; no real acoustic/
  hardware capture or live audio adapter exists in this change.

## Roadmap Phase 4 scope / exit

- **4A analysis foundation:** delivered/verified; no regression.
- **4B Auto EQ:** M1/M2/L2/L6 closure retained; no regression.
- **4C Auto Time Alignment:** r6 exact R1/R2 repros fixed conservatively and
  r5/r4 far/edge/fractional/clean matrices pass, but **R1 near-collinear/
  edge-truncated hidden false accepts** and **R2 accepted-PSLR overstatement**
  remain; Low residuals L1–L4 listed above.
- **4D hardware characterization:** not performed/authorized (H1/H2/H3
  NOT_REQUESTED); any future real measurement/write requires explicit owner
  authorization with scope, hardware gate/baseline, reversible A/B/A tests,
  write/restore confirmation, operator measurements and a separately approved
  live audio capture adapter with calibrated mic/SPL chain and real latency/
  drift data.
- **Exit gate P4 offline:** **CHANGES REQUIRED** until R1 (near-collinear/
  edge-truncated hidden above-gate false accepts incl. clean smooth pairs and
  delta edges) and R2 (accepted noisy below-gate multi-tap PSLR overstatement)
  are fixed, regression-tested, and README claims corrected. No Blocker/High
  found; all reproduced gates (including restored FE gate) pass.

## Residual verification limitations

- Independent probes are synthetic (deltas, ideal sinc/fractional atoms,
  sampled Gaussian pulses, synthetic chirp measurement blocks, deterministic
  LCG uniform/Gaussian/one-sided/sparse noise); they are not hardware or real
  acoustic captures, and 4D/live audio remains intentionally absent.
- Frontend tests/build used the restored offline npm cache and passed; the
  review window does not change FE sources/contracts/screenshots.
- All generated `node_modules`, `dist`, `src-tauri/gen`/target, `__pycache__`,
  `/tmp` probe crate/targets/logs were removed; worktree clean apart from this
  report.
