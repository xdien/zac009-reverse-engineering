# ZAC Studio — Phase 4 Independent Re-Review r6 (P4-16)

- **Branch / HEAD:** `feat/zac-studio-p4-review-r6` at `7ae97bc`
  (`docs: complete fail-closed acoustic remediation and start Phase 4 re-review r6`);
  worktree clean at start and at report time apart from this report.
- **Review scope:** Phase 4 r5 remediation window `bbd5dad..7ae97bc`
  (`f45359a` analysis fix, `7ae97bc` task-board), reviewed independently
  against `docs/architecture/phase-4-review-r5.md` and the r4/r5 findings.
  Prior remediation reports/task-board claims were not treated as evidence.
  Wider Phase 4 scope was rechecked for scope/security regression.
- **Out of scope / not performed:** 4D hardware characterization; H1/H2/H3
  remain NOT_REQUESTED/unauthorized. No hardware, HID, USB, UART, audio
  capture/playback, `/dev/hidraw*`, device node, network installs or live
  audio were used.
- **Reviewer:** independent QA/reviewer; only
  `docs/architecture/phase-4-review-r6.md` was written.
- **Environment:** offline Linux host, Node `v22.23.4`, npm `10.9.9`,
  rustc/cargo `1.100.1`; `CARGO_TARGET_DIR=/tmp/zac-studio-target`;
  independent `/tmp` probe crate; all probe/gate logs, target dirs,
  generated `src-tauri/gen` and `__pycache__` were removed. No hardware or
  network access was used. **Frontend gate note:** `npm ci --offline` failed
  with `ENOTCACHED` for `yallist-3.1.1.tgz` because the host has no npm
  cache (`~/.npm/_cacache` absent); network installs are prohibited, so FE
  tests/build were not rerun this round. The review window makes no changes
  to `apps/studio/**`, `package.json`/lock or contracts (see scope below).
- **Date:** 2026-12-28.

## Verdict: **CHANGES REQUIRED** — Phase 4 offline exit gate not accepted

No **Blocker** or **High** defect was found (no hardware/security path, no
fabricated ACK/readback/audio claim; proposal/refusal safety flags unchanged).
The r5 remediation fixes all exact r5 R1/R2/R3 repros and all reproduced
Rust/CI gates pass (298 workspace Rust, 96 Studio Rust, 308 Python skipped=7,
fixtures 73/6/26, diff clean), with clean controls/goldens intact. However two
**Medium-severity false-confidence/correctness defects remain**:

1. **R1 (Medium, blocking):** the single-arrival branch gates hidden coherent
   arrivals with a naive `noise_ratio * 4.5` bound that assumes the delta
   extraction threshold and orthogonal (uncorrelated, untruncated) atoms. For
   non-delta/smooth references the actual extraction/residual threshold is
   8 sigma, and near-collinear/truncated atoms reduce orthogonalized energy.
   This yields **conclusive above-gate proposals**:
   - smooth non-delta Gaussian references with a noisy above-gate secondary
     (e.g. true 5.849 dB, conclusive PSLR 24.13 dB, 14/20 seeds at sigma 0.08;
     also edges, negative amplitudes, fractional offsets and A=0.55/0.6);
   - raw measurement-block chirp multi-taps with speaker-only raw noise that
     still passes the deconvolved-IR SNR gate (uniform amplitude 0.2/0.4/0.8
     gives 14/20, 16/20, 11/20 conclusive proposals with PSLR 25-37 dB for
     true 5.849 dB).
2. **R2 (Medium, blocking):** accepted noisy coherent multi-taps below the
   gate report a **noise-floor PSLR 10-19 dB above the true coherent ratio**
   (e.g. true 7.959 dB reported 20.83 dB; true 6.375 dB reported 21.95 dB;
   smooth-pulse true 7.959/10.458 dB reported 26.55 dB). The single branch
   subtracts a 5-sqrt noise upper bound from residual energy (hiding the
   coherent tap as noise) and reports only `single_ratio = noise_ratio /
   residual`, never the hidden-tap upper bound. This contradicts the claimed
   honest accepted PSLR and materially overstates confidence.

Residual **Low** notes remain (non-Gaussian/sparse-noise fake taps and
conservative refusals; report-only fractional lag snapping within 0.05 sample;
wideband clean fractional smooth refusal documentation; README claim
alignment for R1/R2).

