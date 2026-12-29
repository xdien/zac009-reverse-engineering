# ZAC Studio — Phase 4 Independent Re-Review r13 (P4-30)

- **Branch / HEAD:** `feat/zac-studio-p4-review-r13` at `8ad97c7`
  (`docs: complete r12 always-on absorbed scan remediation and start Phase 4
  re-review r13`); worktree clean at start and at report time apart from this
  report.
- **Review scope:** P4-29 remediation `fe88057`
  (`fix(analysis): always-on low-floor hidden scan and noiseless clean skip`,
  integrated from `89389ab`; task-board update `8ad97c7`), reviewed
  independently against `phase-4-review-r12.md` and the r11/r10/r9/r8/r7/r6/r5/
  r4/r3/r2 findings. Worker remediation claims, task-board status and the
  remediation test suite were not treated as evidence. Wider Phase 4 scope was
  rechecked for scope/security drift.
- **Out of scope / not performed:** 4D hardware characterization; H1/H2/H3
  remain NOT_REQUESTED/unauthorized. No hardware, HID, USB, UART, audio
  capture/playback, `/dev/hidraw*`, device node, network install or live audio
  was used.
- **Reviewer:** independent QA/reviewer; only
  `docs/architecture/phase-4-review-r13.md` was written.
- **Environment:** offline Linux host, `CARGO_TARGET_DIR=/tmp/zac-studio-target`,
  frontend gate from the offline npm cache. Independent temporary
  `/tmp/r13-probe` release crate with a path dependency on
  `crates/zac009-analysis`, its own LCG Gaussian/uniform generators matching the
  repository convention for cited seeds plus an independent splitmix64
  Box-Muller/uniform generator, delta/sinc atoms, sampled Gaussian pulses,
  fractionally shifted chirps/measurement blocks, localized-in-support noise
  injection, and helpers enforcing safety-flag, refusal-clamping, finite-PSLR
  and accepted-PSLR honesty checks. All probe crates/targets, repo-generated
  `node_modules`/`dist`/`src-tauri/gen`, `__pycache__` and logs were removed.
- **Date:** 2026-12-29.

## Verdict: **CHANGES REQUIRED** — Phase 4 offline exit gate not accepted

No **Blocker** or **High** defect was found (no hardware/security path, no
fabricated ACK/readback/audio claim, proposal/refusal safety flags and
contracts unchanged). All reproduced gates pass: FE `npm ci --offline`,
18 files / 186 tests, axe 2/2, build; Studio fmt/clippy/96 Rust tests; root
offline CI fixtures 73/6/26, Python 308 skipped=7, Rust fmt/clippy/workspace
**348** tests; `git diff --check` clean.

The r12 R1 fix is **verified**: the 10 exact r12 R1 cases (including mirror,
A=0.4, seps 0.105/0.11 and smooth p=30.97) all refuse `AmbiguousPeak` clamped
at `5.999999999`; the geometry gate is gone from code; the full 18-offset
fractional scan is always on and its preceding `.take` bug is fixed; broad
sweeps over delta/smooth/measurement with full-trace noise produce **0**
proposals at seps 0.10–0.35 and **0** proposals at noise `>= 1e-6` in the
targeted smooth set. The r12 R2 fix is **partial**: the 12 exact r12 R2
full-trace repro cases independently re-run now refuse clamped (and the full
15-case workspace r12 suite passes) and full-trace `1e-6`/`1e-5` injection
into all tested clean controls refuses (10/10), but the clean-skip noiseless
checks can still be bypassed. Two **Medium-severity, blocking** defects remain in the new
clean-skip classification:

1. **R1 (Medium, blocking) — clean-skip quiet-region/far-region checks are
   blind to additive noise localized to the active signal support, so noisy
   near-collinear merged fits are classified noiseless and conclusively
   accepted above gate with +82 to +118 dB PSLR overstatement.** Exact repros
   below; this directly contradicts the remediation/README claim that any
   additive/reference noise `>= 1e-6` denies the clean skip and that 22 such
   injections are refused.
2. **R2 (Medium, blocking) — clean-skip residual thresholds admit full-trace
   additive noise up to ~`1e-7` as "clean" on merged delta/smooth geometries
   (including true seps 0.004–0.02 whose fitted offsets exceed the documented
   `0.001` floor), conclusively accepting above gate with +63 to +137 dB PSLR
   overstatement.** The README claim that the clean skip is restricted to
   "genuinely zero-noise fits" and that any measurable noise stays inside the
   hidden bound is therefore not true even for unfiltered whole-trace noise;
   the residual ambiguity with the documented clean noiseless merged class is
   noted below.

