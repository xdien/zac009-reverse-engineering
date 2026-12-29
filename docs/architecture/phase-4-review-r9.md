# ZAC Studio — Phase 4 Independent Re-Review r9 (P4-22)

- **Branch / HEAD:** `feat/zac-studio-p4-review-r9` at `aa83865`
  (`docs: complete r8 hidden-absorbed remediation and start Phase 4 re-review r9`);
  worktree clean at start and at report time apart from this report.
- **Review scope:** P4-21 remediation window `60fe520..aa83865`
  (`282e5a9` analysis fix, `aa83865` task-board; equivalent cherry-pick
  `41e2ad3` on `dev`), reviewed independently against
  `docs/architecture/phase-4-review-r8.md` and the r7/r6/r5/r4/r3/r2
  findings. Worker remediation claims and task-board status were not treated
  as evidence. Wider Phase 4 scope was rechecked for scope/security drift.
- **Out of scope / not performed:** 4D hardware characterization; H1/H2/H3
  remain NOT_REQUESTED/unauthorized. No hardware, HID, USB, UART, audio
  capture/playback, `/dev/hidraw*`, device node, network installs or live
  audio were used.
- **Reviewer:** independent QA/reviewer; only
  `docs/architecture/phase-4-review-r9.md` was written.
- **Environment:** offline Linux host, Node `v22.23.4`, npm `10.9.9`,
  rustc/cargo `1.100.1`; `CARGO_TARGET_DIR=/tmp/zac-studio-target`; frontend
  gate from the offline npm cache. Independent temporary `/tmp` probe crate
  with own release-build LCG uniform/Gaussian/one-sided noise, delta/sinc
  atoms, sampled Gaussian pulses (sigma 0.5–2.0) and analytically evaluated
  fractional-delay chirps; all probe crate, target dirs, FE
  `node_modules`/`dist`, `src-tauri/gen`, Python `__pycache__` and logs were
  removed.
- **Date:** 2026-12-29.

## Verdict: **CHANGES REQUIRED** — Phase 4 offline exit gate not accepted

No **Blocker** or **High** defect was found (no hardware/security path, no
fabricated ACK/readback/audio claim, proposal/refusal safety flags and
contracts unchanged). All reproduced gates pass: FE `npm ci --offline`,
18 files / 186 tests, axe 2/2, build; Studio fmt/clippy/96 Rust tests; root
offline CI fixtures 73/6/26, Python 308 skipped=7, Rust fmt/clippy/workspace
316; `git diff --check` clean.

The **exact r8 R1a/R1b/R2a/R2b repros are fixed conservatively** (all refuse
`AmbiguousPeak` at 6.0), the new r8 remediation tests pass, and all reproduced
r7/r6/r5/r4(693-run)/r3/r2/clean matrices pass. However the hidden/absorbed
bound and accepted-PSLR honesty are still bypassed by three independent
mechanisms on admissible (`>= 0.35`-sample) near-collinear geometry under
measurable noise, producing conclusive above-gate false accepts and
multi-dB PSLR overstatement. Three **Medium-severity, blocking** defects
remain:

1. **R1 (Medium, blocking) — a strong-resolved extra tap disables the
   hidden/absorbed bound (`strong_multi`)**, so a near-collinear hidden
   arrival is not bounded and a smooth/delta noisy signal is conclusively
   accepted above the gate with ~10–13 dB PSLR overstatement. Exact
   `hidden-only` control refuses; exact `far-only` control accepts
   conservatively; adding both to one signal accepts falsely.
2. **R2 (Medium, blocking) — measurement-block near-collinear absorbed
   arrivals bypass the hidden scan** because `skip_reference_conditioning`
   keeps the scan floor at `0.35` instead of `0.22`. Noisy measurement chirps
   with an admitted `0.35`-sample hidden arrival are conclusively accepted at
   PSLR ~11.7–12.0 dB (`true 5.8486`) across seeds, and below-gate `A=.48`
   accepted PSLR overstates by +5.4–5.6 dB; clean and far-separated controls
   refuse honestly.