## Independent probe methodology

The reviewer wrote separate temporary `/tmp` Rust binaries with a path
dependency on `crates/zac009-analysis` (own LCG uniform/Gaussian/AR(1)
colored/sparse/non-stationary noise generators, signals, chirp blocks; not
worker remediation tests; removed). Signals included exact deltas, ideal
sinc/fractional deltas, sampled Gaussian pulses (sigma 0.8/1.0/1.5), windowed
band-limited sinc pulses, synthetic measurement chirps at integer and
analytic fractional shifts, multi-tap/sign/cumulative matrices, all lengths,
separations, edge positions and rates. All probes were CPU-only/local.

## R1 (Medium, blocking) — single-arrival hidden-tap bound misses non-delta 8-sigma / collinear / truncated hidden arrivals (smooth references and noisy measurement blocks)

- **Location:** `crates/zac009-analysis/src/auto_ta/acoustic.rs`:
  `COHERENT_TAP_SIGMA_THRESHOLD = 4.5` `:74` vs
  `COHERENT_NON_DELTA_SIGMA_THRESHOLD = 8.0` `:72`; extraction threshold
  `:3411-3415`; final residual-coherent threshold `:3587-3590`;
  residual-derived `gate_noise_sigma` `:3570-3586`; noise upper bound /
  `structural_excess` `:3935-3940`; single-arrival branch
  `:4131-4160`, especially `single_ratio` `:4134`, `conservative_single`
  `:4135`, `hidden_tap_bound = noise_ratio * 4.5 >= gate_ratio` `:4136`,
  reported single PSLR `:4159`; measurement raw-path noise/sigma
  `:3335-3345`, `:3576-3577` and deconvolved-IR trace SNR gate `:2006-2050`;
  raw observation truncation `:3881-3892`.
- **Exact repro R1a — smooth non-delta Gaussian reference, noisy hidden above-gate secondary (default `AutoTaConfig`, `len=256`):**
  - Reference = `gaussian_pulse(150.0, sigma=0.8, amp=1.0)` (clean);
    speaker = `gaussian_pulse(145.0, sigma=0.8, amp=1.0)` +
    `0.51 * gaussian_pulse(105.0, sigma=0.8, amp=1.0)` + Gaussian noise
    `sigma=0.08`, deterministic seed 500 (same LCG/Box-Muller convention as
    repository tests).
  - True secondary/primary coherent ratio is `0.51` = **5.848596 dB**
    (below the 6 dB gate; must refuse `AmbiguousPeak`).
  - Actual: **PROPOSAL**, `lag=5.0000`, `peak_to_sidelobe_ratio_db=24.1295`,
    `second_peak_lag_samples=None`, `second_peak_correlation_abs=0.0`,
    `peak_correlation_abs=0.6769`, `channel_estimated_snr_db=21.6998`,
    `reference_estimated_snr_db=190.563`, **`conclusive=true`**.
  - Seed/parameter sweep at `sigma_pulse=0.8`, 20 seeds each:
    `A=0.51, sigma=0.07`: 5/20 conclusive false accepts;
    `A=0.51, sigma=0.08`: **14/20**; `sigma=0.085`: 9/20; `sigma=0.09`:
    7/20; `sigma=0.092`: 6/20; `sigma=0.10`: 3/20;
    `A=0.55, sigma=0.08`: 9/20; `A=0.6, sigma=0.08`: 3/20
    (`sigma_pulse=1.0`, `A=0.51`, `sigma=0.08`: 5/20). Uniform noise also
    accepted (`A=0.51`, uniform amplitude 0.10: 4/20).
  - Same defect at trace edges, negative signs, separations and fractional
    offsets: secondary at sample `0` (`A=0.51, sigma=0.08`, seed 11) →
    conclusive PSLR **24.4097** (`lag=4.9378`); at sample `255/253.5` →
    conclusive PSLR 23.3-25.3; `A=-0.51`/`-0.6` sep 40/80 → conclusive
    22.2-23.2 dB; fractional offsets `0.01/0.1/0.25/0.5` → conclusive
    22.9-24.1 dB; actual reported PSLR is the noise floor, far above the
    true 5.849/4.437 dB ratio. Noisy reference-only/both-channel cases were
    conservatively refused (good).
