# ZAC Studio — Phase 4 Independent Re-Review r12 (P4-28)

- **Branch / HEAD:** `feat/zac-studio-p4-review-r12` at `dc684df`
  (`fix(analysis): lower fractional absorbed scan floor to 0.001`); worktree
  clean at start and at report time apart from this report.
- **Review scope:** P4-27 remediation `dcf2549`
  (`fix(analysis): fail closed on fractional/edge absorbed hidden arrivals`)
  plus follow-up `dc684df` (from `06d9ad1`/`b31ba7d` on `dev`), reviewed
  independently against `docs/architecture/phase-4-review-r11.md` and the
  r10/r9/r8/r7/r6/r5/r4/r3/r2 findings. Worker remediation claims, task-board
  status and the remediation test suite were not treated as evidence. Wider
  Phase 4 scope was rechecked for scope/security drift.
- **Out of scope / not performed:** 4D hardware characterization; H1/H2/H3
  remain NOT_REQUESTED/unauthorized. No hardware, HID, USB, UART, audio
  capture/playback, `/dev/hidraw*`, device node, network install or live audio
  was used.
- **Reviewer:** independent QA/reviewer; only
  `docs/architecture/phase-4-review-r12.md` was written.
- **Environment:** offline Linux host, `CARGO_TARGET_DIR=/tmp/zac-studio-target`,
  frontend gate from the offline npm cache. Independent temporary `/tmp`
  release probe crate with a path dependency on `crates/zac009-analysis`, its
  own LCG Gaussian/uniform generators matching the repository convention for
  cited seeds plus an independent splitmix64 Box-Muller/uniform generator,
  delta/sinc atoms, sampled Gaussian pulses, fractionally delayed chirps,
  measurement blocks, repeated inputs, and helpers enforcing safety-flag,
  refusal-clamping, finite-PSLR and accepted-PSLR honesty checks. All probe
  crates, targets, repo-generated `node_modules`/`dist`/`src-tauri/gen`,
  `__pycache__` and logs were removed.
- **Date:** 2026-12-29.

## Verdict: **CHANGES REQUIRED** — Phase 4 offline exit gate not accepted

No **Blocker** or **High** defect was found (no hardware/security path, no
fabricated ACK/readback/audio claim, proposal/refusal safety flags and
contracts unchanged). All reproduced gates pass: FE `npm ci --offline`,
18 files / 186 tests, axe 2/2, build; Studio fmt/clippy/96 Rust tests; root
offline CI fixtures 73/6/26, Python 308 skipped=7, Rust fmt/clippy/workspace
341; `git diff --check` clean.

The **r11 R1 fix is verified for the cited edge geometry**: all ten exact r11
repros and interior `p=25.5/45.5/49.5` cases refuse `AmbiguousPeak` clamped at
`5.999999999`; an independent 5,400-case edge breadth sweep (2 × 2,700) has
**0 proposals/0 above-gate accepts on both signs** (5,242 clamped, 158 honest
below-gate refusals, no `NonFiniteResult`). However two **Medium-severity,
blocking** residual defects remain in the new geometry detection and clean-fit
skip:

1. **R1 (Medium, blocking) — fractional-primary absorption can move the fitted
   delay within `0.02` samples of an integer, disabling the extended
   `needs_fractional_absorbed_scan` low-floor scan, so true separation
   0.10–0.11 delta and smooth secondaries are conclusively accepted above the
   6 dB gate with PSLR overstatement.** Exact len100 repro: delta reference
   `delta[50]=1.0`, speaker `sinc(n−9.96) + 0.6·sinc(n−10.06) +
   Gaussian(seed=1, σ=3e-4)` fits a single tap at delay
   `40.00255` (fractional distance `0.00255 ≤ 0.02`; delta center
   `9.99745` is interior, `> 5` from both edges), so
   `needs_fractional_absorbed_scan` returns false. The regular 0.10-from-fitted
   scan skips the absorbed secondary at offset `0.06255`; its bound is
   `0.369888 < gate 0.501187`, and the single branch accepts conclusively at
   **PSLR `8.6386` dB vs true `4.4370` dB (+4.2016 dB)**. The mirror geometry
   (`p=10.04`, secondary left at `9.94`) also fails, and smooth fractional
   interior geometry fails too.