3. **R3 (Medium, blocking) — low-noise / wide-pulse smooth absorbed arrivals
   understate the hidden ratio, and absorbed offsets below the fixed `0.22`
   floor are skipped** (delta sub-0.35 absorbed `.22–.25`); accepted
   conclusive proposals return above-gate false accepts (PSLR 7.53/7.42 vs
   true 4.437; 6.18 vs 5.849) and accepted below-gate overstatement (+0.94
   dB; delta +2.21…+4.85 dB). Cause: smooth threshold scale `0.75`, a
   noise-proportional bound that shrinks at low noise while fitted primary
   coefficient inflation is only partly compensated, residual coherent
   amplitude not converted to hidden amplitude, and fixed `0.22` offset floor
   versus absorption shifts up to ~0.13.

Residual **Low** notes (non-blocking, precise) are listed below.

## Independent probe methodology

The reviewer built a separate temporary `/tmp` Rust binary with a path
dependency on `crates/zac009-analysis` (release build; own LCG
uniform/Gaussian/one-sided noise, exact delta/sinc atoms, sampled Gaussian
pulses of sigma 0.5–2.0, analytically evaluated causal fractional-delay
chirps, and helpers enforcing safety-flag / refusal-clamping / PSLR-honesty
assertions). It reproduced the exact r8 repros, exact r7/r6/r5/r4/r3/r2
regressions, 693-run r4 matrix, several thousand targeted/randomized cases including
edges, fractional primaries, lengths 32–1024, reference noise, both-channel
measurement noise, low noise `1e-4…1e-3`, strong far + hidden near-collinear
signals and pulse-width variants. All probes were CPU-only/local and were
removed afterwards.

## R1 (Medium, blocking) — strong-resolved extra tap disables the hidden/absorbed bound

- **Locations:** `crates/zac009-analysis/src/auto_ta/acoustic.rs`:
  `ROBUST_TAP_SIGMA_MULTIPLIER = 1.5` `:160`,
  `STRONG_TAP_SIGMA_MULTIPLIER = 2.0` `:168`,
  `LARGE_SECONDARY_RELATIVE_COEF = 0.25` `:174`,
  extraction strong/robust classification `:3847-3964`,
  `let strong_multi = fit.coefs.len() > 1 && all_extra_taps_strong` `:4082`,
  hidden bound skipped when `strong_multi` `:4084-4104`,
  near-collinear guard only checks fitted atom pairs `:4538-4542`.
  README claims `crates/zac009-analysis/README.md:484-490`, `:608-614`.
- **Exact repro R1a — smooth, noisy, admitted sep `0.35`:**
  - `len=300`, reference `gaussian_pulse(150, sigma=.8)`, speaker
    `gaussian_pulse(145,.8) + 0.51*gaussian_pulse(144.65,.8) +
    0.2*gaussian_pulse(185,.8)` (hidden lag 5.35, far tap lag -35), Gaussian
    speaker noise `σ=.006 seed=2`: **PROPOSAL** `conclusive=true
    lag=5.1081 PSLR=16.8404 dB second_lag=-35.0
    second_corr=0.1334`. True coherent ratio `sqrt(.51²+.2²)=0.5478`
    (**true PSLR 5.2273 dB**, above the 6 dB gate; reported overstatement
    **+11.61 dB**).
  - `amp=.6` hidden, `far=.2`, `σ=.006 seed=3`: **PROPOSAL PSLR=17.3340 dB**
    vs true `3.9794 dB` (**+13.35 dB**).
  - `amp=.51` hidden, `far=.3`, `σ=.006 seed=2`: **PROPOSAL PSLR=13.5598**
    vs true `4.558 dB` (**+9.00 dB**).
  - Controls: the same hidden-only signal (no far tap) refuses
    `AmbiguousPeak` `5.999999999`; the far-only control (`0.2`, lag -35)
    accepts conclusively PSLR `13.4233` vs true `13.9794` (conservative
    −0.56 dB). Only the combination fails.
