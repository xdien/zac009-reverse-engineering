# ZAC Studio — Phase 4 Independent Re-Review r5 (P4-14)

- **Branch / HEAD:** `feat/zac-studio-p4-review-r5` at `6527a22`
  (`docs: complete coherent matched-filter remediation and start Phase 4 re-review r5`);
  worktree clean at start and at report time apart from this report.
- **Review scope:** Phase 4 r4 remediation window `8c93503..6527a22`
  (`9b7f861` analysis fix, `0810a6b`/`6527a22` docs/task-board), reviewed
  independently against `docs/architecture/phase-4-review-r4.md` and the r2/r3
  findings. Prior remediation reports/task-board claims were not treated as
  evidence. Wider Phase 4 scope was rechecked for scope/security regression.
- **Out of scope / not performed:** 4D hardware characterization; H1/H2/H3
  remain NOT_REQUESTED/unauthorized. No hardware, HID, USB, UART, audio
  capture/playback, `/dev/hidraw*`, device node, network installs, or live
  audio were used.
- **Reviewer:** independent QA/reviewer; only
  `docs/architecture/phase-4-review-r5.md` was written.
- **Environment:** offline Linux host, Node `v22.23.4`, npm `10.9.9`,
  rustc/cargo `1.100.1`; `CARGO_TARGET_DIR=/tmp/zac-studio-target`; temporary
  `node_modules`/`dist`/`src-tauri/gen`, independent `/tmp` probe crate, FE
  copy/cache/logs and generated `__pycache__` directories were removed. The
  host root filesystem had ~50 MB free, so `npm ci --offline`, tests and build
  ran from a byte-identical `/tmp` copy of `apps/studio` (verified with
  `diff -qr`; only generated `src-tauri/gen` differed afterwards and was
  removed). All Rust commands ran with target directories on `/tmp`.
- **Date:** 2026-12-28.

## Verdict: **CHANGES REQUIRED** — Phase 4 offline exit gate not accepted

No **Blocker** or **High** defect was found (no hardware/security path, no
fabricated ACK/readback/audio claim; proposal/refusal safety flags unchanged).
The coherent matched-filter/OMP rewrite fixes all exact r4 R1/R2 repros, the
r4 R3 direct-delta/one-sided cases, the r4 R4 field-semantics drift, and all
reproduced gates pass (186 FE tests including axe assertions, 96 Studio Rust,
293 workspace Rust, 308 Python skipped=7, fixtures 73/6/26, diff clean).
However **Medium-severity false-accept/gate-bypass defects remain** in three
distinct forms:

1. **R1 (Medium, blocking):** a coherent secondary outside the bounded
   `±32`-sample OMP search (including arrivals near trace edges) is treated as
   outside-window "noise" by the trace-SNR estimator; the single-arrival branch
   then subtracts that same energy as expected noise and is not gated at all.
   Clean or noisy above-gate multi-taps return **conclusive proposals** with
   PSLR 21-36 dB (even a far delta at sample 0/299), and noisy cases with
   PSLR < 6 return a Proposal instead of `AmbiguousPeak`.
2. **R2 (Medium, blocking):** measurement-block raw-output analysis with
   modest **channel-only** noise (reference clean) false-accepts above-gate
   chirp multi-taps conclusively: `[1, 0.51]` and `[1, 0.6]` report PSLR
   6.1-8.8 dB (true 5.85/4.44 dB) with shifted/blended delays, for uniform and
   Gaussian noise and many seeds. Pure noisy measurement blocks also acquire
   deterministic fake second taps in 30/30 seeds. The noise variance applied
   to the raw observation is derived from the deconvolved impulse-response
   noise fraction (domain mismatch), and adjacent chirp atoms let the joint
   fit trade delay drift against amplitude ratio.
3. **R3 (Medium, blocking):** fractional-offset near-threshold/noisy pairs
   false-accept conclusively. E.g. `off=0.01`, `A=0.502`, uniform noise
   `0.005` accepts 21/50 seeds (up to 6.27 dB vs true 5.99 dB; clean refuses
   honestly), and stronger noisy fractional cases (`off=0.1`, `A=0.51`,
   noise `0.01` → 7.03 dB; `off=0.25`, `A=0.6`, Gaussian `0.05` → 10.65 dB vs
   true 4.44 dB) also pass. Near-integer noise-enabled integer-lattice
   snapping changes the fitted ratio below the gate; other fractional fits
   under-report the ratio with insufficient conservative margin.

Residual **Low** notes remain (merged/narrowband resolution-limit wording
precision, pure-noise fake taps / false refusals, conservative near-gate
refusals, README claim alignment); see below.

## Independent probe methodology