2. **R2 (Medium, blocking) — the `2e-5` clean-fit residual skip bypasses the
   hidden bound for small measurable additive noise on covered fractional
   geometry**, accepting true separation 0.004–0.02 above gate with
   +104–109 dB PSLR overstatement. Exact len32 smooth repro (Gaussian pulse
   `σ_p=2`, reference center 16, speaker `primary=9.5` + `0.51` at `9.51`,
   true separation 0.01, uniform speaker noise amplitude `1e-5`, seed 1):
   fitted delay `6.4966` is fractional (`frac .4966 > .02`, so fractional
   geometry is recognized), hidden offset `≈0.0066 > 0.001`, yet
   `residual_rms=1.842e-6 ≤ 2e-5·y_rms=3.536e-6` makes
   `clean_model_fit=true` and skips the hidden bound. Result: conclusive
   **PROPOSAL PSLR `114.5947` dB vs true `5.8486` dB (+108.746 dB)**.
   Gaussian noise `σ=1e-5` gives `110.3141` dB; reference-only uniform
   `1e-5` gives `111.8797` dB; separation 0.004 gives `114.1881` dB; length 64
   gives `113.0058` dB. This is outside the documented within-`0.001`-of-fitted
   irreducible exception and contradicts the README claim that measurable
   additive noise remains inside the bound.

Residual **Low** notes are listed below.

## R1 (Medium, blocking) — geometry detection blind spot at fit-near-integer fractional primaries, true sep 0.10–0.11 accepted above gate

- **Locations:**
  `crates/zac009-analysis/src/auto_ta/acoustic.rs`:
  `HIDDEN_FRACTIONAL_GEOMETRY_FRACTION = 0.02` `:171`,
  `HIDDEN_EDGE_TRUNCATION_MARGIN = 5.0` `:174`,
  `HIDDEN_TRUNCATED_ATOM_ENERGY_FRACTION = 0.995` `:176`,
  `needs_fractional_absorbed_scan` `:3837-3872` (fitted-delay fractional check
  `:3849-3851`, delta center/edge check `:3853-3858`, smooth energy check
  `:3861-3868`), hidden-bound invocation/floor selection `:4210-4230`,
  `HIDDEN_FRACTIONAL_MIN_SEPARATION = 0.001` `:167`,
  `HIDDEN_FRACTIONAL_SCAN_OFFSETS` `:144-148`, single-branch gate around
  `:4840-4900`. README claims contradicted:
  `crates/zac009-analysis/README.md:599-635` (fractional/edge-truncated fitted
  geometry criterion and "covering true separations from ~0.01 upward", and
  "noisy delta/smooth offset 0.10-0.35 cases are expected to refuse"), plus
  `:649-660` and `:696-702`.