- **Exact repro R1b — delta, noisy, admitted sep `0.35`:**
  - `len=300`, reference `delta[150]=1`, speaker `delta[145]=1 +
    0.51*sinc(n-144.65) + 0.2*sinc(n-190)` (far lag -40), Gaussian speaker
    noise `σ=.012 seed=4`: **PROPOSAL** `conclusive=true lag=5.1139
    PSLR=15.5101 dB second_lag=-40.0 second_corr=0.1347` vs true `5.2273 dB`
    (**+10.28 dB**).
  - `amp=.6`, `far=.2`, `σ=.012 seed=4`: **PROPOSAL PSLR=16.0036** vs true
    `3.9794` (**+12.02 dB**); `amp=.51`, `far=.3`: **PSLR=12.5997** vs
    `4.558` (**+8.04 dB**).
  - Controls: hidden-only exact r8 repro refuses `AmbiguousPeak` `6.0`;
    far-only `0.2` lag -40 accepts PSLR `12.3172` vs true `13.9794`
    (conservative −1.66 dB).
- **Root cause:** `all_extra_taps_strong` becomes true for the far resolved
  secondary (significance `>= 2*threshold` or coefficient `>=25%` primary),
  so `strong_multi` sets `hidden_tap_ratio = 0`; the near-collinear
  fail-closed check only inspects fitted atom pairs (primary vs far tap),
  not absorbed hidden residual energy near the primary. The hidden/absorbed
  bound was explicitly skipped for strong-multi to preserve noisy multi-tap
  honesty, but that allows any resolved far tap to mask an above-gate
  absorbed near-collinear secondary.
- **Minimal fix:** never disable the hidden/absorbed-arrival bound merely
  because extra taps are strong; compute the absorbed/near-collinear bound
  for every fit (at least around every fitted tap, retaining the fitted
  coefficient/residual ratio), include it in the gate and reported ratio,
  and add strong-far + hidden-near-collinear regressions for delta/smooth,
  edges, amplitudes and seeds. Preserve clean noise-free goldens via the
  existing zero-noise skip.

## R2 (Medium, blocking) — measurement blocks keep the 0.35 hidden scan floor and miss absorbed near-collinear arrivals

- **Locations:** `acoustic.rs`: branch when fitting measurement blocks
  `let skip_conditioning = reference.from_measurement_block ||
  channel_trace.from_measurement_block` `:4380-4381`; hidden scan floor
  selection `let min_separation = if skip_reference_conditioning {
  MIN_TAP_SEPARATION_SAMPLES } else { HIDDEN_MIN_SEPARATION }` `:4093-4097`;
  `HIDDEN_MIN_SEPARATION = 0.22` `:138`. README measurement/noisy claims
  `README.md:576-581`, `:617-625`.
- **Exact repro — analytic causal fractional-delay chirp measurement block:**
  - `len=128`, shared `test_input = chirp(500..16000 Hz, amp .8, t=i/FS)`;
    reference `measured_output` = same chirp delayed by 10 samples; speaker =
    chirp delayed 5 samples + `0.51 *` chirp delayed 4.65 samples (lag 5.35,
    sep `0.35`) + Gaussian speaker noise `σ=.01 seed=1`: **PROPOSAL**
    `conclusive=true lag=5.1152 PSLR=11.7650 dB second_lag=None`. True ratio
    `0.51` = **true PSLR 5.8486 dB** (below gate; **+5.92 dB overstatement**
    and conclusive above-gate false accept).
  - Seeds 1–5 all accept: PSLR `11.7650 / 11.9498 / 11.7325 / 11.9514 /
    11.8881` vs `5.8486` (+5.88…+6.10 dB); `σ=.005/.02/.03` and uniform
    `.01/.02` also accept (matrix below).
  - Both-channel noise (`σ=.01` seeds speaker 1 / reference 51): **PROPOSAL
    conclusive PSLR=6.8375** vs `5.8486` (**+0.99 dB**).
  - Below-gate `A=.48` same noise seeds 1–3: **PROPOSAL PSLR 11.7345 /
    11.9668 / 11.7383** vs true `6.3752` (**+5.36…+5.59 dB**), conclusive
    accepted proposals that overstate badly.
  - Controls: clean noiseless `sep=.35 A=.51` refuses `AmbiguousPeak 6.0`;
    clean `sep=.4` refuses; far-separated measurement `sep=1/2/5` refuses
    honestly (`5.81–5.86`) for both clean and noisy speaker/reference cases.