- **Exact repro R1b — noisy measurement-block chirp multi-tap above gate (speaker-only noise, clean reference):**
  - `len=128`, chirp 500→16000 Hz amplitude 0.8; reference output =
    `shift(chirp,10)`; speaker output = `shift(chirp,5) +
    0.51*shift(chirp,6)` + deterministic uniform speaker noise.
  - True ratio `0.51` = **5.848596 dB** (below gate).
  - Uniform noise amplitude `0.2`, seed 200 → **PROPOSAL** `lag=4.6836`,
    `PSLR=36.7209`, `2nd=None`, `corr=0.0`, `conclusive=true`,
    `channel_estimated_snr_db=30.224`; amplitude `0.4` seed 200 →
    `lag=4.6740 PSLR=31.0881 conclusive`; seed 201 → `lag=4.6477
    PSLR=31.5911 conclusive`; amplitude `0.8` seed 200 → `lag=4.6571
    PSLR=25.0266 conclusive`.
  - 20-seed/conclusive-proposal counts: uniform 0.2 A=.51 **14/20**,
    A=.6 11/20, A=.9 5/20, A=1 5/20; uniform 0.4 A=.51 **16/20**, A=.6
    13/20, A=.9 12/20, A=1 12/20; uniform 0.8 A=.51 **11/20**, A=.6 13/20,
    A=.9 13/20, A=1 12/20; Gaussian 0.2 A=.51 15/20, A=.6 14/20; Gaussian
    0.4 A=.51 14/20. All are single-branch (blended lag ~4.5-4.8, no second
    tap) and conclusive; reported channel SNR 22-33 dB passes the 20 dB
    gate because `trace_snr` is computed on the deconvolved IR (chirp
    processing gain) while the gate operates on a raw output with much lower
    raw SNR (e.g. uniform 0.8 noise on an 0.8-peak chirp).
  - The low-noise r5 exact probes remain fixed: uniform/Gaussian 0.01/0.05
    A=.51/.6/.9/1 gave **0/30** proposals each; pure noisy measurement
    singles uniform .005-.05 and Gaussian .01/.05/.2 (speaker/ref/both) were
    accepted with no fake second taps/low PSLR (one 19/20 ref-only Gauss .2).
- **Root cause:** for non-delta models (smooth pulses, chirps) extraction and
  residual-coherent counting require 8 sigma (`:72`, `:3411`, `:3587`), but
  the single-branch refusal uses `noise_ratio * 4.5` `:4136`. At
  `noise_ratio` ≈ 0.07-0.08 an above-gate coefficient ≈ 0.51 is only ~6.4-7.3
  sigma, so it is neither extracted nor counted; residual energy is absorbed
  by the conservative noise upper bound `N*sigma^2*(1+5*sqrt(2/N)+5/N)`
  `:3935-3940`, leaving `structural_excess = 0`. For measurement chirps the
  secondary at lag 4 and primary at lag 5 are near-collinear; the single LM
  fit drifts to ~4.65-4.70 and absorbs part of the secondary, reducing the
  orthogonal residual below 8 sigma (orthogonalized atom energy is also
  smaller than one), while the deconvolved-IR SNR gate does not reflect the
  raw-output noise ratio. Thus `single_ratio ≈ noise_ratio`, `single_ratio +
  3*noise_ratio < gate_ratio`, and `noise_ratio*4.5 < gate_ratio` all pass and
  a conclusive proposal with noise-floor PSLR is returned.
- **Minimal fix:**
  1. Replace the single-branch hidden-tap bound with a threshold/geometry
     bound tied to the actual model threshold: use 8 sigma for non-delta
     models and account for the minimum orthogonalized atom energy over
     admissible lags/separations (near-primary collinear delays down to the
     0.35-sample guard and truncated edge atoms). If that conservative bound
     reaches the gate, refuse `AmbiguousPeak`; alternatively test the
     unmodeled second-tap profile/covariance (including delay-amplitude
     ridge) before accepting a single-tap fit.
  2. For raw measurement blocks, make the single-branch decision use the
     raw output-domain noise ratio (not only deconvolved-IR SNR); keep the
     deconvolved SNR as a diagnostic. In particular, reject/refuse when the
     raw-output noise can hide an above-gate collinear secondary even if the
     deconvolved SNR passes.
  3. Add regression tests for (a) smooth non-delta Gaussian references
     (sigma .8/1.0, secondary sep 20-80/edges, A=.51/.55/.6, ± sign,
     fractional offsets, noise 0.07-0.10 seeds, uniform/Gaussian) and
     (b) noisy measurement chirp multi-taps at raw noise amplitudes 0.1-0.8
     that still pass deconvolved SNR, requiring `AmbiguousPeak` with honest
     `< gate` PSLR and no conclusive proposal.