- **Exact deterministic repros (default `AutoTaConfig`, 48 kHz, len 100,
  reference delta at index 50, LCG/Box-Muller Gaussian seed 1 unless noted):**
  - **Delta, primary 9.96, sep 0.10, A=0.6, σ=3e-4, speaker-only:**
    `sinc(n−9.96)+0.6*sinc(n−10.06)+Gaussian(seed=1,σ=3e-4)`.
    True PSLR `4.4370` dB (above gate; must refuse). Actual **PROPOSAL**
    `conclusive=true`, `pslr=8.6386`, lag reported `40.0`, **over `+4.2016`
    dB**; proposal-only flags true/false as expected. Fit delay
    `40.00255`, frac `0.00255`; hidden lag `39.94`, fitted offset `0.06255`;
    `needs_fractional_absorbed_scan=false`; regular 0.10 probe bound
    `0.369888`.
  - **Delta, primary 9.96, sep 0.10, A=0.51, σ=3e-4:** true `5.8486`;
    actual **PROPOSAL** `pslr=9.0294`, **over `+3.1808` dB**.
  - **Delta, primary 9.96, sep 0.105, A=0.6, σ=3e-4:** actual **PROPOSAL**
    `pslr=7.5422` vs `4.4370` (**+3.1052 dB**).
  - **Delta, primary 9.96, sep 0.11, A=0.6, σ=3e-4:** actual **PROPOSAL**
    `pslr=6.3940` vs `4.4370` (**+1.9570 dB**).
  - **Mirror geometry, secondary left:** `sinc(n−10.04)+0.6*sinc(n−9.94)
    +Gaussian(seed=1,σ=3e-4)`, true sep 0.10: **PROPOSAL** `pslr=8.5959` vs
    `4.4370` (**+4.1589 dB**); A=0.51 gives `9.0209` vs `5.8486`
    (**+3.1723 dB**).
  - **Below-gate honesty failure:** A=0.4, sep 0.10, σ=3e-4 gives
    **PROPOSAL** `pslr=9.8120` vs true `7.9588` (**over `+1.8532` dB** at
    `sep >= 0.10`, outside the `+0.2` dB tolerance).
  - **Smooth fractional geometry:** len100, `σ_p=1.5`, reference center 50,
    speaker `Gaussian(30.97)+0.51·Gaussian(31.07)` (true sep 0.10,
    lag 19.03, fitted delay `18.9962`, frac `0.0038 ≤ 0.02`), Gaussian seed 1
    `σ=1e-5`: **PROPOSAL** `pslr=9.3558` vs `5.8486` (**+3.5072 dB**);
    `σ=3e-5` gives `6.8582` (**+1.0096 dB**). (`σ=1e-4` refuses, showing the
    signal/noise-regime dependence.)
- **Breadth (independent deterministic sweeps):**
  - Delta len100 around interior n=10, `p=9.94..9.99` step 0.005; A=0.6,
    sep 0.10, Gaussian seed 1: **8/11 above-gate conclusive accepts** at each
    of `σ=2.5e-4, 3e-4, 3.5e-4, 4e-4, 7e-4` (max overstatement `+4.397` dB);
    `σ=1e-4, 1.5e-4, 2e-4, 5e-4, 1e-3` had 0 accepts in that grid (behavior
    is non-monotone because the second-tap extraction threshold varies).
    A=0.51 similarly accepted 8/11 at `σ=3e-4`.
  - Noise kind/seed breadth at `p=9.94..9.99`, A=0.6, sep 0.10, `σ=3e-4`:
    Gaussian seeds 1/2/3/7 accepted 8/8/4/6 of 11; uniform seeds 1/2/3/7
    accepted 0/6/0/0; splitmix seeds 1/2/3/7 accepted 2/1/8/1; max
    overstatements up to `+4.375` dB. Not a seed-specific artifact.
  - Separation breadth `p=9.94..9.99`, A=0.6, `σ=3e-4`: seps 0.10, 0.105,
    0.11 accepted 8/11 each (max over `+4.202/+3.105/+2.072` dB); 0.115,
    0.12, 0.125, 0.13, 0.15 had 0 accepts. A=0.51 same pattern up to 0.11.
  - Interior position breadth: grids near n=6, 10, 50, 75, 93 each produced
    8/13 above-gate accepts at `σ=3e-4` seed 1 for both A=0.51 and A=0.6;
    n=25/n=26 cases (`p=25.98`, `p=9.96`) also accepted across seps 0.10/0.11
    (e.g., `p=25.98` A=0.6 → `6.6510` vs `4.4370`, +2.214 dB).
  - Both positive-sign secondary sides (right/left) fail; negative-sign
    amplitude (`sign=-1`) refused in the 25-case grids for both sides (the
    anti-phase fit shift is larger and triggers the fractional/edge path).
  - The r11 edge breadth (primaries 0..3) had 0 accepts; the gap is specifically
    interior fractional primaries whose absorption-shifted fit crosses near an
    integer, which the r11 Cartesian matrix (edge primaries only) did not
    cover.