- **Breadth:** independent measurement matrix crossed lengths 128/256,
  amplitudes `.3/.4/.51/.6`, separations `.22/.25/.3/.35/.4/.5/.75/1.0`,
  clean + Gaussian `.005/.01/.02/.03` (5 seeds) + uniform `.01/.02`
  (5 seeds):
  - `len=128 A=.51 sep=.35`: 14 of 31 configurations conclusively accepted
    above the true gate (17 refused); `A=.6 sep=.35`: 15/31 accepted;
    `len=256 A=.51 sep=.35`: 10/31 accepted; `sep=.3/.4` accepted too.
  - Below-gate overstatement: `len=128 A=.4 sep=.35` 11/31 accepted with
    >+0.2 dB overstatement, `len=256` `A=.3/.4 sep=.35/.4` 5–10/31.
  - `sep=.5/.75/1.0` had no above-true accepts (extraction splits the second
    tap and the near-collinear guard refuses); the failure is the absorbed
    sub-0.5 range. Clean `sep=.35/.4` refused, so measurement blocks have the
    same absorbed-offset gap r8 fixed for direct impulse responses.
- **Root cause:** for measurement blocks (`skip_reference_conditioning=true`)
  the hidden scan filter rejects every candidate delay within `0.35` samples
  of a fitted tap, so an absorbed `0.35`-sample arrival whose fitted delay
  shifted ~0.11 toward it (distance ~0.24) is never evaluated. The single
  branch accepts on fitted/noise ratio; the near-collinear guard only sees
  fitted pairs and the residual is below the 8-sigma extraction threshold at
  these noise levels.
- **Minimal fix:** use the same dense absorbed scan floor
  (`HIDDEN_MIN_SEPARATION`/equivalent), threshold scale and absorbed
  residual handling for measurement blocks as for direct impulse responses
  (remove the `MIN_TAP_SEPARATION_SAMPLES` special case at `:4093-4097`);
  keep clean measurement singles/below-gate multi-taps accepted, and add
  measurement chirp sub-sample near-collinear regressions (speaker-only,
  reference-only, both-channel noise, lengths 128/256, amplitudes
  `.3–.6`, seeds).

## R3 (Medium, blocking) — low-noise / wide-pulse absorbed smooth ratios understate the hidden amplitude; fitted-distance floor skips absorbed offsets

- **Locations:** `acoustic.rs`: `HIDDEN_SMOOTH_BOUND_THRESHOLD_SCALE = 0.75`
  `:149`, `HIDDEN_MIN_SEPARATION = 0.22` `:138`,
  `HIDDEN_SCAN_OFFSETS` `:121-124`, hidden bound
  `B(d) = threshold * scale * sigma / sqrt(perp(d))` and
  `a_min = |A_primary_fit| - B(d)*|c(d)|` `:3661-3745`, primary inflation
  absorption, residual coherent coefficient `:4048-4062` used only as
  `coefficient_abs/primary` (not divided by `sqrt(perp)`). README claims
  `README.md:480-490`, `:576-581`, `:608-612`.