The reviewer wrote a separate temporary `/tmp` crate with a path dependency on
`crates/zac009-analysis` (own signal/noise/block generator; removed). It did
not use the worker's remediation tests. It used deterministic LCG helpers
matching the repository's existing test conventions (uniform
`[-amp, amp]`, Box-Muller Gaussian with `seed * 7919999311 + 17`, plus
one-sided, sparse, AR(1) colored, non-stationary, and exact-zero references),
ideal shifted-sinc/frac-delta atoms, Gaussian and windowed-sinc pulses, exact
integer deltas, synthetic measurement chirps, all lengths/rates/offsets, and
printed full `AutoTaResult`/repeat fields including `conclusive`, SNRs,
second lag and second coefficient. All probes were CPU-only/local.

## R1 (Medium, blocking) — out-of-window/edge secondary hidden as trace "noise"; ungated single-arrival branch returns conclusive high-PSLR proposals

- **Location:** `crates/zac009-analysis/src/auto_ta/acoustic.rs`:
  bounded search `SECONDARY_SEARCH_MAX_SEPARATION` `:54-55` and
  `best_secondary_candidate` search range `:3036-3037` / raw peaks
  `:3596-3627`; single-arrival branch `noise_ratio`, `expected_noise_energy`,
  `structural_excess`, `single_ratio` `:3745-3765`; gate only sets
  `gated_refusal_db` inside the `fit.delays.len() >= 2` branch `:3656-3714`
  (checked at `:3788`), so the single-arrival branch has no refusal gate;
  trace noise fraction from outside-window trace SNR `:2049-2077`;
  `robust_noise_sigma` `:2628-2658`.
- **Exact clean repro (default `AutoTaConfig`, `len=300`, `FS=48000`,
  `reference = delta[150]=1`, speaker = exact `delta[145]=1` plus
  `delta[112]=0.51`, i.e. secondary lag 38 = main 5 + 33, one sample outside
  the `5+32` search bound):**
  - True secondary/primary ratio is `0.51` = **5.849 dB** (< 6 dB gate; must
    refuse `AmbiguousPeak`).
  - Actual: **PROPOSAL**, `conclusive=true`, `lag=5.0000`,
    `peak_to_sidelobe_ratio_db=30.487526`, `second_peak_lag_samples=None`,
    `second_peak_correlation_abs=0.0`, `peak_correlation_abs=0.8908`,
    `channel_estimated_snr_db=30.487526` (PSLR equals trace SNR),
    `reference_estimated_snr_db=None`.
  - Boundary: identical speaker with secondary at lag 37 (`sep=32`,
    `delta[113]`) is refused `AmbiguousPeak 5.848596`; `sep=34` (`delta[111]`),
    `sep=40` (`delta[105]`), `sep=50` (`delta[95]`) all return the same
    conclusive `PSLR=30.487526` proposal. `A=0.6` gives conclusive
    `PSLR=29.076` (true 4.437 dB); `A=1.0` gives conclusive `PSLR=24.639`
    (true 0 dB; `lag=38.0` at `sep=33` due to the correlation tie).
  - Length sweep same config: `len=100/128/256/300/512/1000` all conclusive
    proposals with PSLR `25.439 / 26.604 / 29.776 / 30.488 / 32.864 /
    35.809 dB` for true 5.849 dB (PSLR rises with trace SNR).
- **Near trace edges / truncated positions (`len=300`, same reference):**
  exact delta secondary at sample `0`, `1`, `2`, `297`, `298`, `299` with
  `A=0.51` all return conclusive `PROPOSAL lag=5.0 PSLR=30.487526` with no
  second tap. Ideal fractional-sinc constructions with secondary centered at
  `pos=2` → conclusive `lag=156.008, PSLR=32.632, 2nd=4.976`; `pos=295` →
  conclusive `lag=-2488.326, PSLR=25.226, 2nd=5.018`; `pos=0.5` →
  `PSLR=6.307`; `pos=5` → `PSLR=16.971`; `pos=290` → `PSLR=13.778`;
  `pos=299.5` → `PSLR=8.898` (true 5.849 dB in all).
- **Noisy beyond-window cases (`uniform amp 0.02` both traces, `A=0.51`,
  seeds speaker 1 / ref 48, `len=300`):**
  - `sep=32`: refused honestly `5.445723`;
  - `sep=33`: **PROPOSAL** `lag=4.9981 PSLR=5.934 conclusive=false` (a
    Proposal instead of refusal even though PSLR < gate and true ratio above
    gate);
  - `sep=35`: PROPOSAL `lag=5.0016 PSLR=21.837 2nd=37.522 corr=0.0711
    conclusive=true`;
  - `sep=40`: PROPOSAL `lag=4.9993 PSLR=6.014 conclusive=true`;
  - `sep=50`: PROPOSAL `lag=5.0015 PSLR=6.109 conclusive=true`.