- **Root cause:** `needs_fractional_absorbed_scan` classifies "fractional
  geometry" only from each **fitted** delay's distance to an integer
  (`> 0.02`), plus delta atom edge margin and smooth atom energy. A fractional
  true primary near an integer (e.g., 9.96) with a positive absorbed secondary
  has its fitted delay shifted toward the secondary by ~0.034–0.037 samples to
  `40.0025`, so the fitted fractional distance is only `0.0025 ≤ 0.02`; the
  delta center `9.997` is interior (`> 5` from both edges) and smooth energy is
  full. The low-floor fractional scan is therefore disabled and the regular
  0.10-from-fitted floor skips the secondary at `0.063`; the regular 0.10
  probe returns a conservatively small-but-below-gate ratio (`0.37`), and the
  single branch accepts. The bound/scan itself works if enabled; detection is
  the failure.
- **Minimal fix:**
  1. Do not key fractional geometry solely on the post-fit delay fractional
     distance `> 0.02`. Detect absorption-shifted near-integer geometry from
     evidence not erased by the fit, e.g. the pre-fit/raw correlation peak
     fractional lag or initial candidate delay, and/or a nonzero absorbed
     residual/primary-inflation signature above the noise floor, and enable the
     extended `0.001`-floor scan (or fail closed) for those fits. Preserve the
     clean/noiseless skip and clean/noiseless fractional/integer goldens, and
     keep clean/low-noise far-multi controls non-vacuous.
  2. Add regressions at interior positions with true fractional primaries near
     integers (e.g., delta/smooth len100 `p=9.94..10.06`, `p=25.94..26.06`,
     both secondary sides, seps `0.10/0.105/0.11`, amplitudes `0.4/0.51/0.6`,
     sigma including `2.5e-4–4e-4` and `7e-4` delta and `1e-5–3e-5` smooth,
     seeds/kind matrix) asserting **0 above-gate conclusive proposals** and
     **0 accepted PSLR overstatement `> +0.2` dB at true sep `>= 0.10`**.
  3. Update the README geometry criterion/claims (`:599-660`) to state the
     actual fitted-vs-true detection condition and that fit-near-integer
     fractional absorption is also covered; do not claim fitted fractional
     distance alone defines the covered class.

## R2 (Medium, blocking) — `HIDDEN_CLEAN_RESIDUAL_RELATIVE_LIMIT` clean skip masks measurable additive noise on covered fractional geometry

- **Locations:**
  `crates/zac009-analysis/src/auto_ta/acoustic.rs`:
  `HIDDEN_CLEAN_RESIDUAL_RELATIVE_LIMIT = 2.0e-5` `:223`,
  `reference_noise_free` `:4175-4177` (smooth model is always "reference
  noise free"), `clean_model_fit` `:4177-4180`, hidden-bound skip
  `:4210-4213`, hidden-bound call `:4219-4230`. README claims:
  `crates/zac009-analysis/README.md:503-511` ("physical additive noise (tested
  from sigma `1e-4`, about `1e-3` relative residual) remains inside the
  bound"; zero-noise/2e-5 residual skip), and `:599-635` (covered
  fractional/edge scan down to 0.001, uncovered only below applicable
  fitted-offset floor / within ~0.001 of fitted delay).