- **Exact repros (smooth Gaussian pulse sigma 1.5, admitted sep `0.35`,
  Gaussian speaker noise `σ=.001`):**
  - `len=64`, reference center 32, primary center 27, hidden center 27.35
    (hidden lag 4.65), `A=.6 seed=20`: **PROPOSAL** `conclusive=true
    lag=4.8690 PSLR=7.5334 dB second_lag=None` vs true `4.4370 dB`
    (**+3.10 dB**, above-gate false accept).
  - `len=128`, reference center 64, primary 59, hidden 59.35, `A=.6 seed=2`:
    **PROPOSAL** `lag=4.8695 PSLR=7.4167` vs `4.4370` (**+2.98 dB**).
  - `len=300`, reference center 150, primary 145, hidden 145.35,
    `A=.48 seed=38`: **PROPOSAL** `lag=4.8859 PSLR=7.3138` vs `6.3752`
    (**+0.94 dB**, conclusive below-gate overstatement).
  - `len=300`, same geometry, `A=.51 seed=12`: **PROPOSAL** `lag=4.8826
    PSLR=6.1786` vs `5.8486` (**+0.33 dB**, conclusive above-gate false
    accept since true ratio `.51 > .5012`).
  - Seed sweeps (seeds 1–30, σ=.001, `len=300 p=145 sep=.35`):
    `A=.48`: 3 accepted, 2 overstate (seed 5 PSLR 7.148, +0.77 dB);
    `A=.51`: 6 accepted / 6 above-gate false accepts (seed 5 PSLR 7.397,
    +1.55 dB); `A=.6`: 7 accepted / 7 false accepts (seed 3 PSLR 6.698,
    +2.26 dB); `len=64 p=27 A=.6`: 3 accepted / 3 false accepts (seed 7
    PSLR 6.053, +1.62 dB).
- **Canonical pulse sigma 0.8 also affected at an edge / low noise:**
  - `len=300`, reference center 150, primary center 2, hidden center 1.65
    (sep .35), `A=.51`, Gaussian `σ=.003 seed=2`: **PROPOSAL**
    `lag=148.1096 PSLR=6.2867` vs `5.8486` (**+0.44 dB**, above-gate false
    accept); 1/30 seeds accepted (29 refused).
- **Delta absorbed offsets below the 0.22 floor (noisy, `len=64`):**
  - `p=27 sep=.22 A=.51` Gaussian `σ=.006 seed=1`: **PROPOSAL**
    `lag=4.9375 PSLR=8.0565` vs true `5.8486` (**+2.21 dB**, false accept);
    `A=.6`: **PSLR=8.5570** vs `4.4370` (**+4.12 dB**); `sep=.25 sign=-1
    A=.6`: **PSLR=9.2887** vs `4.4370` (**+4.85 dB**).
  - Adjacent `sep=.30/.35` refuse `6.0` in the same sample; clean delta
    `sep=.01` retains documented merged-class proposal PSLR `79.955`
    (`sep=.1/.2/.35` clean refuse).
- **Root cause:**
  1. The smooth hidden amplitude bound uses effective `6σ` (`threshold 8 ×
     scale 0.75`). At low noise `B(d)` is small; an absorbed hidden arrival
     also inflates the fitted primary coefficient (`A_primary_fit`), and
     `a_min = |A_primary_fit| - B|c|` only subtracts the noise bound, not
     the actual absorbed ridge inflation, so `hidden_ratio` can fall below
     the true ratio and below the gate. The orthogonal residual coherent
     amplitude (`residual_coherent_coefficient_abs ≈ A_hidden *
     sqrt(perp(d))`) is included only as a tiny `coefficient_abs/primary`
     term, not converted back to `A_hidden` via `1/sqrt(perp)`.
  2. The scan skips fitted distances `< 0.22` with a fixed floor; absorption
     shifts of ~0.13 (wide pulse/edge, or true sep `.22–.25`) place the
     hidden arrival at `.15–.22` from the fitted delay, so the actual
     absorbed geometry is never scanned and the hidden ratio is
     underestimated.