- **Root cause:** the bounded `±32` search is a valid optimization, but both
  the gate and residual accounting trust it absolutely. For exact sparse
  traces the outside-window trace-SNR estimator (`estimate_trace_snr`) counts
  the far secondary as "noise"; `noise_energy_fraction` then equals the
  residual energy, and in the single-arrival branch
  `expected_noise_energy = L * combined_sigma^2` cancels
  `fit.cost` (`structural_excess = 0`), leaving only
  `noise_ratio = sigma/primary` — which is numerically the trace SNR
  (30.49 dB). In addition, the single-arrival branch never compares
  `single_ratio` with `gate_ratio` (`gated_refusal_db` is only populated for
  `fit.delays.len() >= 2`), so even when structural residual leaves PSLR
  below 6 dB it returns `Proposal` (conclusive=false) instead of
  `AmbiguousPeak`.
- **Minimal fix:**
  1. Compute the residual/structural noise bound with a noise estimate that
     cannot be inflated by coherent off-peak arrivals (e.g. a robust
     lower-tail/MAD noise estimate or a bounded-noise-energy upper
     confidence test where all significant above-noise residual samples count
     as structured), never subtracting `L*sigma^2` using a trace SNR that
     includes the unmodeled secondary.
  2. Gate the single-arrival branch too: refuse `AmbiguousPeak` whenever the
     single-arrival PSLR/conservative upper bound is below threshold (apply
     the same conservative margin semantics); no `Proposal` with PSLR below
     the configured gate should be returned.
  3. Evaluate residual coherent peaks over the full trace (or a wider/full
     residual matched-filter search) for the final decision, or explicitly
     refuse when structured residual energy outside the searched neighborhood
     exceeds the noise bound.

## R2 (Medium, blocking) — measurement-block channel-only noise false-accepts above-gate chirp multi-taps (and pure noisy measurement single acquires fake taps)

- **Location:** `crates/zac009-analysis/src/auto_ta/acoustic.rs`:
  measurement `noise_energy_fraction` from deconvolved IR `:2049-2077`;
  `skip_reference_conditioning` channel sigma
  `(noise_energy_fraction_chan / observation_len).sqrt()` `:3143-3151`
  and `:3638-3646`; raw-output observation truncation `:3581-3594`;
  joint LM/ratio gate `:2788-2897`, `:3684-3714`; `ratio_uncertainty`
  `:2660-2698`.
- **Exact repro (repository test chirp convention: `len=128`, 500→16000 Hz
  chirp amplitude 0.8, `FS=48000`; reference output = `shift(chirp, 10)`,
  speaker output = `shift(chirp, 5) + A * shift(chirp, 6)` plus noise only on
  the speaker output; reference output clean):**
  - Control: clean single chirp accepted (`lag=4.9964`, PSLR 238.715); clean
    multi-taps refused honestly: `A=0.51` → `AmbiguousPeak 5.848596`,
    `A=0.6` → `4.436975`, `A=0.9` → `0.915150`, `A=1.0` → `0.0`.
  - **Uniform speaker noise amplitude 0.02**, `A=0.51`: 7/20 seeds return
    conclusive proposals; seed 3 (LCG speaker seed `1003`) →
    **PROPOSAL**, `lag=4.9727`, `PSLR=7.139`, `second_lag=3.934`,
    `second_corr=0.3466`, `conclusive=true`, `peak_corr=0.9289`,
    `refSNR=26.4049`, `chSNR=30.7309` (true ratio 5.849 dB). `A=0.6` seed 16
    (`1016`) → conclusive `lag=4.9230 PSLR=7.638 2nd=3.870 corr=0.3345`
    (true 4.437 dB).
  - **Uniform speaker noise 0.05**, `A=0.51`: 8/20 seeds conclusive; seed 3
    (`1003`) → `lag=4.9398 PSLR=8.768 2nd=3.838 corr=0.3026 conclusive=true`
    (true 5.849 dB). **Uniform 0.01**, `A=0.51`: 5/20 conclusive; seed 3 →
    `PSLR=6.515`, `A=0.52` seed 3 → `6.338`.
  - **Gaussian speaker noise sigma 0.05**, `A=0.51` (`noise_gaussian` seed
    1002): 17/30 conclusive; seed 2 → `lag=4.9495 PSLR=8.147 2nd=3.944
    corr=0.3135 conclusive=true peak_corr=0.9286 refSNR=26.4049
    chSNR=30.5281`. `A=0.6` seed 2 (`1002`): 12/30 conclusive →
    `lag=4.9494 PSLR=6.484 2nd=3.954 corr=0.3624 conclusive=true`;
    `A=0.9`: 3/30 conclusive (seed 20 → `PSLR=9.748`); `A=1.0`: 2/30
    conclusive (seed 20 → `PSLR=9.709`).
  - Longer chirp (`len=256`, 300→18000 Hz amp 0.7, lag 5, sep 1, `A=0.51`,
    uniform speaker noise 0.02 seed `777`) also returns a conclusive proposal
    `lag=4.9952 PSLR=6.039`.
  - Noise on the **reference** only (0.05) or both (0.05) is conservatively
    refused (`AmbiguousPeak` 2.03-4.38 dB across `A=0.4..1`); the false
    acceptance is specific to channel-side noise (both traces normalized
    separately, reference atoms clean, speaker noisy).