- **Exact deterministic repros (default `AutoTaConfig`, 48 kHz, len 32,
  Gaussian pulse `σ_p=2`, reference center 16, speaker primary `9.5` +
  `0.51` at `primary+sep`, LCG noise seed 1; true lag 6.5; true PSLR
  `5.8486` dB):**
  - **sep 0.01, uniform speaker noise amplitude `1e-5`:** fitted delay
    `6.496619` (`frac .4966 > .02`, fractional scan would be enabled), hidden
    secondary lag `6.49` offset `0.006619 > 0.001`, `residual_rms=1.842e-6`,
    `y_rms=0.1768`, threshold `3.536e-6` → `clean_model_fit=true`. Actual
    **PROPOSAL** `conclusive=true`, `pslr=114.5947`, lag reported `6.5`,
    **over `+108.746` dB**.
  - **sep 0.01, Gaussian speaker noise `σ=1e-5`:** **PROPOSAL**
    `pslr=110.3141` (**+104.466 dB**).
  - **sep 0.004, uniform `1e-5`:** **PROPOSAL** `pslr=114.1881`
    (**+108.340 dB**), fitted offset `≈0.00265 > 0.001`.
  - **sep 0.02, uniform `1e-5`:** **PROPOSAL** `pslr=113.6887`
    (**+107.840 dB**).
  - **Reference-only uniform noise `1e-5`, speaker noiseless (sep 0.004):**
    `reference_noise_free` is true for smooth model; **PROPOSAL**
    `pslr=111.8797` (**+106.031 dB**). Both-channel uniform `1e-5` gives
    `108.2712` dB.
  - **len 64, same geometry (`ref center 32`, primary 19.5, sep 0.004,
    uniform `1e-5`):** **PROPOSAL** `pslr=113.0058` (**+107.157 dB**).
  - **Delta len32 edge variant in the low-floor sweep:** len32 delta ref at
    16, `p=0.5`, sep 0.002, A=0.6, uniform speaker noise amplitude `1e-5`
    seed1 → fitted delay `15.49925` (secondary lag `15.498`, fitted offset
    `0.00125 > 0.001`; fractional scan enabled), `residual_rms=3.481e-6`,
    `y_rms=0.1768`, threshold `3.536e-6` → `clean_model_fit=true`;
    **PROPOSAL** `pslr=108.6016` vs `4.4370` (**+104.165 dB**).
  - **Delta tiny-noise variant:** len100 delta ref, `p=0.5`, sep 0.004,
    A=0.51, Gaussian seed1 `σ=1e-6` → **PROPOSAL** `pslr=121.0661` vs
    `5.8486` (+115.218 dB), fitted offset `≈0.0175` vs secondary lag;
    becomes refusal at `σ=1e-5` (outside the smooth-noise scale but shows the
    same skip).
- **Root cause:** `clean_model_fit` treats any fit with
  `residual_rms <= 2e-5 * y_rms` as clean/noiseless and skips the hidden bound.
  For smooth pulses with wider normalized energy (`norm` larger) and small
  uniform/Gaussian noise `1e-5`, the total residual is dominated by numerical
  model mismatch/absorption and stays below `2e-5` relative while nonzero
  measurable noise is present (trace SNR finite, outside floor nonzero). The
  smooth branch never requires zero reference noise (`reference_noise_free`
  true whenever `model.delta.is_none()`), so reference-only `1e-5` noise is
  also masked. The threshold was motivated by deterministic clean dense
  reference mismatch (`~1e-5` relative) and is tested in the repo only at
  `sigma >= 1e-4`; it misclassifies small physical noise as clean and skips
  the entire fractional hidden bound. With the hidden bound active these
  covered fractional cases would clamp/refuse (e.g., `σ=1e-4` / sep 0.03
  refused in the same harness).
- **Minimal fix:**
  1. Gate the clean-fit skip on an actual noiseless/zero additive-noise
     classification rather than total residual alone: e.g., require zero/
     absent measured noise floor and zero L2 noise-energy fraction for both
     speaker and reference (extending the existing conditioned-delta
     `noise_energy_fraction_ref <= 0` requirement to the speaker and smooth
     reference), or subtract/limit only the known deterministic model mismatch
     while treating any measurable outside-window noise/SNR as noisy. Preserve
     exact clean/noiseless integer/fractional goldens (clean dense smooth
     mismatch) and non-vacuous low-noise far-multi controls.
  2. Add regressions for smooth/delta fractional geometry with additive noise
     from `1e-5` upward (uniform/Gaussian, speaker-only/reference-only/both),
     seps `0.004–0.02`, `len 32/64/100`, asserting no above-gate conclusive
     proposals and no accepted PSLR overstatement outside the documented
     sub-0.001 fitted-offset class; keep clean goldens and low-noise far
     controls accepted.
  3. Update the README clean-skip wording (`:503-511`, `:599-635`) to state the
     actual noiseless criterion and tested noise range; remove any implication
     that any measurable additive noise is always inside the bound.

## r11 R1 closure / low-floor scan / invariants independently verified