- **Minimal fix:** do not discount the smooth hidden threshold scale (or
  calibrate it with low-noise/wide-pulse controls); incorporate
  residual-coherent amplitude / absorbed ridge inflation into the hidden
  amplitude bound so a coherent hidden amplitude is not allowed to fall
  below the noise threshold; extend/adapt the absorbed scan floor below
  0.22 (or fail closed when a fitted primary shows absorbed ridge inflation
  / residual coherent energy); add regressions for pulse sigmas
  `.5/.8/1.5`, low noise `1e-4…1e-3`, edges, lengths 32–1024, and delta
  absorbed `.22–.25`. Correct README `:576-581`, `:608-612` if the sub-0.35
  noisy merged class is retained.

## Residual Low notes (non-blocking, precise)

- **L1 — README/test claims contradicted by R1–R3.** README
  `:484-490` says the hidden/absorbed bound applies to every multi-tap fit
  except strong-multi and that strong-multi is covered by the residual gate
  and near-collinear guard; R1 shows a strong far tap disables the bound and
  fitted-pair correlation misses the absorbed hidden arrival. `:576-581`
  claims noisy near-collinear/absorbed arrivals are covered down to 0.22
  samples from the fitted delay and accepted PSLR never overstates by more
  than noise tolerance; R2/R3 contradict this at measured noise on admitted
  `0.35`-sample geometry. `:608-614` claims noisy near-collinear pairs are
  deliberately refused and accepted below-gate values are honest; R2/R3
  contradict. Update claims together with fixes and add the missing
  measurement/pulse/sigma/low-noise/strong-far regressions (the 843-line
  `auto_ta_phase4_r8_remediation.rs` has no measurement near-collinear
  sub-sample, pulse-width, low-noise `1e-4–1e-3`, or strong-far + hidden
  cases; earlier r6/r7 helper tolerances remain loose).
- **L2 — conservative refusal trade (non-vacuous and documented).**
  Independent controls: direct noisy smooth near-collinear scan 768/768
  refused (including below-gate cases; conservative over-refusal after
  `strong_multi`/scale changes), edge near-collinear 576 refused / 64 clean
  honest accepted, measurement noisy far multi-taps 100/100 refused; weak
  far true secondary below 25% (A `.1–.24`) 45 accepted honest (max error
  `+0.000`) / 3 refused; pure noisy singles 37 accepted / 91 refused with no
  fake low-PSLR proposal; clean smooth/delta/measurement singles and clean
  below-gate multi-taps still accept. Refusals remain truthful; recalibrate
  after fixing R1–R3 so the bound does not merely switch to wholesale
  refusal.
- **L3 — clean sub-0.35 merged class remains (documented Low).** Clean
  delta `sep=.01` accepts PSLR `79.955` (r8 L1), clean measurement
  `len=256 A=.3 sep=.22` accepts model-relative PSLR `30.693` vs true
  `10.458` (+20.2 dB), clean measurement `len=128 A=.4 sep=.22` similarly
  overstates. README documents clean sub-0.35 merged fits as model-relative
  Low; ensure the noisy sub-0.35 statements (R3) do not claim exact hidden
  coverage while the 0.35 extraction guard still merges these arrivals.
- **L4 — refusal clamping and safety flags verified.** Across all matrices
  no refusal reported `peak_to_sidelobe_ratio_db >= 6.0` (displayed clamp
  `5.999999999` when fitted ratio exceeded the gate), no accepted PSLR
  below the gate, no `conclusive=false` low-PSLR proposal, and every
  proposal/refusal kept `proposal_only=true`, `requires_user_review=true`,
  `auto_apply=false`, `hardware_gate_required=true`,
  measured/DSP/hardware flags false.

## r8 remediation closure and prior regression verification

- **r8 exact repros now fixed conservatively:** r8 R1a delta (`len300
  .012/.02 seed4`, edge `p=0`, `len64 p=0 sep.36`, `len256 p=255 inward`),
  r8 R1b smooth (interior/edge/interior `p=2`, reference-noise `.003 seed11`),
  r8 R2a/R2b delta/smooth exact below-gate repros all refuse
  `AmbiguousPeak` at `5.999999999` (clamped below 6.0) or honest below-gate
  refusal. Independent 60-seed sweeps of r8 geometries (delta `len300 sep.35
  A=.51 σ=.012/.02`, `A=.6`, `len128 A=.501 σ=.02`; smooth `len300/256/128
  A=.51/.6 σ=.006`) found 0 accepted / 60 refused each.