- **Pure noisy measurement single symptoms (same root cause):** with `A=0`
  (no secondary), reference clean `shift(chirp,10)`, speaker
  `shift(chirp,5) + noise`, uniform speaker noise:
  - amplitude `0.005`: **30/30** seeds conclusive PROPOSAL with a fake
    second tap (e.g. seed 1: `lag=4.9999 PSLR=41.348 2nd=-21.961
    corr=0.0046 conclusive=true`; seed 2: `2nd=-0.088 corr=0.0047`);
  - amplitude `0.01`: 30/30 fake second (`corr=0.0092/0.0095`);
  - amplitude `0.02`: 29/29 fake second (`corr=0.0184/0.0189`);
  - amplitude `0.05`: 26/26 fake second (`corr=0.0456/0.0462`), PSLR
    19.98-25.59 dB.
  The fake coefficient scales linearly with noise and passes the 4.5-sigma
  fit threshold every time; with Gaussian noise both reference/speaker noisy
  seeds still produce fake second lags (reference-only noise 7/10, speaker
  noise 10/10).
- **Root cause:** for `skip_conditioning` measurement raw outputs the channel
  noise sigma is
  `sqrt(channel_trace.noise_energy_fraction / observation_len)`, where
  `noise_energy_fraction` was estimated from the **deconvolved impulse
  response** (`prepare_trace` at `:2055-2075`) while the fit operates on the
  raw normalized output (length 128 truncated to observation length 107, each
  channel normalized by its own raw peak/norm). The domains/scales do not
  match; printed `chSNR≈30-31 dB` vs `refSNR≈26 dB` shows the noisy channel IR
  can even be assigned a higher SNR. The 4.5-sigma threshold/margin is then
  miscalibrated for raw noise; for adjacent chirp atoms separated by one
  sample the near-collinear LS/LM fit trades a ~0.05-sample delay drift
  against amplitude redistribution, lowering the fitted secondary ratio from
  0.51/0.6 to ~0.30-0.40 while remaining a low-cost fit.
- **Minimal fix:**
  1. Compute raw-measurement channel noise variance directly on the
     normalized raw observation (robust MAD/residual-based per-sample sigma,
     or propagate the raw-output noise floor with the same normalization and
     observation length), not from the deconvolved IR noise fraction; include
     reference noise consistently for raw analysis.
  2. Account for delay/amplitude covariance/ill-conditioning in the gate: e.g.
     evaluate the fitted ratio over the joint delay uncertainty/cost ridge or
     require a conservative ratio bound that cannot be reduced by small delay
     shifts; add a residual/structural check alongside the fitted taps.
  3. Add noisy measurement-block regression tests for speaker-only,
     reference-only and both-channel Gaussian/uniform noise across seeds and
     `A=0.51/0.52/0.6/0.9/1.0`, requiring refusal with honest PSLR and
     pure-single runs with no fake second tap.

## R3 (Medium, blocking) — fractional near-threshold/noisy multi-taps false-accept conclusively

- **Location:** `crates/zac009-analysis/src/auto_ta/acoustic.rs`:
  integer-lattice snapping `:3290-3317` (`tolerance =
  3 * (2K) * channel_sigma^2 = 6K*sigma^2`); fractional LM fit
  `:2788-2897`; candidate refinement `:3036-3122`; ratio uncertainty
  `:2660-2698`; gate/margin `:3684-3714`; noise sigma
  `robust_noise_sigma` `:2628-2658`.
- **Exact clean controls:** clean fractional paired taps `sinc(n-150+5+off)
  + A*sinc(n-150+4+off)` at `off ∈ {0.01,0.1,0.25,0.5,0.75}` and
  `A ∈ {0.51,0.6,0.9,1.0}` all refuse honestly (`5.849/4.437/0.915/0` dB);
  clean `off=0.01, A=0.502` refuses `AmbiguousPeak 5.985926` (true 5.9859 dB).
  All clean r4 R2 probes reproduce. The failures below occur only with noise.