- **r11 exact repros and edge sweep:** all 10 r11 exact cases (including the
  independent-seed A=0.4 case) and interior `p=25.5/45.5/49.5` cases refuse
  `AmbiguousPeak` clamped at `5.999999999`; safety flags false. Independent
  edge breadth (len100 primaries 0/0.5/1/1.5/2/3, seps 0.10/0.105/0.11/0.12/
  0.15, amps 0.4/0.51/0.6, sigmas 1e-4/1e-3/6e-3, seeds 1–10, both signs):
  **5,400 runs, 0 proposals, 0 above-gate accepts, 5,242 clamped, 158 honest
  below-gate refusals, 0 NonFiniteResult** (sign `+` 0/2,700, sign `-`
  0/2,700), matching the r11 closure claim for edge geometry.
- **Low-floor delta matrix (independent, 7,848 runs):** lengths 32/64/100/256
  (plus edge positions 0.5/1.5/45.5/98.5/25), true seps `0.0005..0.10`,
  amplitudes `0.3/0.4/0.51/0.6`, sigma `1e-5..1e-2`, Gaussian/uniform, both
  signs, speaker/reference/both noise. Above-gate accepts by sep:
  `{0.0005:77, 0.001:77, 0.002:13, 0.005:12, 0.01:12, 0.02:12, 0.05:3}`;
  `sep=0.10` had **0** above-gate accepts and 0 overstatement errors. The
  `.0005/.001` accepts are the documented sub-0.001 fitted-offset irreducible
  boundary (e.g., reference-only noise at `p=0.5/1.5` leaves hidden offset
  ~`0.0003–0.0007` from fitted delay, reference noise conditioned to clean
  delta); the `.002–.05` counts are documented sub-0.10 interior-integer
  `p=25` merged-class accepts (`pslr` up to ~`38–54 dB` vs true 5.85/4.44)
  except one **len32 edge `p=0.5` sep 0.002 uniform `1e-5` clean-skip accept**
  (R2 above). Covered edge/fractional positions (0.5/1.5/45.5/98.5) otherwise
  refused or clamped. Note: the true-sep 0.10–0.11 failures in R1 are interior
  fractional primaries fit-near-integer geometry that this matrix's positions
  did not include.
- **Clean/low-noise controls:** clean delta integer single (legacy lag ~5,
  finite PSLR), clean fractional delta, clean smooth single and fractional,
  clean far multi delta (A=0.4, PSLR 7.9588 exact), and low-noise far multi
  controls (A=0.4 σ1e-4/1e-5, A=0.2, A=0.1, seeds 1–3) accepted **12/12
  honest** (max overstatement ≤+0.2 dB, no missing PSLR); controls remain
  non-vacuous.
- **Residual/non-finite invariants:** static review confirms both branches
  fail closed (`!structural_ratio.is_finite()`, `!combined_ratio.is_finite()`,
  `!conservative_ratio.is_finite()`, `!fitted_single_ratio.is_finite()`,
  `hidden_tap_bound`, missing-PSLR guard) and direct unit assertions for
  `residual_coherent_ratio_bound(NaN/±inf)` returning `INFINITY` pass in the
  workspace suite (`acoustic.rs:5822-5831`). Across all sweeps no proposal had
  missing/non-finite PSLR or PSLR `< 6.0`, no refusal had PSLR `>= 6.0`, and
  no `NonFiniteResult` leaked; refusal clamping stayed at `5.999999999`.
  Safety flags (`proposal_only`, `requires_user_review`, `auto_apply=false`,
  hardware/DSP false; refusal `proposal_created=false`,
  `hardware_write_attempted=false`, `auto_apply=false`) held. Extreme inputs
  (zero traces, constant `1e308`, huge delta, alternating signs, subnormal
  `1e-300`, NaN/Inf samples, NaN declared SNR, repeated noisy channels)
  returned typed safe proposals/refusals with no panic and no unsafe flags.