## R2 (Medium, blocking) — accepted noisy coherent multi-taps report noise-floor PSLR 10-19 dB above true ratio

- **Location:** same single-arrival branch `acoustic.rs:4120-4160`; reported
  PSLR `residual_ratio_to_db(single_ratio)` `:4159`; structural excess
  subtraction `:3935-3940`; README honesty claims `README.md:428-434`,
  `:464-465`.
- **Exact repros (default config, clean reference, Gaussian noise on speaker; all true ratios below gate, so acceptance is allowed but PSLR is not honest):**
  - `len=300`, reference `delta[150]=1`, speaker `delta[145]=1 +
    A*delta[105]`, Gaussian noise sigma `.08`:
    - `A=0.4` (true PSLR 7.9588 dB), seed 7000 → **PROPOSAL** `lag=5.0000`,
      `PSLR=20.8260`, `2nd=None`, `conclusive=true` (+12.9 dB overstated);
      5/20 seeds accepted at A=.4/.08 and 5/5 overreported; 4/10 seeds at
      A=.4/.08 in an independent seed set (all overreported).
    - `A=0.48` (true 6.3752 dB), seed 7001 → `PSLR=21.9503` (+15.6 dB).
    - `A=0.3` (true 10.4576 dB), seed 8000 → `PSLR=23.0532` (+12.6 dB).
    - Across 20 seeds at A=.25/.3/.35/.4 with sigma .08: 18/20, 15/20,
      11/20, 5/20 proposals; every proposal overreported by >1 dB.
  - Smooth Gaussian `len=256` reference center 150 sigma .8; speaker primary
    center 145 + A*pulse center 105, Gaussian noise sigma .05, seed 7000:
    - `A=0.4` (true 7.9588 dB) → **PROPOSAL** `PSLR=26.5467` (+18.6 dB);
      3/10 proposals at this noise, all overreported.
    - `A=0.3` (true 10.4576 dB) → `PSLR=26.5467` (+16.1 dB).
    - At sigma .08, `A=0.4`: 8/10 proposals all overreported (PSLR ~22.5 dB
      vs true 7.96 dB).
  - `A=.25` delta sigma .05 9/20 proposals, 7/20 overreported >true+1 dB.
- **Root cause:** when the coherent tap is below the extraction threshold or
  its energy is inside the inflated noise-upper-bound term, `structural_excess`
  is zero and the residual-coherent peak is not counted; the single branch
  then reports `-20log10(single_ratio)` where `single_ratio ≈
  noise_ratio = sigma/primary` (20-26 dB). The hidden-tap bound is only used
  for the refusal decision, never to bound the reported PSLR; the 3x/4.5x
  margins are not reflected in the accepted value. The reported "honest
  noise/residual-limited PSLR" therefore hides a real coherent tap 10-19 dB
  worse than reported.
- **Minimal fix:** derive accepted single-arrival PSLR from the same
  conservative upper bound used for gating: include the hidden-tap upper
  amplitude (threshold * sigma / sqrt(perp_sq_min)) and/or a calibrated
  residual coherent-energy upper bound in the reported ratio, and do not
  subtract a 5-sqrt noise confidence term from residual energy as if it were
  noise unless the residual is statistically consistent with noise. Extend
  the property-test honesty assertion (currently only noise <= 0.01,
  `tests/auto_ta_phase4_r5_remediation.rs:1039-1044`) to noisy below-gate
  coherent taps up to noise ~0.08-0.10, both delta and smooth references.

## Low residuals (non-blocking, precise)