- **Near-threshold near-integer repro (`len=300`, `off=0.01`,
  `A=0.502`, uniform noise amplitude `0.005` both traces, reference seeds
  `300+s`, speaker seeds `700+s`):**
  - **21/50 seeds** return conclusive PROPOSAL above the 6 dB gate; e.g. seed
    9 → **PROPOSAL** `lag=5.0000`, `PSLR=6.274`, `second_lag=4.0`,
    `second_corr=0.4364`, `conclusive=true`, `peak_corr=0.8983`,
    `refSNR=50.761`, `chSNR=50.780` (true 5.986 dB; gate 6 dB; clean refuses
    5.986 dB).
  - `A=0.505` (true 5.934 dB): 14/50 conclusive (up to `PSLR=6.221`, seed 9);
    `A=0.5012` (just above gate): 23/50 conclusive; `A=0.501` (below gate,
    true 6.003 dB): 23/50 accepted as correct; `A=0.51` at this noise/offset is
    0/50 (all refused). Offsets `0.05/0.5/0.75` also show leaking seeds at
    `A=0.502`: `off=0.05` 2/20 (`PSLR=6.203`, seed 9); `off=0.5` 1/20
    (`PSLR=7.212`, seed 18, `lag=5.513`, `2nd=4.411`, `corr=0.3406`,
    `peak_corr=0.8518`); `off=0.75` 1/20 (`PSLR=6.794`, seed 8, `lag=5.768`).
- **Stronger noisy fractional repros:**
  - `off=0.1`, `A=0.51`, uniform noise `0.01` both traces, seed 24
    (ref seed `324`, speaker seed `724`): **PROPOSAL** `lag=5.1289`,
    `PSLR=7.032`, `second_lag=3.993`, `second_corr=0.2995`,
    `conclusive=true`, `peak_corr=0.9214`, SNRs `44.77/44.38` (true 5.849 dB;
    clean refuses 5.849); 1/25 seeds.
  - `off=0.25`, `A=0.6`, Gaussian noise `sigma=0.05` both traces, seed 25
    (ref seed `325`, speaker seed `725`): **PROPOSAL** `lag=5.0000`,
    `PSLR=10.646`, `second_lag=4.0`, `second_corr=0.2251`,
    `conclusive=true`, `peak_corr=0.5723`, SNRs `26.11/26.92` (true
    4.437 dB; clean refuses 4.437); 1/25 seeds.
  - Same `off=0.01, A=0.502, noise 0.005`: seeds 3/4/7/8 of a smaller 10-seed
    set returned conclusive `PSLR 6.18-6.23` with integer `lag=5.0/2nd=4.0`.
- **Root cause:** two related noise-bias mechanisms. (a) For near-integer
  offsets the snapping tolerance `6*K*sigma^2` grows with noise and accepts
  snapping the near-integer fractional fit to integer delays. Integer delta
  atoms sample the fractional shifted sinc at exact integer samples, giving
  biased coefficients (e.g. for `off=0.01, A=0.502` the fitted ratio becomes
  ~0.486 < gate 0.50119 on a well-conditioned 50 dB trace); the gate then sees
  a lower snapped ratio than the true model. (b) For other fractional offsets
  the near-collinear fractional atom fit/delay drift under noise biases the
  fitted ratio downward; `ratio_uncertainty`/adaptive margin (k capped at 3,
  and `ratio_uncertainty` using only channel `robust_sigma`, not combined
  reference error sigma) does not cover the delay-covariance/ridge bias, so
  a point ratio below gate yields a conclusive proposal even for true ratios
  far above gate (e.g. true 4.44 dB reported 10.65 dB).
- **Minimal fix:**
  1. Make the gate decision invariant to snapping: compute/report the ratio
     from (or compare against the gate using the more conservative of) the
     unsnapped fractional fit and the snapped fit; require the snapped ratio
     to have an explicit uncertainty/bias margin encompassing the snap cost;
     preferably only snap for reporting lags after the gate decision, never
     for gating.
  2. Propagate delay/amplitude covariance (and combined channel+reference
     noise variance) into the secondary ratio bound; add a conservative
     upper bound that covers fractional delay/drift uncertainty (e.g.
     profile/worst-case ratio over the residual cost ridge, or require a
     margin that cannot be satisfied by delay-drift-induced ratio reduction).
  3. Add noisy fractional regression tests across offsets `0.001..0.75`
     (both sides), `A` values near gate (`0.501..0.51`) and above
     (`0.6/0.9/1.0`), uniform/Gaussian noise, and seed sweeps; require
     `AmbiguousPeak` or a conservative refusal whenever the unsnapped true
     coherent ratio is at/above gate.

## Low residuals (non-blocking, precise)