- **Prior matrices:** independent reproductions of r10 F1–F6 and 324-case
  matrix gave 8/8 clamped exacts, **324 runs: 0 proposals, 312 clamped, 12
  honest**; additional r10 matrices **192/192 clamped, 144/144 clamped, 108
  runs 0 accepted / 0 overstatement, 256 edge-scan runs 0 hidden accepts
  (192 hidden/64 pure, 139 ambiguous-clamped total), 54/54 speaker-only
  refused**. r9 R1 exact smooth/delta and hidden/far controls refused clamped;
  r9 R2 exact 0 above-gate proposals, 200-case measurement matrix (80 above)
  0 above-gate accepts and 0 overstatement >0.2 dB, clean measurement single
  (lag 4.996) and clean below-gate measurement (7.9588) accepted, clean sep
  0.35 refused; r9 R3 wide exacts/edge refused clamped, 24 delta sub-0.35
  offsets 0 accepted clamped, clean merged delta accepted (PSLR 52.8 dB),
  clean sep 0.35 refused honestly. Repository r2–r11 suites all passed in the
  workspace gate (341 tests), including r11's 8 new tests (exact repros,
  300-case edge matrix, 1,920-case edge Cartesian matrix, 160 noise variants,
  clean/low-noise controls) — these suites do not cover the R1/R2 geometries
  above.

## Gates reproduced independently

| Gate | Command | Result |
|---|---|---|
| Frontend install | `cd apps/studio && npm ci --offline` | exit 0; 150 packages, 0 vulnerabilities |
| Frontend tests | `npm test -- --run` + `npx vitest run src/test/accessibility.test.tsx` | **18 files / 186 tests passed**; axe **2/2 passed** |
| Frontend build | `npm run build` | exit 0; 66 modules, Vite build succeeded, chunk-size warning only (`dist` removed) |
| Studio Rust format | `cd apps/studio/src-tauri && cargo fmt --all -- --check` | exit 0 |
| Studio Rust clippy | `CARGO_TARGET_DIR=/tmp/zac-studio-target cargo clippy --all-targets --offline -- -D warnings` | exit 0 |
| Studio Rust tests | `CARGO_TARGET_DIR=/tmp/zac-studio-target cargo test --offline` | **96 passed**, 0 failed |
| Root offline CI | `PYTHON_BIN=python3 CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/tmp/zac-studio-target ./scripts/ci.sh` | exit 0; fixtures **73 fixtures, 6 metadata, 26 protocol entries**; Python **308 tests, OK (skipped=7)**; Rust fmt/clippy clean; workspace **341 passed**, 0 failed |
| Diff whitespace | `git diff --check` | exit 0 |
| Independent probe harness | temporary `/tmp` release crate (removed) | r11 R1 edge scope closed; r10/r9/r11 matrices and controls reproduced; R1/R2 false accepts reproduced deterministically and in sweeps |

## Scope, security, packaging, 4D

- **Changed files in remediation window `dcf2549`/`dc684df` (+ task-board
  `8fb2dd5`):** `crates/zac009-analysis/README.md`,
  `crates/zac009-analysis/src/auto_ta/acoustic.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r11_remediation.rs` (new, 794
  lines / 8 tests), `docs/architecture/task-board.md`. No changes to
  `apps/studio/src/**`, `apps/studio/src-tauri/**`, contracts/JSON/CSV goldens,
  screenshots, `package.json`/lock, Cargo files/lock, Tauri config/
  capabilities, `python-zac009/**` or `fixtures/**`.
- **No dependency/config/security drift:** no new dependencies, lockfiles,
  plugins, capabilities or permissions; proposal/refusal safety flags
  unchanged; no apply/stage/write action added; contract/golden tests pass.
  Static scan of added analysis source/tests finds no `std::fs`, `std::net`,
  `std::process`/`Command`, `File::open`, `/dev/`, hidraw/hidapi/cpal/alsa,
  socket, audio/playback/capture, `unsafe`, FFI or hardware access.
- **Screenshots/docs:** 54 UI PNG files under `apps/studio/screenshots/`
  unchanged (plus existing `src-tauri/icons/icon.png`); no UI change in this
  window. Packaging notes in `apps/studio/README.md` remain honest: Linux
  debug `.deb` documented; Windows/macOS/signed/release untested/unconfigured.