- **L1 — pure-noise fake taps and conservative refusals under sparse / non-stationary / full-range Gaussian noise.** Direct IR pure single Gaussian
  sigma 1.5, `len=256`, speaker + sparse zero-Gaussian noise (`fraction=0.2`,
  sigma 0.05, seed 6000) → **PROPOSAL** `lag=4.9592 PSLR=7.1455
  second_lag=112.877 corr=0.0968 conclusive=true`; 14/20 seeds accepted with
  fake second taps on a pure single (no secondary). Non-stationary noise
  sigma .05: 5/20 gauss1.5 accepted, 15/20 conservative `AmbiguousPeak`;
  delta/smooth sparse pure singles often refused 20/20. Both-trace Gaussian
  noise .01 pure single fractional delta (`off=.01`, seeds 3000/4000) →
  conclusive `lag=5.0000 PSLR=27.1879 second_lag=148.549 corr=0.0431`
  (full-range 4.5-sigma scan noise peak). Direction is conservative (accepted
  PSLR remains above gate and below the ~40 dB noise floor; fake ratio
  < gate), but it contradicts README `:464-465` "no synthetic second tap"
  for accepted single/pure-trace wording; non-blocking analogous to r5 L2.
- **L2 — report-only lag rounding within 0.05 sample.** `reported_lag`
  (`acoustic.rs:3941-3951`) snaps single-branch lags to integers whenever
  `noise_ratio > 1e-6` and `|delay - round| <= 0.05`, independent of snap
  cost. Clean fractional delta single `off=.05` (true lag 4.95) with tiny
  uniform noise 0.001 (seeds 3000/4000) → `PROPOSAL lag=5.0000 PSLR=62.0444`;
  `off=.01/.02/.03/.04` also report 5.0000. Gate and PSLR use the unsnapped
  fit (verified: accepted fractional A=.4 PSLR remains 7.9588 and clean
  fractional lags `off=.1` remain unrounded), so this is a <=0.05-sample
  reporting precision issue; README `:474-482` wording "clean/negligible-noise
  ... preserved / remain unconfused" should mention this bounded report-only
  rounding.
- **L3 — wideband clean fractional smooth refusal / resolution wording.** A
  clean Gaussian sigma 0.8 single arrival shifted by 0.5 sample is refused
  `AmbiguousPeak` with model-mismatch PSLR `-0.0128 dB`; README `:513-514`
  documents only the sigma=0.5 very-wideband alias refusal. Sub-0.35 merged
  clean pairs (`sep 0.2-0.27`, `A=.51`) still return conclusive model-relative
  PSLR 32-38 dB; README `:489-502` now states this explicitly and accurately,
  so non-blocking Low (precision wording only).
- **L4 — README alignment to be corrected with R1/R2.** Claims contradicted by
  R1/R2: `README.md:428-434` residual noise not whitelisting coherent energy /
  honest noise model; `:453-455` joint covariance covering near-collinear
  redistribution below gate (applies only to extracted multi-tap fits, not
  single-branch absorption); `:459-465` single hidden-tap fail-closed bound
  and honest accepted PSLR / no synthetic second tap; `:520-523` noisy
  speaker-only/reference-only/both-channel measurement multi-taps
  conservatively refused across seeds (true only for low noise <=~0.05; false
  at raw noise 0.2-0.8 with a deconvolved-SNR pass).

## Prior r5 findings closure verification

- **r5 R1 (far/out-of-window/edge secondary) — fixed for probed cases:**
  - Clean `len=300`, ref delta[150], speaker 145+0.51 delta: sep 32/33/34/38/
    40/50 both sides refuse honest `AmbiguousPeak 5.848596`; A=.6/A=1 refuse
    honest `4.436975`/`0.000`; edges `0/1/2/297/298/299` refuse 5.848596;
    fractional edge secondary (sinc centered `0.5/2/5/290/295/299.5`) refuse
    5.848596; lengths 100-1024 and rates 44.1/48/96/192 kHz refuse; full
    separation sweep 1..N-1 both sides (`149+158` positions) clean A=.51 gave
    zero wrong outcomes; clean below-gate A=.4 gave honest 7.9588 throughout.
  - Noisy far/edges (uniform .02 and Gaussian .05, seeds 0-9, positions
    `0/105/112/113/297/298/299`) → 0/10 proposals each; noisy sep 32-50
    (uniform .02 seeds 1/48) refused honest 5.45-5.92 dB; below-gate far
    A=.4 clean accepted honest 7.9588/lag 5/second lag at true position.