- **L1 — resolution-limit/sub-0.35 and narrowband wording not fully precise
  (r4 R4 residual class).** Clean sub-sample pairs at separation `0.20-0.27`
  still return conclusive high-PSLR proposals: `sep=0.25, A=0.51` →
  `PROPOSAL lag=5.075 PSLR=56.262 conclusive=true`; `sep=0.27, A=0.51` →
  `PROPOSAL lag=5.09 PSLR=42.3 2nd=2.792 conclusive=true` (spurious
  second-lag value); below-gate
  `sep=0.25, A=0.4` reports `PSLR=44.3`/`lag=5.07` vs true 7.96 dB
  (`sep=0.2-0.27` range; `sep=0.28` resolves/refuses honestly). README
  `:461-464` documents merging closer than `0.35` as model-relative, but the
  reported 44-56 dB is produced after subtracting trace-tail energy as noise
  (`structural_excess=0`), not a model residual, and the docs do not state
  above-gate merged arrivals can be accepted conclusively. Likewise clean
  narrowband `bw=0.25 sep=1` and `bw=0.125 sep=1-3` return conclusive
  PSLR 35-40 dB for above-gate taps; noise flips clean-refused
  `bw=0.125 sep=4` (`A=0.51`, uniform `0.03`) to conclusive `PSLR=35.7`, and
  Gaussian `sigma=1.5/2.5` main-lobe pairs (`sep=1/2`, `A=0.51-1`) from clean
  refusal to conclusive `PSLR 26.7-38.9`. README `:465-469` calls these a
  resolution-limit class but does not state that reported PSLR is
  model-relative and may exceed the gate conclusively for these overlaps; add
  explicit wording and/or a resolution-uncertainty refusal so users are not
  misled.
- **L2 — pure-noise false second taps / false refusals / non-conclusive
  low-PSLR proposal.** Direct delta pure single + Gaussian noise
  (`len=100, sigma=0.08`, 100 seeds): 94 accepted, 6 `LowSnr`, 3 accepted with
  fake second taps (`seed=72` `PSLR=10.525 2nd=33 corr=0.2411`;
  `seed=73` `PSLR=10.969 2nd=11 corr=0.2242`; `seed=89` `PSLR=11.66 2nd=-26
  corr=0.207`), all conclusive; this violates "pure single no fake second
  lag". Smooth pure single (`bw=0.125`, `len=256`, uniform `0.08` both sides):
  18/20 accepted, 2/20 false refused `AmbiguousPeak 0.693/2.909 dB`
  (seeds 11/14; reference-only noise 1/10) — conservative direction but
  contradicts README "pure single arrivals ... accepted and report a
  noise-limited PSLR". Gaussian pulse pure single (`sigma=1.5`,
  `len=256`, Gaussian noise `0.08`, seed 6): PROPOSAL `PSLR=3.212`
  `conclusive=false` instead of refusal/honest gate, an instance of the
  ungated single-branch issue in R1. Direction is mostly conservative; R3 Low
  remains partially open for smooth references/fake noise taps.
- **L3 — conservative near-threshold below-gate refusals.** With noise,
  `A=0.48/0.49/0.5` (true 6.38/6.20/6.02 dB, all below the ratio gate) are
  frequently refused `AmbiguousPeak`: across 90 runs (30 seeds × uniform
  `0.005`, uniform `0.02`, Gaussian `0.05`, `len=300`) `A=0.48` had 33
  proposals, `A=0.49` 18, `A=0.5` 0; all above-gate `A=0.501..0.52` had 0
  proposals. Clean `A=0.5` is accepted `6.0206 dB`. Direction is safe and
  README `:438-440,474-477` documents conservative near-threshold refusals;
  note it is broad (all three noise levels refuse `A=0.5`).
- **L4 — README claim alignment.** Update in the same remediation:
  `:420-427` "coefficient covariance `sigma_eff^2*G^-1` / snapping preserves
  clean fractional delays and keeps integer multi-tap lags unblended" — under
  noise channel-only measurement sigma is not `sigma_eff` for raw output and
  snapping changes the gate outcome (R2/R3); `:438-440` near-threshold
  small-noise seeds refuse — contradicted for fractional offsets under noise
  (R3); `:443-446` single-arrival honest finite PSLR — far-secondary case
  reports trace SNR 30-36 dB and ungated branch returns below-gate Proposals
  (R1/L2); `:480-485` measurement-block chirp/noise ratios honestly — channel
  noise contradicts (R2). `second_peak_correlation_abs` doc `:1155-1163` and
  README `:449-454` now match behavior (R4 field drift closed).

## Gates reproduced independently