- **r7 regressions:** clean smooth near-collinear sep `.35/.5`, smooth noisy
  seed1 `.001/.006` and hidden seed sweeps, delta clean/noisy interior and
  edge `p=0/299 seed9001` all refused (9/9 checked; plus full edge matrix);
  clean smooth single accepts lag `5.0000` PSLR `239.99997` no second tap.
- **r6 regressions:** smooth seed500 and 20-seed sweep 2000–2019 all refused
  (21/21); measurement uniform `.2/.4/.8` seeds 200–219 60/60 refused,
  Gaussian `.2/.4` seeds 300–319 40/40 refused; clean measurement single
  accepted lag `4.9964` PSLR `259.5714`; clean below-gate `A=.4` accepted
  PSLR `7.9588` (exact).
- **r5 regressions:** clean delta far `A=.51` sep 32–50 both sides 38/38
  refused; `A=.6/1.0` far 8/8 refused; length sweep 6/6 and delta edges
  `0/1/2/297/298/299` 6/6 refused; clean far below-gate `A=.4 sep=38`
  accepted lag `5.0` PSLR `7.9588` second lag `43`.
- **r4 693-run matrix:** independent reconstruction (11 offsets × 9
  amplitudes `.48–.6` × 7 profiles clean/uniform `.005` ×3 seeds/Gaussian
  `.05` ×3 seeds, len300 adjacent delta) = **693 runs, 385 above-gate**,
  0 false accepts, 0 above-gate refusal values, 47 below-gate accepted all
  honest (max error `+0.000`), 646 refused.
- **r3/r2 clean controls:** clean equal-close delta sep `1/2/5/12` both
  signs 8/8 refused at 0 dB; clean delta/smooth/measurement singles accepted
  (lag 5.0 / 5.0 / 4.9964); clean below-gate multi delta/smooth accepted
  exact `7.9588`; clean edge near-collinear matrix 64 accepted honest / 576
  refused / 0 overstates; workspace r2/r3 tests (narrowband pulses, noise
  cliff, shoulders) pass in the 316-test suite.
- **Length/fractional/far scan:** direct delta/smooth scan lengths
  32/64/100/128/256/300/512/1000/1024, interior/edges/fractional primaries,
  reference-noise/uniform/Gaussian/one-sided profiles: smooth direct 768/768
  refused, delta sep `>=0.30` all refused in diagnostic sample, no direct
  failures at admitted sep `>=0.35` except low-noise wide-pulse R3 and
  strong-far R1; delta failures concentrated at absorbed sep `.22/.25`
  (`R3`). Fractional-delay chirp measurement far `.5/1/2/5` refused
  honestly; clean measurement far accepted exact (`7.9588` at `A=.4`).

## Gates reproduced independently

| Gate | Command | Result |
|---|---|---|
| Frontend install | `cd apps/studio && npm ci --offline` | exit 0; 150 packages, 0 vulnerabilities |
| Frontend tests | `npm test -- --run` + `npx vitest run src/test/accessibility.test.tsx` | **18 files / 186 tests passed**; axe **2/2 passed** |
| Frontend build | `npm run build` | exit 0; Vite 66 modules, chunk-size warning only (`dist` removed) |
| Studio Rust format | `cd apps/studio/src-tauri && cargo fmt --all -- --check` | exit 0 |
| Studio Rust clippy | `cargo clippy --all-targets --offline -- -D warnings` | exit 0 |
| Studio Rust tests | `cargo test --offline` | **96 passed**, 0 failed |
| Root offline CI | `PYTHON_BIN=python3 CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/tmp/zac-studio-target ./scripts/ci.sh` | exit 0; fixtures `73 fixtures, 6 metadata, 26 protocol entries`; Python `Ran 308 tests — OK (skipped=7)`; Rust fmt/clippy clean; workspace Rust **316 passed**, 0 failed |
| Diff whitespace | `git diff --check` | exit 0 |
| Independent probe harness | temporary `/tmp` release crate (own signals/noise; removed) | r8 exact fixed; new R1/R2/R3 reproduced; r7/r6/r5/r4/r3/r2 matrices passed |