- **r5 R2 (noisy measurement chirps / pure noisy singles) — fixed at r5 low-noise probes, residual R1b at higher raw noise:** clean chirp single
  accepted `lag=4.9964 PSLR=259.571`; clean multi A=.51/.6/.9/1 refused honest
  `5.848596/4.436975/0.915150/0.0`; uniform .01/.05 and Gaussian .01/.05
  A=.51/.6/.9/1 gave 0/20-0/30 proposals; pure noisy measurement singles
  uniform .005/.01/.02/.05 30/30 accepted, no fake taps, no low-PSLR; Gaussian
  .01/.05/.2 speaker/ref/both 20/20 (one 19/20 ref-only .2), no fake taps;
  low-noise reference-only/both multi refused; clean far sep 15/20/30 A=.51
  refused. High-noise raw multi-taps remain open as R1b.
- **r5 R3 (fractional near-threshold/noisy) — fixed for probed matrix:**
  - off=.01 A=.502 uniform .005 0/50; A=.505 0/50; A=.5012 0/20; A=.501
    0/20; offsets .05/.5/.75 A=.502 0/20; off=.1 A=.51 uniform .01 0/25;
    off=.25 A=.6 Gaussian .05 0/25; clean off=.01 A=.502 refused honest
    5.9859.
  - Broader independent matrix: offsets `0/.001/.01/.05/.1/.25/.5/.75/
    1.0/1.5/2.0`, A `.48/.49/.5/.501/.502/.505/.51/.52/.6`, noise clean/
    uniform .005/.02/Gaussian .05, 1010 above-gate runs → **0 conclusive
    false accepts**, clean below-gate honesty exact; no low-PSLR inconclusive
    proposals. Noisy below-gate A=.4 fractional off 0/.01/.1/.5 accepted
    20/20 with honest PSLR within 0.31 dB at noise .005; near-threshold A=.5
    noise .005 conservatively refused 20/20.
- **Clean controls/goldens:** fractional A=.4 off `0/.01/.1/.25/.5/.75`
  accepted honest 7.9588 with unblended lags; r2 sep1 A=.4/.5/.501 accepted
  `7.9588/6.0206/6.0032`, A=.51/.52/.6/.9/1 refused honest; equal-close
  sep1-12 both sides refused 0; narrowband single controls accepted/
  conservative as before; clean measurement chirp single/below-gate and
  fractional offsets .01-.75 accepted with honest PSLR (above-gate refused);
  other noise types (colored/sparse/nonstationary) above-gate multi-taps
  refused; clean delta single legacy PSLR/roundoff fields unchanged.
- **Snapping/gate invariance verified by inspection and behavior:** gate and
  accepted PSLR use unsnapped fit (`snapped_coefs` only consulted in refusal
  reporting `:4035-4063`); accepted fractional A=.4 PSLR remains 7.9588 and
  clean fractional lags preserved (except report-only <=0.05 sample rounding
  in L2); ill-conditioned/singular joint covariance refuses (merged/equal
  close/strong fractional probes refused conservatively). Covariance margin
  does not bypass gate for extracted multi-taps.

## Gates reproduced independently

| Gate | Command | Result |
|---|---|---|
| Frontend install | `cd apps/studio && npm ci --offline` | **FAILED environment** `ENOTCACHED yallist-3.1.1.tgz`; host `~/.npm/_cacache` absent; network installs prohibited |
| Frontend tests | `npm test -- --run` | Not run (`vitest: not found`; no node_modules due to above) |
| Frontend build | `npm run build` | Not run (no node_modules); FE source unchanged in window |
| Studio Rust format | `cd apps/studio/src-tauri && cargo fmt --all -- --check` | exit 0 |
| Studio Rust clippy | `cargo clippy --all-targets --offline -- -D warnings` | exit 0 |
| Studio Rust tests | `cargo test --offline` | **96 passed** (1+13+6+28+6+16+13+13), 0 failed |
| Root offline CI | `PYTHON_BIN=python3 CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/tmp/zac-studio-target ./scripts/ci.sh` | exit 0; fixtures `73 fixtures, 6 metadata, 26 protocol entries`; Python `Ran 308 tests — OK (skipped=7)`; workspace Rust **298 passed**; fmt/clippy clean |
| Diff whitespace | `git diff --check` | exit 0 |
| Independent acoustic probe harness | temporary `/tmp` probe crate/binaries with path dependency (own signals/noise; removed) | r5 R1/R2/R3 exact probes fixed; R1/R2 new false accepts/PSLR overstatement reproduced; clean/noise matrices probed |

## Scope, security, packaging, 4D