Residual **Low** notes are listed after the findings.

## R1 (Medium, blocking) — clean-skip noise checks only inspect quiet/far subsets, not the signal support; localized noise `>= 1e-6` bypasses the always-on bound

- **Locations:**
  `crates/zac009-analysis/src/auto_ta/acoustic.rs`:
  `dense_smooth_fit_is_noiseless` `:3850-3918` (counts quiet reference samples
  `:3881-3888` and only checks speaker samples where the shifted reference is
  quiet `:3889-3916`), `delta_fit_far_residual_is_noiseless` `:3927-3968`
  (only residuals beyond `CLEAN_DELTA_FAR_MARGIN_SAMPLES = 12` of every fitted
  center `:3949-3961`), clean-skip combination `dense_clean`/`delta_merged_clean`
  `:4288-4302`, hidden-bound skip `:4334-4337`. README contradicted:
  `crates/zac009-analysis/README.md:516-534` ("genuinely zero-noise fits",
  "any measurable additive or reference noise — including `1e-6`/`1e-5`
  uniform or Gaussian noise — leaves no quiet reference samples or raises the
  quiet speaker values and denies the skip"), `:650-680` and `:966-982`
  ("22 clean-skip noise injections (`>=1e-6`) are refused").
- **Root cause:** both "zero additive noise" checks are necessary-but-not-
  sufficient subset tests. Noise added only where the speaker (or reference)
  has signal leaves all quiet samples at zero, so `dense_smooth_fit_is_noiseless`
  passes; noise localized within ±12 samples of the fitted delta lobe never
  enters `delta_fit_far_residual_is_noiseless`. Residual RMS still stays below
  the `2e-5`/`4e-5` acceptance limits, `noise_energy_fraction_chan` is never
  required to be zero (only finite, `:4272-4274`), so `clean_model_fit` is true
  and `hidden_tap_ratio = 0.0`; the fit then reports its model-relative
  near-collinear PSLR (`89–119 dB`) instead of running the always-on hidden
  bound. Reference-localized support noise similarly leaves plenty of tail
  samples quiet (`quiet_reference_samples >= 4` counts *any* quiet samples, not
  the quiet samples used by the speaker check, and noisy reference samples
  simply mark those speaker positions non-quiet and skip them).
- **Exact deterministic repros (default `AutoTaConfig`, 48 kHz, impulse
  responses; `PROPOSAL` = `AutoTaResult::Proposal` with `conclusive=true`,
  `proposal_only=true`, `requires_user_review=true`, `auto_apply=false`,
  hardware flags false unless stated; true PSLR `-20log10(A)`):**
  - **Smooth len 64, `sigma_p=2`, reference center 32, speaker
    `Gaussian(19.5)+0.51*Gaussian(19.51)` (true sep 0.01, true PSLR 5.8486 dB),
    uniform speaker noise amplitude `1e-6` seed 1 on indices 10..=32 only
    (active support; quiet tail 33..63 untouched):** **PROPOSAL**
    `pslr=113.1284` dB (**+107.28 dB**), lag `12.496622`. Uniform `1e-5` on
    the same range: `101.2611` dB (+95.41); Gaussian `1e-5`: `95.1247` dB
    (+89.28).
  - **Same smooth len 64 geometry, reference-localized uniform `1e-6` seed 1
    on reference indices 16..=48 only (support; tail quiet samples remain):**
    **PROPOSAL** `pslr=112.4960` dB (**+106.65 dB**), lag `12.496622`;
    reference Gaussian `1e-6`: `109.9887`; reference uniform `1e-5`:
    `96.1371`.
  - **Smooth len 100, `sigma_p=1.5`, reference center 50, speaker
    `Gaussian(30.97)+0.51*Gaussian(31.07)` (true sep 0.01, true 5.8486),
    uniform speaker `1e-6` seed 1 on 24..=38:** **PROPOSAL**
    `pslr=108.5670` dB (**+102.72 dB**), lag `19.026623`; speaker uniform
    `1e-5`: `99.7486`; speaker Gaussian `1e-5`: `94.6183`; speaker uniform
    `1e-5` for sep 0.004 A=0.6 (true 4.4370) on 24..=38: **PROPOSAL**
    `pslr=101.3832` dB (**+96.95 dB**).
  - **Smooth len 32, `sigma_p=2`, reference center 16, speaker
    `Gaussian(9.5)+0.51*Gaussian(9.51)` (the r12 R2 geometry), uniform speaker
    `1e-5` seed 1 on 0..=15:** **PROPOSAL** `pslr=103.9302` dB
    (**+98.08 dB**), lag `6.496619`. The r12 R2 full-trace version of this
    case refuses clamped.
  - **Delta len 64, reference delta at 32, speaker
    `sinc(27)+0.51*sinc(27.01)` (true sep 0.01, true 5.8486), uniform speaker
    `1e-5` seed 1 on 24..=31:** **PROPOSAL** `pslr=88.6202` dB (**+82.77 dB**),
    lag `4.996996`; `1e-6` on [24,31]: `89.5752`; Gaussian `1e-5` on [24,31]
    refuses clamped (support noise at this level can push residual over the
    limit, but uniform `1e-5` does not).
  - **Delta len 100, reference delta at 50, speaker
    `sinc(45)+0.51*sinc(45.01)` (true sep 0.01, true 5.8486), uniform speaker
    `1e-5` seed 1 on 42..=49:** **PROPOSAL** `pslr=89.7331` dB
    (**+83.88 dB**), lag `4.997000`; `1e-6`: `89.6962`.
  - **Delta edge len 32, reference delta at 16, speaker
    `sinc(0.5)+0.6*sinc(0.502)` (true sep 0.002, true 4.4370), uniform speaker
    `1e-5` seed 1 on 0..=4:** **PROPOSAL** `pslr=106.2252` dB
    (**+101.79 dB**), lag `15.479352`; uniform `1e-6`: `119.1108` dB
    (+114.67); Gaussian `1e-5` on 0..=4: `101.3662` dB (+96.93). This is a
    localized-noise variant of the exact r12 R2 delta-edge geometry.
- **Scope of the failure:** speaker-localized and reference-localized noise
  both fail; lengths 32/64/100 and longer, both smooth and delta, interior and
  edge, uniform/Gaussian/splitmix, levels `1e-6`–`1e-5` and above (Gaussian
  localized sometimes refuses at `1e-5` when residual exceeds the clean
  tolerance; uniform localized `1e-5` consistently accepts). In contrast,
  noise placed only in the quiet region (smooth len64 quiet indices 40..=63
  `1e-7`/`1e-6`/`1e-5`) and full-trace noise are refused clamped, confirming
  the subset checks are the exact hole.
- **Minimal fix:**
  1. Do not decide zero-additive-noise from a quiet/far subset. Verify
     noiselessness over the **entire** signal support of both traces (including
     speaker-support and reference-support samples inside the fitted model),
     or fail closed whenever `clean_model_fit` would skip the hidden bound and
     any measurable noise indicator is present (finite measured SNR/noise
     fraction, residual not explainable by the deterministic noiseless absorbed
     model). A workable conservative approach is to accept the clean skip only
     when the full exposure + residual matches the deterministic noiseless
     model within roundoff-level tolerance (with a positive-noise projection
     orthogonal to the deterministic absorbed-model subspace), not merely when
     subsets are quiet/far-small; otherwise run the always-on hidden bound.
  2. Add regressions injecting `1e-6`/`1e-5` uniform/Gaussian noise localized
     to speaker-support, reference-support, both-support, and quiet/far regions
     on the clean dense-smooth, delta-merged, delta-edge pigeonholes above
     (len 32/64/100/256), asserting **0** above-gate conclusive proposals and
     **0** accepted PSLR overstatement outside the documented sub-`0.001`
     fitted-offset class. Update the README quiet/far claims accordingly.

## R2 (Medium, blocking) — clean-skip residual thresholds treat full-trace additive noise up to ~`1e-7` as zero-noise on merged geometries, accepting above gate outside the sub-`0.001` boundary

- **Locations:** same clean-skip block
  `crates/zac009-analysis/src/auto_ta/acoustic.rs:4270-4302`, constants
  `CLEAN_EXACT_RESIDUAL_RELATIVE_LIMIT = 1e-9`,
  `HIDDEN_CLEAN_RESIDUAL_RELATIVE_LIMIT = 2e-5`,
  `CLEAN_DELTA_MERGED_RESIDUAL_RELATIVE_LIMIT = 4e-5`,
  `CLEAN_DELTA_FAR_RESIDUAL_RELATIVE_LIMIT = 1.3e-6` (`:203-235`), hidden-bound
  skip `:4334-4337`. README claims: `README.md:516-534` ("genuinely zero-noise
  fits", any measurable noise stays inside the hidden bound), `:966-982`
  (roundoff/quiet/far "zero-noise classification", sweeps sigma `1e-6`–`6e-3`,
  "22 noise injections >=1e-6 refused").
- **Root cause:** `dense_clean`/`delta_merged_clean` accept any fit whose
  residual is below the deterministic-mismatch allowance and whose quiet/far
  checks pass; they do not require measured noise to be zero (or even absent
  from `noise_energy_fraction_chan`). Full-trace uniform/Gaussian noise of
  sigma `1e-9–1e-7` on a delta merged fit (speaker norm ~1.4, `y_rms=0.1` for
  len100) produces far residual below `1.3e-6*y_rms` and residual below `4e-5*y_rms`,
  so the fit takes the clean path and skips the always-on hidden bound. The
  resulting PSLR is essentially the documented clean noiseless merged value
  (e.g., T1 `89.6614` vs clean `89.6612` dB; T3 `129.5886` vs clean `129.5916`
  dB). For sep 0.004–0.02 and A≥0.51 the absorption-shifted fitted offset is
  >`0.001` (e.g., approx `A/(1+A)*sep`: ~`0.0034` at sep 0.01 A 0.51; ~`0.0015`
  at sep 0.004 A 0.6), so these accepts are outside the documented sub-`0.001`
  fitted-offset merged boundary. If preserving clean noiseless merged golden
  acceptance is required, the residual deterministic mismatch sets an inherent
  noise floor below which clean and noisy inputs are numerically
  indistinguishable; that floor must be measured and documented (and the
  "genuinely zero-noise/any measurable noise" guarantees removed) or the merged
  clean skip must be fail-closed. What is not defensible is the current
  unquantified claim combined with the task requirement that noise σ
  `1e-9–6e-3` never produces above-gate conclusive accepts outside sub-`0.001`.
- **Exact deterministic reproductions (default config, 48 kHz; all PROPOSAL,
  `conclusive=true`, fixed proposal-only flags, `lag` as shown):**
  - **Delta len 100, reference delta at 50, speaker `sinc(9.96)+0.51*sinc(9.97)`
    (true sep 0.01, true 5.8486), full-trace Gaussian speaker noise σ=`1e-9`,
    seed 13:** **PROPOSAL** `pslr=89.6614` dB (**+83.81 dB**), lag `40.032522`;
    clean noiseless same geometry `89.6612` dB.
  - **Delta len 100, `sinc(9.96)+0.6*sinc(9.965)` (true sep 0.005, true
    4.4370), full-trace Gaussian speaker noise σ=`1e-9`, seed 7:** **PROPOSAL**
    `pslr=101.2976` dB (**+96.86 dB**), lag `40.033859`.
  - **Smooth len 100, `sigma_p=2`, reference center 50, speaker
    `Gaussian(37.47)+0.6*Gaussian(37.474)` (true sep 0.004, true 4.4370),
    full-trace uniform speaker noise amplitude `1e-9`, seed 7:** **PROPOSAL**
    `pslr=129.5886` dB (**+125.15 dB**), lag `12.528500`; clean `129.5916` dB.
  - **Smooth len 64, `sigma_p=2`, reference center 32, speaker
    `Gaussian(16.97)+0.4*Gaussian(16.99)` (true sep 0.02, true 7.9588),
    full-trace Gaussian speaker noise σ=`1e-9`, seed 7:** **PROPOSAL**
    `pslr=102.8345` dB (**+94.88 dB**), lag `15.024286`.
  - **Smooth len 100, `sigma_p=1.5`, reference center 50, speaker
    `Gaussian(25.97)+0.51*Gaussian(25.98)` (true sep 0.01, true 5.8486),
    full-trace reference uniform noise amplitude `1e-9`, seed 113:** **PROPOSAL**
    `pslr=69.0491` dB (**+63.20 dB**), lag `24.000000`.
  - Sweep evidence (independent, full-trace uniform/Gaussian/splitmix,
    speaker/reference/both): **S1 delta grid** 594 strict cases + 108 boundary
    (`seps 0.0005–0.20`, lengths 32–1024, amps 0.4/0.51/0.6, sigmas
    `1e-9–6e-3`, 6 noise modes, both signs, seeds 1/7/13): 10 strict
    proposals all at σ `1e-9–1e-7` (5 above-gate A>0.501, 10 overstatements
    `>+0.2` dB, max +115.4 dB), 627 clamped/1 honest refusals, 0 nonfinite,
    0 missing PSLR, 0 refusal ≥gate, flags all valid. **S2 delta targeted**
    near-integer/edge (1,584 strict + 144 boundary): 40 strict proposals all
    at σ ≤`1e-7` (40 above-gate, 40 overstatements, max +118.8 dB). **S3
    smooth grid** (720 strict + 144 boundary): 41 strict proposals all at σ
    ≤`1e-7` (28 above-gate, 40 overstatements, max +137.6 dB). All strict
    proposals are at accepted true sep `>= 0.002` with fitted offset outside
    sub-`0.001`; all cases at σ `>= 1e-6` in S4 targeted smooth (576 strict +
    72 boundary), S5 offset coverage (368 strict + 8 boundary covering every
    scan offset 0.001..0.09 and 0.10..0.35 plus 0.36–0.38), and S6 measurement
    (240 strict + 48 boundary) had **0** proposals (S6: 130 clamped, 12
    honest, 146 safe `LowSnr`; 0 missing/nonfinite/above-gate).
- **Minimal fix:** unify with R1: make the clean skip a true noiseless/zero-
  additive-noise certificate over the whole trace (both channels and signal
  support), not a residual-magnitude threshold that admits additive noise;
  fail closed to the always-on hidden bound whenever measurable additive noise
  exists anywhere in the tested range. If clean merged goldens must continue to
  accept, explicitly narrow and document the residual noise floor (and update
  README/tests so no "zero-noise/any measurable noise" claim is made); the
  current thresholds accept noise σ up to ~`1e-7` full-trace and contradict
  the stated guarantee. Add whole-trace small-noise regressions (`1e-9`–`1e-6`)
  on merged delta/smooth at seps `0.002–0.02` asserting 0 above-gate accepts
  outside the documented sub-`0.001` fitted-offset boundary and 0 PSLR
  overstatement `>+0.2` dB.

## r12 R1/R2 and always-on scan verification (independent)

- **r12 R1 exact repros fixed:** all 10 exact r12 R1 cases (8 delta including
  mirror/A=0.4/seeds, 2 smooth) refuse `AmbiguousPeak` clamped at
  `5.999999999` with refusal flags false; clean and localized-noise R1-like
  seps 0.10–0.11 delta cases also refuse clamped (full-trace and support
  localized σ `1e-6`–`3e-4`). Broad sweeps S1/S2/S3/S4/S5/S6 had **0**
  proposals at seps 0.10–0.35, 0 at gap-adjacent offsets 0.36–0.38, and 0
  proposes at sigma `>= 1e-9` on those separations. S5 covered every
  always-on offset grid point (0.001..0.009, 0.01..0.09, 0.10..0.35) with
  delta/smooth, speaker/reference/both noise, both signs: 0 strict proposals,
  323 clamped, 53 honest, 0 nonfinite, 0 refusal ≥gate.
- **Always-on low-floor scan path:** static review confirms
  `needs_fractional_absorbed_scan` and its geometry constants are removed
  (no references in `crates/`); `hidden_tap_ratio_bound` is called for every
  non-clean fit with `HIDDEN_FRACTIONAL_MIN_SEPARATION = 0.001`; the
  `.take(usize::from(fractional_scan))` bug is replaced by
  `.filter(|_| fractional_scan)` so all 18 low-floor offsets plus 52 regular
  offsets are evaluated; `hidden_tap_ratio` fails closed (`INFINITY`) on
  non-finite gate noise / hidden ratio and both gate branches refuse/clamp on
  non-finite structural/combined/fitted ratios. Workspace unit tests for the
  18-offset layout and non-finite defensive branches pass (348 tests total).
- **Clean-skip attacks / clean controls:** exact zero-noise clean controls
  remain accepted 13/13 (delta integer single lag 5.0; delta fractional single;
  5 smooth fractional goldens len 64/100/128/256; clean smooth/delta far
  A=0.4 PSLR 7.9588; clean merged delta/smooth; clean measurement single and
  clean below-gate multi PSLR 7.9588) — non-vacuous and meaningful. Full-trace
  noise `1e-6` on clean controls refuses 10/10 clamped; quiet-region-only noise
  refuses clamped; low-noise far-multi controls (A 0.4/0.2/0.1, σ
  `1e-6`–`1e-4`, seeds 1–3) refuse 15/15 clamped (max overstatement N/A).
  However support-localized noise accepts 5/5 on merged geometries (R1) and
  whole-trace σ `<= 1e-7` accepts on merged geometries (R2). Every proposal in
  all probes had finite PSLR ≥6 dB and `conclusive=true`; no low-PSLR
  `conclusive=false` proposal occurred.
- **Honesty / refusals / flags:** across 4,606 sweep runs + 43 trade probes +
  localized/repro probes: 0 `NonFiniteResult` leaks, 0 refusal PSLR ≥gate, 0
  missing PSLR, 0 bad proposal/refusal safety flags; refusals were clamped at
  `5.999999999` or honest below-gate values; proposal flags
  (`proposal_only=true`, `requires_user_review=true`, `auto_apply=false`,
  `hardware_gate_required=true`, measured/DSP/hardware-validated false) held.
  S6 measurement refusals included 146 safe `LowSnr` (synthetic chirp length 64
  below the 20 dB SNR gate) alongside 130 clamped/12 honest `AmbiguousPeak`;
  no unsafe or non-finite outcome.
- **Sub-`0.001` boundary claims:** code floor is 0.001 and no geometry gate
  disables it; r12 tests record sep `<= 0.001` as boundary (12 cases) and our
  boundary sweeps show expected sub-0.001 accepts (108 S1, 144 S2, 144 S3, 72
  S4, 8 S5, 48 S6, all with safety flags and finite check). README wording
  that seps `>= 0.002` had 0 proposals is true only for its tested sigmas
  (`>= 1e-6`), not for the task's full σ `1e-9–6e-3` range (R2).
- **Prior matrices / contracts:** root workspace gate ran all repository
  suites (`auto_ta_acoustic`, r2–r12 remediation tests, contracts, Studio
  backend, simulator, CLI, protocol/transport) **348 passed, 0 failed**;
  Studio backend 96 passed. r12 remediation suite 7/7 passed. No goldens,
  contracts, Python SDK, fixtures or screenshots changed.

## Gates reproduced independently

| Gate | Command | Result |
|---|---|---|
| Frontend install | `cd apps/studio && npm ci --offline` | exit 0; 150 packages, 0 vulnerabilities |
| Frontend tests | `npm test -- --run` + `npx vitest run src/test/accessibility.test.tsx` | **18 files / 186 tests passed**; axe **1 file / 2 tests passed** |
| Frontend build | `npm run build` | exit 0; 66 modules, Vite build succeeded, chunk-size warning only (`dist` removed) |
| Studio Rust format | `cd apps/studio/src-tauri && cargo fmt --all -- --check` | exit 0 |
| Studio Rust clippy | `CARGO_TARGET_DIR=/tmp/zac-studio-target cargo clippy --all-targets --offline -- -D warnings` | exit 0 |
| Studio Rust tests | `CARGO_TARGET_DIR=/tmp/zac-studio-target cargo test --offline` | **96 passed**, 0 failed |
| Root offline CI | `PYTHON_BIN=python3 CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/tmp/zac-studio-target ./scripts/ci.sh` | exit 0; fixtures **73 fixtures, 6 metadata, 26 protocol entries**; Python **308 tests, OK (skipped=7)**; Rust fmt/clippy clean; workspace **348 passed**, 0 failed |
| Diff whitespace | `git diff --check` (and remediation window) | exit 0 |
| Independent probe harness | temporary `/tmp/r13-probe` release crate (removed) | r12 R1 exact fixed; R2 full-trace exact fixed; localized R1/R2 clean-skip bypasses reproduced deterministically and in sweeps |

## Scope, security, packaging, 4D

- **Changed files in remediation window `9d9d0f6..8ad97c7`:** only
  `crates/zac009-analysis/README.md`,
  `crates/zac009-analysis/src/auto_ta/acoustic.rs`,
  `crates/zac009-analysis/tests/auto_ta_acoustic.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r9_remediation.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r11_remediation.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r12_remediation.rs` (new 1322
  lines / 7 tests) and `docs/architecture/task-board.md`. No changes to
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
  unchanged; no UI change in this window. Packaging notes remain honest:
  Linux debug `.deb` documented; Windows/macOS/signed/release
  untested/unconfigured.
- **4D:** not performed and not authorized; H1/H2/H3 remain NOT_REQUESTED.
  No ACK, RAM readback, measured audio effect or verified EEPROM persistence
  equivalence is claimed.

## Residual Low notes (non-blocking, precise)

- **L1 — README clean-skip/zero-noise wording overstates the implemented
  guarantee.** `README.md:516-534` and `:966-982` say "genuinely zero-noise
  fits", that any measurable additive/reference noise leaves no quiet samples
  or raises quiet values, and that 22 noise injections `>= 1e-6` are refused.
  R1/R2 show support-localized noise `>= 1e-6` and full-trace noise up to
  ~`1e-7` still skip the hidden bound; update together with the R1/R2 fix, and
  add the exact noise-locality/noise-level scope (uniform/Gaussian, support
  vs tail, `len 32–1024`) actually verified.
- **L2 — Far-region delta check admits small far-only noise.** On clean delta
  merged geometry (len 64 sep 0.01 A 0.51), uniform noise `1e-7`/`1e-8`
  localized only to far samples 50..63 still proposes `89.659 dB` (same as
  clean), while `1e-6`/`1e-5` far-noise refuses clamped. This is the same
  threshold phenomenon as R2; document/tighten if far-only noise is in scope.
- **L3 — Documented clean merged/model-relative PSLR remains.** Clean noiseless
  merged delta/smooth proposals report `89.7`/`114.1` dB model-relative PSLR
  (documented Low merged class) and clean measurement single reports `259.6`
  dB (legacy/roundoff diagnostic). These are unchanged and documented; they
  are not to be read as hidden-tap resolution.
- **L4 — Legacy clean single diagnostics unchanged.** Clean delta integer
  single reports lag 5.0 and roundoff-level `319.4` dB PSLR; clean fractional
  delta lag `49.4804` matches existing goldens. No contract change.

## Roadmap Phase 4 scope / exit

- **4A analysis foundation:** delivered/verified; no regression.
- **4B Auto EQ:** M1/M2/L2/L6 closure retained; no regression.
- **4C Auto Time Alignment:** r12 R1 exact/broad fix verified and always-on
  low-floor scan/no geometry gate confirmed, but **R1 (support-localized noise
  bypasses clean-skip quiet/far checks, +83..+118 dB above-gate accepts)** and
  **R2 (full-trace noise 1e-9–1e-7 bypasses clean-skip residual thresholds,
  +63..+137 dB above-gate accepts outside sub-0.001 fitted-offset boundary)**
  remain Medium blocking. Prior r2–r12 suites, clean/golden/contract controls
  pass.
- **4D hardware characterization:** not performed/authorized; any future real
  measurement/write requires explicit owner authorization with scope, hardware
  gate/baseline, reversible A/B/A tests, write/restore confirmation, operator
  measurements and a separately approved live audio capture adapter.
- **Exit gate P4 offline:** **CHANGES REQUIRED** until R1 (make clean-skip
  noiseless verification cover the whole trace/signal support so localized
  noise `>= 1e-6` cannot skip the always-on hidden bound; add support-noise
  regressions; update README) and R2 (do not classify full-trace noise
  `1e-9–1e-7` as zero noise on merged geometries outside the documented
  sub-0.001 class, or explicitly document and scope the residual noise floor
  consistently with task/README; add regressions) are fixed. No Blocker/High
  found; all reproduced gates pass.

## Residual verification limitations

- Independent probes are synthetic (deltas, sinc atoms, sampled Gaussian
  pulses, chirp measurement blocks, deterministic LCG/splitmix uniform and
  Gaussian noise); they are not hardware or real acoustic captures, and
  4D/live audio remains intentionally absent.
- Sweeps are stratified samples, not exhaustive proofs; exact cited R1/R2
  repros are deterministic and reproducible with the repository's LCG
  convention.
- All generated probe crates/targets, repo `node_modules`, `dist`,
  `src-tauri/gen`, `__pycache__` and logs were removed; worktree clean apart
  from this report.