| Gate | Command | Result |
|---|---|---|
| Frontend install | `cd apps/studio && npm ci --offline` (byte-identical `/tmp` copy; host root volume full) | 150 packages added, 0 vulnerabilities |
| Frontend tests | `npm test -- --run` | **18 files, 186 tests passed**, 0 failed (~19.7 s); includes `ax-core` accessibility suite with `violations === []` assertions |
| Frontend build | `npm run build` | `tsc --noEmit` + Vite build OK; `dist` JS 579.60 kB (gzip 151.84 kB), >500 kB chunk warning unchanged |
| Studio Rust format | `cd apps/studio/src-tauri && cargo fmt --all -- --check` | exit 0 |
| Studio Rust clippy | `cargo clippy --all-targets --offline -- -D warnings` | exit 0 (target `/tmp/r5-studio-rust-target`) |
| Studio Rust tests | `cargo test --offline` | **96 passed** (1+13+6+28+6+16+13+13), 0 failed |
| Root offline CI | `PYTHON_BIN=python3 CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/tmp/zac-studio-target ./scripts/ci.sh` | exit 0; fixtures `73 fixtures, 6 metadata, 26 protocol entries`; Python `Ran 308 tests — OK (skipped=7)`; workspace Rust **293 passed**; fmt/clippy clean |
| Diff whitespace | `git diff --check` | exit 0 |
| Independent acoustic probe harness | temporary `/tmp/r5-probe` crate with path dependency (own signals/noise/blocks; removed) | r4 exact probes fixed; R1/R2/R3 bypasses reproduced (details above); clean/length/rate/edge/noise matrix probed |

## Prior findings closure verification

- **r4 R1 (noisy multi-tap residual) exact probes fixed:** independently
  reproduced all listed r4 cases: `len300 u.08 A=.51` → `AmbiguousPeak
  5.116239`; `len64 u.08 A=.51` → `5.174425`; `len64 u.10 A=1` →
  `0.294770`; `len100 Gaussian .05 A=.51` → `5.354919`; `len100 Gaussian .08
  A=1` → `1.450805`; near-threshold `A=.502 @ noise .005` / `A=.51 @ .02` /
  `A=.51 @ .05` both sides → `5.9336/5.5541/5.3958` and
  `5.8906/5.4481/5.0023`; chirp clean single accepted `lag=4.996 PSLR=238.715`;
  chirp multi `.51/.6/.9/1` refused `5.848596/4.436975/0.915150/0.000000`.
  12-seed and randomized clean above-gate matrices had no conclusive
  false proposals in the reviewer probes except the new R1/R2/R3 cases above.
- **r4 R2 (clean fractional-offset integer-separated) fixed:** independent
  matrix `off∈{0,.01,.1,.25,.5,.75}`, `A∈{.51,.6,.9,1}`, both sides all
  refused honestly with matching PSLRs; below-gate `A=.4` all accepted honest
  `7.9588 dB` with unblended fractional lags (`±0.02`); triples clean refused
  `3.010`; sample-rate `44.1/48/96/192 kHz` identical. Residual noise-driven
  fractional failures are R3 above.
- **r4 R3 (pure single Gaussian tails / one-sided exact-zero ref) fixed for
  direct delta cases:** direct delta `len=100 Gaussian .08` 100 seeds →
  94 proposals (6 `LowSnr`, 0 false ambiguity refusals), `len=300 Gaussian
  .05` 50 seeds → 49 proposals + 1 pre-existing `NoClearPeak` at 0.4990
  (<0.5), no ambiguity refusals; exact-zero reference with one-sided channel
  noise `0.02/0.05/0.08` → 40/40 proposals each, no false second lags. Residual
  smooth-reference pure-noise issues/fake taps are L2.
- **r4 R4 field semantics closed:** `second_peak_correlation_abs`
  doc/README now state normalized largest secondary fitted tap coefficient
  (legacy clean-noiseless branch keeps worst local-peak magnitude); observed
  clean `[1,0.4]` `0.3714`, clean single legacy `0.0` (second diagnostic
  local-peak lag retained by golden), no contract shape change; resolution
  wording improved but residual L1/L4 precision remains.
- **Clean/regression goldens unchanged:** clean delta `lag=5 PSLR=313.408
  second_lag=1.0 corr=0` preserved; clean fractional single `0/.25/.5/.75`
  accepted with accurate lags; clean narrowband single `bw
  .25/.125/.0625` offsets accepted finite PSLR ≥6; r2 `sep=1` clean matrix
  `A=.4/.5/.501` accepted `7.9588/6.0206/6.0032`, `A=.51/.52` refused
  `5.8486/5.6799`; equal-close `sep=1..12` both sides refused `0.000`;
  low tap `A=.4` sep `1..12` accepted `7.9588` with correct primary/secondary
  lags; integer above-gate clean/noisy `len=32..1000` and one-sided ref multi
  refused honestly.
- **Prior Phase 4 M1/M2/L1/L2/L4–L7 and r2/r3/r4 closure:** no changes to
  Studio UI/bridge/contracts/Python/fixtures in the review window; 186 FE,
  96 Studio Rust (including contract/service/boundary/analysis goldens), 293
  workspace Rust and 308 Python tests pass; no regression found.