- **Changed files in window `bbd5dad..7ae97bc`:** only
  `crates/zac009-analysis/README.md`,
  `crates/zac009-analysis/src/auto_ta/acoustic.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r5_remediation.rs`, and
  `docs/architecture/task-board.md`. No changes to `apps/studio/src/**`,
  `apps/studio/src-tauri/**`, `apps/studio/contracts/**`, screenshots,
  `package.json`/lock, `Cargo.lock`, Tauri config/capabilities,
  `python-zac009/**` or `fixtures/**`. `git diff --check` clean.
- **No dependency/config/security drift:** no new dependencies or lockfiles;
  no new plugins/capabilities/permissions; `unsafe_code = forbid` unchanged.
  Static scan of the added analysis code finds no `std::fs`, `std::net`,
  `std::process`/`Command`, `File::open`, `/dev/`, hidraw/hidapi/cpal/alsa,
  socket, audio/playback/capture, `unsafe`, ffi or hardware access.
- **Proposal/refusal safety flags unchanged:** proposals remain
  `proposal_only=true`/review-required model labels, `auto_apply=false`,
  `hardware_write_attempted=false`; refusals `proposal_created=false`,
  `hardware_write_attempted=false`, `auto_apply=false`; no apply/stage/write
  action added. Contract JSON/CSV shapes unchanged; contract goldens pass.
- **Screenshots/docs:** screenshots unchanged: 54 PNG files, 54 README rows
  (`apps/studio/screenshots/README.md`), 16 current Analysis + 38 historical
  Phase 3; no UI changed in this window. Packaging notes in
  `apps/studio/README.md` (`:1034`, `:1147-1190`) remain honest: Linux debug
  `.deb` documented; Windows/macOS/signed/release untested; full `.deb`
  rebuild not rerun (config unchanged).
- **4D:** **not performed and not authorized**; H1/H2/H3 remain
  NOT_REQUESTED. No ACK, RAM readback, measured audio effect or verified
  EEPROM persistence equivalence is claimed anywhere; no real acoustic/
  hardware capture or live audio adapter exists in this change.

## Roadmap Phase 4 scope / exit

- **4A analysis foundation:** delivered/verified; no regression.
- **4B Auto EQ:** M1/M2/L2/L6 closure retained; no regression.
- **4C Auto Time Alignment:** r5 R1/R2/R3 exact defects are fixed and clean/
  fractional/noise/noise-type matrices largely pass, but **new/remaining
  Medium false-accept and false-confidence paths (R1 smooth non-delta hidden
  tap, R1 measurement high raw-noise collinear multi-tap; R2 accepted PSLR
  overstatement)** remain; Low residuals L1-L4 listed above.
- **4D hardware characterization:** not performed/authorized (H1/H2/H3
  NOT_REQUESTED); any future real measurement/write requires explicit owner
  authorization with scope, hardware gate/baseline, reversible A/B/A tests,
  write/restore confirmation, operator measurements and a separately approved
  live audio capture adapter with calibrated mic/SPL chain and real latency/
  drift data.
- **Exit gate P4 offline:** **CHANGES REQUIRED** until R1/R2 false-accept and
  accepted-PSLR truthfulness defects are fixed and regression-tested (smooth
  non-delta noisy hidden above-gate taps; noisy measurement raw-domain
  multi-taps; accepted below-gate noisy PSLR honesty), README claims are
  corrected, and FE gate can be rerun in an environment with the offline npm
  cache. No Blocker/High found; all other reproduced gates pass; prior
  closure retained.

## Residual verification limitations

- Independent probes are synthetic (exact deltas, ideal sinc/fractional
  shifts, sampled Gaussian/windowed-sinc pulses, synthetic chirp blocks,
  deterministic LCG uniform/Gaussian/colored/sparse/non-stationary noise);
  they are not hardware or real acoustic captures, and 4D/live audio remains
  intentionally absent.
- Frontend tests/build (`npm ci --offline`, `npm test -- --run`,
  `npm run build`) could not be rerun because the host npm content cache is
  absent (`ENOTCACHED` for the first package) and network installs are
  prohibited; the review window does not touch FE sources, package files,
  contracts or screenshots, and all Rust/CI/Python/fixture gates were rerun
  locally. A future gate run with the offline cache should confirm 18 files/
  186 tests, build and axe assertions remain unchanged.
- All generated `node_modules` (none created), `dist`, `src-tauri/gen`,
  `__pycache__`, `/tmp` probe crate/targets/logs were removed; worktree clean
  apart from this report.