## Scope, security, packaging, 4D

- **Changed files in remediation window `60fe520..aa83865`:**
  `crates/zac009-analysis/README.md`,
  `crates/zac009-analysis/src/auto_ta/acoustic.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r8_remediation.rs` (new),
  `docs/architecture/task-board.md`. No changes to `apps/studio/src/**`,
  `apps/studio/src-tauri/**`, contracts, screenshots,
  `package.json`/lock, Cargo files/lock, Tauri config/capabilities,
  `python-zac009/**` or `fixtures/**`.
- **No dependency/config/security drift:** no new dependencies/lockfiles;
  no new plugins/capabilities/permissions; proposal/refusal safety flags
  unchanged; no apply/stage/write action added; contract JSON/CSV shapes
  unchanged (workspace contract tests pass). Static scan of added analysis
  code finds no `std::fs`, `std::net`, `std::process`/`Command`, `File::open`,
  `/dev/`, hidraw/hidapi/cpal/alsa, socket, audio/playback/capture, `unsafe`,
  FFI or hardware access.
- **Screenshots/docs:** screenshots unchanged: **54 PNG** files; no UI
  change in this window. Packaging notes in `apps/studio/README.md` remain
  honest: Linux debug `.deb` documented; Windows/macOS/signed/release
  untested/unconfigured.
- **4D:** not performed and not authorized; H1/H2/H3 remain NOT_REQUESTED.
  No ACK, RAM readback, measured audio effect or verified EEPROM persistence
  equivalence is claimed.

## Roadmap Phase 4 scope / exit

- **4A analysis foundation:** delivered/verified; no regression.
- **4B Auto EQ:** M1/M2/L2/L6 closure retained; no regression.
- **4C Auto Time Alignment:** exact r8 R1/R2 repros and r4/r5/r6/r7/clean
  matrices pass, but **R1 strong-multi hidden-bound bypass**, **R2
  measurement absorbed-scan gap**, and **R3 low-noise/wide-pulse absorbed
  understatement plus delta sub-0.35 absorbed skip** remain; Lows L1–L4
  above.
- **4D hardware characterization:** not performed/authorized; any future
  real measurement/write requires explicit owner authorization with scope,
  hardware gate/baseline, reversible A/B/A tests, write/restore confirmation,
  operator measurements and a separately approved live audio capture adapter.
- **Exit gate P4 offline:** **CHANGES REQUIRED** until R1 (hidden/absorbed
  bound applied to strong-multi fits), R2 (measurement uniform absorbed scan
  + regressions), and R3 (low-noise/wide-pulse and absorbed `<0.22` scan
  floor/primary inflation) are fixed, regression-tested, and README claims
  corrected. No Blocker/High found; all reproduced gates pass.

## Residual verification limitations

- Independent probes are synthetic (deltas, sinc atoms, sampled Gaussian
  pulses, analytically delayed chirps, deterministic LCG uniform/Gaussian/
  one-sided noise); they are not hardware or real acoustic captures, and
  4D/live audio remains intentionally absent.
- Sweeps are stratified samples, not exhaustive proofs; the exact repros
  cited above were rerun deterministically and are reproducible. The
  sub-0.35 merged-class boundary and conservative refusal trade are
  documented tradeoffs rather than hardware-validated behavior.
- All generated `node_modules`, `dist`, `src-tauri/gen`, `__pycache__`,
  target dirs, `/tmp` probe crate/target and logs were removed; worktree
  clean apart from this report.