- **4D:** not performed and not authorized; H1/H2/H3 remain NOT_REQUESTED.
  No ACK, RAM readback, measured audio effect or verified EEPROM persistence
  equivalence is claimed.

## Residual Low notes (non-blocking, precise)

- **L1 — README noise-range wording vs clean-skip threshold.**
  `README.md:503-511` states physical additive noise is tested from `sigma
  1e-4`; independent probes show `sigma 1e-5` smooth/uniform and tiny delta
  noise fall below the `2e-5` relative residual threshold and are classified
  clean (R2 above). Update together with R2 to describe the actual noiseless
  gate rather than only the tested sigma range.
- **L2 — defensive non-finite branch in `residual_coherent_ratio_bound`
  (`acoustic.rs:4255-4276`).** Non-finite inputs now return `INFINITY`
  (fail-closed) and direct unit assertions pass; unreachable through public
  callers because primary finiteness is pre-checked and candidate scoring
  rejects non-finite coefficients. No behavioral defect reachable; optional
  documentation note only.
- **L3 — legacy clean/noiseless diagnostic fields.** Clean noiseless single
  delta proposals still carry documented legacy roundoff-level fields
  (`peak_to_sidelobe_ratio_db` ~`319` dB for len100, legacy second-lag
  diagnostic) matching README legacy note and contract/golden tests; legacy
  `None` omission remains permitted only for the exact all-noiseless
  single-arrival contract.
- **L4 — README `0/20` sweep statement.** The updated wording correctly scopes
  the `0/20` observation to the cited sweep/geometry and notes other seeds
  accept below 0.10 (e.g., delta len64 p=27 sep 0.09) as the documented sub-0.10
  merged class; independent low-floor probes confirm sub-0.10 accepts remain
  possible (e.g., interior integer p=25 sep 0.002–0.02 with +22–24 dB
  overstatement), matching the documented Low merged-class note. No change
  required beyond R1/R2 README corrections.

## Roadmap Phase 4 scope / exit

- **4A analysis foundation:** delivered/verified; no regression.
- **4B Auto EQ:** M1/M2/L2/L6 closure retained; no regression.
- **4C Auto Time Alignment:** r10 non-finite fail-open fixed and verified;
  r11 R1 edge/fractional repros and 5,400-run edge breadth now pass; but
  **R1 (fit-near-integer fractional-primary detection blind spot, true sep
  0.10–0.11 above-gate accepts)** and **R2 (clean-skip masking measurable
  small additive noise on covered fractional geometry)** remain Medium
  blocking. Prior r2–r10 suites, clean/golden/contract controls pass.
- **4D hardware characterization:** not performed/authorized; any future real
  measurement/write requires explicit owner authorization with scope, hardware
  gate/baseline, reversible A/B/A tests, write/restore confirmation, operator
  measurements and a separately approved live audio capture adapter.
- **Exit gate P4 offline:** **CHANGES REQUIRED** until R1 (extend geometry
  detection / fail-closed fit-near-integer fractional absorption so true
  separation >=0.10 edge/interior secondaries cannot be conclusively accepted
  above gate or overstate PSLR, add regressions, update README) and R2 (gate
  clean-fit skip on real noiselessness / exclude measurable `1e-5` additive
  noise on covered fractional geometry, preserve clean goldens and low-noise
  controls, update README) are fixed. No Blocker/High found; all reproduced
  gates pass.

## Residual verification limitations

- Independent probes are synthetic (deltas, sinc atoms, sampled Gaussian
  pulses, analytically delayed chirps, measurement blocks, deterministic
  LCG/splitmix uniform and Gaussian noise); they are not hardware or real
  acoustic captures, and 4D/live audio remains intentionally absent.
- Sweeps are stratified samples, not exhaustive proofs; exact cited R1/R2
  repros are deterministic and reproducible.
- All generated probe crates/targets, repo `node_modules`, `dist`,
  `src-tauri/gen`, `__pycache__` and logs were removed; worktree clean apart
  from this report.