## Scope, security, packaging, 4D

- **Changed files in window `8c93503..6527a22`:** only
  `crates/zac009-analysis/README.md`,
  `crates/zac009-analysis/src/auto_ta/acoustic.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r4_remediation.rs`,
  `docs/architecture/task-board.md`. No changes to
  `apps/studio/src/**`, `src-tauri/**`, `contracts/**`, screenshots,
  `package.json`/lock, `Cargo.lock`, Tauri config/capabilities,
  `python-zac009/**` or `fixtures/**`. `git diff --check` clean.
- **No dependency/config/security drift:** no new deps or lockfiles; no new
  plugins/capabilities/permissions; `unsafe_code = forbid` unchanged. Static
  scan of added `acoustic.rs` code and wider workspace finds no
  `std::fs`/`std::net`/`std::process`/`Command`/`File::open`/`/dev/`/
  hidraw/hidapi/cpal/alsa/socket/audio/playback/capture or `unsafe`/ffi path;
  no hardware/network/filesystem/audio access code exists here. All probe/CI
  work was local CPU-only; no device nodes or network installs.
- **Proposal safety flags unchanged:** `proposal_only=true`,
  `requires_user_review=true`, `auto_apply=false`,
  `hardware_write_attempted=false`; refusals `proposal_created=false`,
  `auto_apply=false`, `hardware_write_attempted=false`; no apply/stage/write
  action added.
- **Screenshots/docs:** screenshots unchanged: 54 PNG files, 54 README rows
  (plus header), 16 current Analysis + 38 historical Phase 3; no UI changed
  in this window. Packaging notes (`apps/studio/README.md` Linux debug `.deb`
  documented; Windows/macOS/signed/release untested) remain honest; full
  `.deb` rebuild not rerun (config unchanged).
- **4D:** **not performed and not authorized**; H1/H2/H3 remain
  NOT_REQUESTED. No ACK, RAM readback, measured audio effect or verified
  EEPROM persistence equivalence is claimed anywhere. No real acoustic/hardware
  capture or live audio adapter exists in this change.
- **Task-board metadata nit:** P4-13 cites remediation-branch commit
  `ca9a475`; integrated commit on this branch is `9b7f861` (docs-only
  metadata; not modified by reviewer).

## Roadmap Phase 4 scope / exit

- **4A analysis foundation:** delivered/verified; no regression.
- **4B Auto EQ:** M1/M2/L2/L6 closure retained; no regression.
- **4C Auto Time Alignment:** coherent matched-filter/OMP rewrite fixes r4
  R1/R2 exact repros and clean/golden matrices, but new/remaining Medium
  false-accept paths exist for out-of-window/edge coherent arrivals (R1),
  noisy measurement blocks (R2), and noisy fractional near-threshold pairs
  (R3). R4 field semantics closed; resolution-limit and README Low residuals
  remain.
- **4D hardware characterization:** not performed/authorized (H1/H2/H3
  NOT_REQUESTED); before any real measurement/write the owner must explicitly
  authorize exact scope and provide hardware gate/baseline, single-variable
  reversible A/B/A tests, write/restore confirmation, operator measurements,
  and a separately approved live audio capture adapter with calibrated
  mic/SPL chain and real latency/drift data.
- **Exit gate P4 offline:** **CHANGES REQUIRED** until R1/R2/R3 false-accept
  paths are fixed, regression-tested (including noisy measurement blocks,
  far/edge arrivals, and noisy fractional near-threshold offsets), and README
  claims are corrected. No Blocker/High found; all other gates pass; prior
  closure retained.

## Residual verification limitations

- Independent probes are synthetic (exact deltas, ideal sinc/fractional
  shifts, windowed-sinc/Gaussian pulses, deterministic LCG uniform/Gaussian/
  one-sided/sparse/colored/non-stationary noise, synthetic measurement chirp
  blocks); they are not hardware or real acoustic captures, and 4D/live audio
  remains intentionally absent.
- FE commands/tests/build ran from an unchanged `/tmp` copy because the host
  root filesystem had ~50 MB free (`npm ci` in the worktree hit ENOSPC);
  `diff -qr` verified source identity except generated `src-tauri/gen` created
  by the Studio Rust build and removed afterwards. All generated artifacts
  (`node_modules`, `dist`, `gen`, `__pycache__`, temp probe/copy/cache/logs)
  were removed; worktree clean apart from this report.
- axe-core assertions ran inside `npm test -- --run` (0 violations asserted in
  the existing accessibility suite); `color-contrast` remains disabled in
  jsdom and no real WebView/browser E2E or `.deb` rebuild was rerun in this
  re-review (UI/config unchanged in window).
