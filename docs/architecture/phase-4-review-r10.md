# ZAC Studio — Phase 4 Independent Re-Review r10 (P4-24)

- **Branch / HEAD:** `feat/zac-studio-p4-review-r10` at `748ddab`
  (`docs: complete r9 full-range hidden-bound remediation and start Phase 4
  re-review r10`); worktree clean at start and at report time apart from this
  report.
- **Review scope:** P4-23 remediation window `9c471dd..748ddab`
  (`dddcbd2` analysis fix, `748ddab` task-board; equivalent work on `dev`),
  reviewed independently against `docs/architecture/phase-4-review-r9.md` and
  the r8/r7/r6/r5/r4/r3/r2 findings. Worker remediation claims and task-board
  status were not treated as evidence. Wider Phase 4 scope was rechecked for
  scope/security drift.
- **Out of scope / not performed:** 4D hardware characterization; H1/H2/H3
  remain NOT_REQUESTED/unauthorized. No hardware, HID, USB, UART, audio
  capture/playback, `/dev/hidraw*`, device node, network installs or live
  audio were used.
- **Reviewer:** independent QA/reviewer; only
  `docs/architecture/phase-4-review-r10.md` was written.
- **Environment:** offline Linux host, Node `v22.23.4`, npm `10.9.9`,
  rustc/cargo `1.100.1`; `CARGO_TARGET_DIR=/tmp/zac-studio-target`; frontend
  gate from the offline npm cache. Independent temporary `/tmp` probe crate
  with own release-build signal/noise harness (repository LCG/Box-Muller
  convention for cited seeds plus an independent xorshift uniform/Gaussian
  generator, delta/sinc atoms, sampled Gaussian pulses sigma 0.5-2.0,
  analytically evaluated fractional-delay chirps, and helpers enforcing
  refusal-clamping/safety-flag checks). A second temporary probe crate linked
  against the pre-remediation `dddcebd^` crate copy was used only to confirm
  regression status of the new finding. All probe crates, targets, FE
  `node_modules`/`dist`, `src-tauri/gen`, Python `__pycache__` and logs were
  removed.
- **Date:** 2026-12-29.

## Verdict: **CHANGES REQUIRED** — Phase 4 offline exit gate not accepted

No **Blocker** or **High** defect was found (no hardware/security path, no
fabricated ACK/readback/audio claim, proposal/refusal safety flags and
contracts unchanged). All reproduced gates pass: FE `npm ci --offline`,
18 files / 186 tests, axe 2/2, build; Studio fmt/clippy/96 Rust tests; root
offline CI fixtures 73/6/26, Python 308 skipped=7, Rust fmt/clippy/workspace
326; `git diff --check` clean.

The **exact r9 R1/R2/R3 repros and seed sweeps are fixed conservatively**
(all refuse `AmbiguousPeak` at `5.999999999`, controls non-vacuous), the new
r9 remediation tests pass, and the reproduced r8/r7/r6/r5/r4(693-run)/r3/r2
matrices pass. However the r9 remediation introduced a **fail-open on
non-finite conservative ratios** that produces conclusive proposals with
`peak_to_sidelobe_ratio_db: None` and accepts above-gate hidden arrivals on
**edge-truncated wide-pulse / reference-noise geometry** (including exact
r9-R1 strong-far + hidden and r9-R3 wide-pulse edge cases). One
**Medium-severity, blocking** defect remains:

1. **R1 (Medium, blocking) — non-finite residual-coherent ratio skips the
   refusal gate and yields conclusive PSLR-`None` proposals (including
   above-gate hidden arrivals).** `residual_coherent_ratio_bound` returns
   `f64::INFINITY` when the residual coherent amplitude is at least the
   fitted primary; the single-arrival gate only refuses when
   `conservative_single.is_finite() && ...`, so infinity is treated as "not
   at/above gate"; `residual_ratio_to_db(inf)` returns `None`, and
   `conclusive` treats `worst_ratio == None` as conclusive. The pre-r9 code
   refused all six exact repros `AmbiguousPeak`; the new code accepts them
   conclusively (PSLR `None`). Same non-finite guard pattern exists in the
   multi-arrival branch (`conservative_ratio.is_finite() && ...`).

Residual **Low** notes (non-blocking, precise) are listed below, including
the noisy sub-0.10 merged-class boundary and README overclaims.

## Independent probe methodology

The reviewer built a separate temporary `/tmp` Rust binary with a path
dependency on `crates/zac009-analysis` (release build; own signal/noise
generators, helpers asserting safety flags, refusal clamping, conclusive and
accepted-PSLR honesty). It reproduced the exact r9 R1/R2/R3 repros/seeds and
r8/r7/r6/r5/r4/r3/r2 matrices, then attacked the new floorless hidden bound
with strong multi-taps, far+hidden both sides, reference/channel/both noise,
direct and measurement blocks, offsets 0.001-8, pulse sigmas 0.5-2.0,
edges/interior, low noise 1e-5..1e-2, randomized adversarial cases, and a
pre-remediation control build (`dddcebd^`) for regression attribution. All
probes were CPU-only/local and were removed afterwards.

## R1 (Medium, blocking) — non-finite residual-coherent ratio fail-open gives conclusive PSLR-`None` (and above-gate) accepts

- **Locations:** `crates/zac009-analysis/src/auto_ta/acoustic.rs`:
  `residual_coherent_ratio_bound` `:4143-4157` (returns
  `f64::INFINITY` when `residual_coef_abs >= primary_abs`);
  `residual_ratio_to_db` `:4159-4164` (returns `None` for
  infinite/non-positive ratios);
  single-arrival branch `peak_ratio`/`structural_ratio`/`single_ratio`
  `:4721-4735`, refusal guard `:4737-4740`
  (`if conservative_single.is_finite() && (...)`) and returned
  `residual_ratio_to_db(single_ratio)` `:4758-4764`;
  multi-arrival branch `peak_ratio`/`structural_ratio`/`combined_ratio`
  `:4556-4573`, `force_refusal` `:4580-4584`, refusal guard `:4601-4605`
  (`if conservative_ratio.is_finite() && conservative_ratio >= gate_ratio`);
  `conclusive = min_peak >= ... && worst_ratio.is_none_or(|r| r >= 6.0)`
  `:5219-5220`.
  README claims contradicted: `crates/zac009-analysis/README.md:593-602`
  (noisy near-collinear/absorbed covered from 0.10 so above-gate secondary
  cannot be conclusively accepted and accepted PSLR never overstates),
  `:608-614` (accepted noisy fits report a conservative PSLR, never a bare
  missing bound / inconclusive proposal), `:636-643` (noisy near-collinear
  edges/reference-noise variants above true gate deliberately refused).
- **Root cause:** r9 replaced the previous `residual_coherent_coefficient_abs
  / primary_abs` ratio with `residual_coherent_ratio_bound`, which returns
  `f64::INFINITY` when residual coherent amplitude >= fitted primary (a
  legitimate "primary could be fully explained; fail closed" signal). The
  single branch then sets `structural_ratio = inf`, `single_ratio = inf`,
  `conservative_single = inf`; `conservative_single.is_finite()` is false, so
  the refusal guard is skipped; the function returns a proposal whose
  `ratio_db` is `residual_ratio_to_db(inf) = None`. `conclusive` treats
  `worst_ratio == None` as conclusive, so the proposal is emitted with
  `conclusive=true`, an unbounded/missing PSLR, and in the above-gate cases a
  true hidden ratio over the gate. The identical `is_finite()` guard in the
  multi branch would fail open to a clamped `Some(6.0)` PSLR if
  `combined_ratio` became non-finite (not observed in my sweeps, but the same
  fix is required).
- **Exact repros (admissible noisy edge/wide-pulse geometry; all are
  `PROPOSAL conclusive=true pslr=None` on current HEAD, and all refused
  `AmbiguousPeak` on the pre-remediation `dddcebd^` probe build):**
  - **F1 — both-channel noise, wide pulse edge, sep 0.35:** `len=300`,
    reference `gaussian_pulse(150, sigma=2.0) + Gaussian(sigma=.001,
    seed=102)`; speaker `gaussian_pulse(2,s=2.0) +
    0.51*gaussian_pulse(2.35,s=2.0) + Gaussian(sigma=.001, seed=2)`.
    Current: **PROPOSAL** `conclusive=true lag=147.7057 pslr=None` vs true
    ratio `0.51` (**true PSLR 5.8486 dB**, above gate; must refuse). Pre-r9:
    `AmbiguousPeak`.
  - **F2 — reference-only noise (speaker noiseless), same as F1:** Current
    **PROPOSAL** `conclusive=true lag=147.7065 pslr=None`; true `5.8486 dB`.
  - **F3 — reference-only noise, len 64, sep 0.5:** reference
    `gaussian_pulse(32, sigma=2.0) + Gaussian(sigma=.002, seed=102)`;
    speaker `gaussian_pulse(2,s=2.0) + 0.51*gaussian_pulse(2.5,s=2.0)`.
    Current **PROPOSAL** `conclusive=true lag=29.6659 pslr=None`; true
    `5.8486 dB`.
  - **F4 — r9-R1 strong-far + hidden, canonical sigma 0.8, reference-only
    noise:** `len=512`, reference `gaussian_pulse(256, s=0.8) +
    Gaussian(sigma=.02, seed=12)`; speaker `pulse(2,s=.8) + 0.51*pulse(2.35,
    s=.8) + 0.2*pulse(32,s=.8)`. Current **PROPOSAL** `conclusive=true
    lag=253.8893 pslr=None` vs true `sqrt(.51^2+.2^2)=0.5478` (**5.227 dB**,
    above gate). Pre-r9 refused.
  - **F5 — sigma 1.5 edge, both-channel noise .02:** `len=256`, reference
    `gaussian_pulse(128, s=1.5) + Gaussian(.02, seed=107)`; speaker
    `gaussian_pulse(1, s=1.5) + 0.51*gaussian_pulse(1.35,s=1.5) +
    Gaussian(.02, seed=7)`. Current **PROPOSAL** `conclusive=true
    lag=126.6640 pslr=None`; true `5.8486 dB` above gate.
  - **F6 — pure single edge with noise, no secondary:** `len=256`,
    reference `gaussian_pulse(2, s=.8)+Gaussian(.02,seed=107)`; speaker
    `gaussian_pulse(0,s=.8)+Gaussian(.02,seed=7)`. Current **PROPOSAL**
    `conclusive=true lag=1.7396 pslr=None` (no conservative PSLR bound at
    all; true lag is 2.0). Shows the fail-open is not limited to a hidden
    secondary.
- **Breadth (independent sweeps, all on current HEAD):**
  - `pulse`/`pulsefix` (smooth sigma 0.5/0.8/1.5/2.0, len 64/128/300,
    amplitudes .3-.6, sep .22/.35/.5, edges/interior, speaker/ref/both noise
    seeds 1-6): pulsefix **22 accepted / 2160**, all `pslr=None`; 9 with
    above-gate true ratio (sigma_p=2.0 edge, seed2 sigma .001 both noise, sep
    .22/.35/.5 lengths 64/128/300).
  - Edge scan (len 64-300, ref centers 2 and N/2, primary 0-3, seps 0/0.35/
    0.5/1/2/5, sigma .001-.02, ref-only/both noise): **37 accepted / 3360,
    all pslr=None**; 33 above-gate true ratio (.51/.6), 4 pure-single; all
    with reference-channel noise present (speaker-only noise cases refused).
  - Wide-pulse edge characterization (sigma .8/1.5/2, len 64-512, sep .22/
    .35/.5, amps .51/.6, sigma .0005-.01, varied speaker/ref seeds and
    ref-only/both noise): **236 accepted / 3240, all pslr=None**, all
    above-gate amplitudes .51/.6. Both-channel and reference-only noise
    trigger it; speaker-only-noise variants refused.
  - Reference-noise strong-far+hidden matrix (strong multi R1 variants,
    len 64-512, edges, hidden +-0.35, far .2/.3, reference-only/both noise):
    **6 accepted / 640, all pslr=None**; all 6 above-gate (e.g., F4).
  - Multi-tap search for the same fail-open (2592 cases, edge/wide pulse +
    far tap): **22 accepted / 2592, all pslr=None**, all single-branch
    (`second_peak_lag_samples=None`); no accepted exact-gate `6.0` PSLR
    observed, but the multi-branch guard shares the same pattern.
  - Note: main combos/gap sweeps without reference noise were conservative
    (0 accepted/1856 combo, 0 accepted/9216 gap), so the regression is
    specifically reachable when reference-channel noise (or both-channel
    noise) is present with edge-truncated atoms; reference noise is an
    explicitly required/covered r9 attack axis.
- **Minimal fix:**
  1. Fail closed whenever the ratio bound is non-finite, in both branches:
     include `!fitted_single_ratio.is_finite()` / `!structural_ratio.is_finite()`
     (and `!combined_ratio.is_finite()`) in `hidden_tap_bound`/`force_refusal`,
     and change the refusal guards to `if !conservative_single.is_finite() ||
     conservative_single >= gate_ratio || hidden_tap_bound` and
     `if !conservative_ratio.is_finite() || conservative_ratio >= gate_ratio`.
     Treat `residual_coherent_ratio_bound == INFINITY` as an
     `AmbiguousPeak` refusal with the reported refusal ratio safely clamped
     below the gate (do not return `NonFiniteResult` for this case or mint an
     accepted `None`).
  2. In the refusal-reporting path, never let a non-finite `fitted_single_ratio`
     flow into `reported_refusal_db`/`residual_ratio_to_db`; substitute
     `gate_ratio` so the refusal is the normal clamped `5.999999999` below
     the 6 dB gate.
  3. Ensure a noisy accepted proposal never has
     `peak_to_sidelobe_ratio_db == None`: if `ratio_db` is `None` while
     noise is measurable, refuse rather than emitting a conclusive proposal
     (also consider making `conclusive` require a finite PSLR for noisy fits,
     preserving clean/noiseless legacy fields).
  4. Add regressions for F1-F6 (wide pulses sigma .8/1.5/2 at trace edges,
     reference-only and both-channel noise, strong-far + hidden, plus the
     length/seed matrix) asserting `AmbiguousPeak` refusal with clamped PSLR,
     and keeping clean/noiseless controls unchanged.

## r9 R1/R2/R3 closure and prior regression verification

- **r9 R1 exact repros fixed conservatively:** R1a smooth `.51 far .2 seed2`,
  `.6 far .2 seed3`, `.51 far .3 seed2`, hidden-only and far-only controls
  all refuse `AmbiguousPeak 5.999999999`; R1b delta `.51/.6 far .2 seed4`,
  `.51 far .3 seed4`, hidden-only, far-only all refuse. The strong-far +
  hidden sweeps without reference noise (combo 1856 cases, gap hidden
  .15-.249 + far .42-.5 over 9216 cases) had **0 accepted**, all refused
  `AmbiguousPeak`, checkable flags safe. **Caveat:** reference-noise edge
  combos (F4 and refnoise sweep) now accept via the new R1 fail-open; the
  bound itself is applied unconditionally (no `strong_multi` bypass remains
  in code).
- **r9 R2 exact repros fixed conservatively:** measurement chirp len 128/256
  sep .35 A .51/.48/.6 seeds 1-5 Gaussian .01 (30 cases), exact R2 seed1
  speaker/both noise, clean sep .35/.4, noisy sep .4/.5, and the measurement
  matrix (1260 cases across seps .01-5, amps .3-.6, Gaussian/uniform, ref
  noise) all refuse `AmbiguousPeak` at sep >= 0.10. Remaining measurement
  accepts are confined to sub-0.10 merged offsets (Low L1 below) and 5 honest
  below-gate accepts; no failures at sep >= 0.10.
- **r9 R3 exact repros fixed conservatively:** smooth sigma 1.5 len 64/128/
  300 sep .35 A .48/.51/.6 seed20/2/38/12; sigma .8 len 300 p2 sep .35 A .51
  sigma .003 seed2; delta len64 p27 sep .22/.25(-)/.30/.35 A .51/.6 sigma
  .006 seed1 — all refuse `AmbiguousPeak 5.999999999`. Seed sweeps: 30-seed
  runs at sigma 1.5 (A .48/.51/.6 len300, A .6 len64) and sigma .8 edge
  (A .51) **150/150 refused**; 5-seed matrix **55/55 refused**; clean delta
  sep .01 still accepts model-relative PSLR `52.8049` (documented merged
  class).
- **r8 exact + sweeps:** 20 exact r8 repros (delta/smooth interior, edges,
  ref-noise, amps .51/.6) all refused; 220 independent seed-sweep cases
  (delta len300 A .51 sigma .012 and .02 seeds 1-60, smooth len300 A .51
  sigma .006 seeds 1-60, len128/256 subsets) all refused `AmbiguousPeak`.
- **r7 regressions:** 9/9 exact cases refused (clean/noisy smooth sep .35/
  .5, delta interior/edges); clean smooth single accepts PSLR `239.9986`
  lag -17 (ref center 128 vs speaker 145).
- **r6 regressions:** smooth seed500 + 20-seed 2000-2019 = 21/21 refused;
  measurement uniform .2/.4/.8 seeds 200-219 (60) + Gaussian .2/.4 seeds
  300-319 (40) = 100/100 refused; clean measurement single accepted PSLR
  `259.5714` lag `4.9964`; clean measurement below-gate A=.4 sep1 accepted
  `7.9588`.
- **r5 regressions:** clean far A .51 sep 32-50 both sides 38/38 refused;
  A .6/1.0 far 8/8 refused; edges 0/1/2/297/298/299 6/6 refused; clean far
  below-gate A .4 sep38 accepted exact PSLR `7.9588` lag 5.
- **r4 693-run matrix:** independent reconstruction (offsets 0/.001/.01/.05/
  .1/.25/.5/.75/1/1.5/2, amps .48-.6, clean/uniform .005 ×3 seeds/Gaussian
  .05 ×3 seeds, len300 adjacent delta) = **693 runs, 385 above-gate**: 44
  accepted (below-gate, all honest max error `+0.000`), 649 refused, 0 false
  accepts, 0 above-gate refusal PSLR, 0 safety-flag issues.
- **r3/r2 clean controls:** clean equal-close delta sep 1/2/5/12 both signs
  8/8 refused at 0 dB; clean delta/smooth singles accepted (PSLR ~240-313,
  lag 5); clean measurement singles/multi accepted exact (`A .2-.501` PSLR
  13.9794/10.4576/7.9588/6.3752/6.1961/6.0206/6.0032; `A .502+` refused
  honest); clean below-gate far multi accepted exact `7.9588`.
- **Noisy direct offsets >= 0.10 and sub-0.10 boundary:** direct offsets
  sweep (2200 cases) and guard sweep 1600 cases across offsets
  .09-.8/lengths/amplitudes/noise profiles had **0 flagged accepts at
  offsets >= 0.09** (39 far accepts all honest/conclusive/safe, worst
  overstatement <= +0.000). Noisy accepts below the 0.10 scan floor are
  confined to offsets <= ~0.085 (L1).

## Residual Low notes (non-blocking, precise)

- **L1 — noisy sub-0.10 merged-class accepts with model-relative PSLR and
  README overclaims.** Direct noisy offsets below the 0.10 scan floor are
  not covered by the hidden bound by construction and can accept
  conclusively with large model-relative PSLR overstatement: delta len64
  sep .01 A=.51 sigma .001 seed3 → PSLR `10.9876` vs true `5.8486`; delta
  len300 sep .001 A=.6 sigma 1e-4 seed2 → `32.5214` vs `4.437`; delta len64
  sep .05 A=.6 seed3 sigma .001 → `11.69`; smooth len64 sep .01 accepts 5/20
  with worst overstatement `+10.5 dB`; smooth len300 sep .01 accepts 5/20
  with `+16.73 dB`. Boundary sweep: accepts appear at sep .01/.05/.08/.085
  (delta; 10/20, 10/20, 2/20, 1/20 at len64) and 0/20 at every sep
  `.09/.095/.10/.11/.15/.22/.35` in both lengths/kinds. This is a genuine
  merged/irreducible class: separations <0.10 sample are far inside the
  0.35 extraction guard and the 0.10 hidden-scan floor, and the observable
  second-order residual is near/below noise; it is the same documented
  model-relative class as the clean merged class (clean delta sep .01
  accepted `52.8049`; clean smooth sep .106 sigma2 len512 accepted `10.384`
  vs true `7.528`). It is **Low, not blocking**, because the 0.10 floor is
  explicit and the class is inherently unresolved — but README must be
  corrected: `README.md:593-602` claims "an above-gate absorbed secondary
  cannot be conclusively accepted and accepted PSLR never overstates the
  true coherent ratio by more than the small noise tolerance" without
  excluding the sub-0.10 merged class, `:636-643` says noisy near-collinear
  pairs including "absorbed sub-0.35 offsets" are deliberately refused (not
  true for sub-0.10), and `:588-591` only mentions "Clean merged" fits
  accepting conclusively even though noisy sub-0.10 merged fits also accept.
  Add the noisy sub-0.10 merged-class caveat and scope the honesty claims to
  offsets >= 0.10/outside the merged class; add a regression/documentation
  test.
- **L2 — conservative refusal trade documented and non-vacuous; prior test
  relaxations.** Strong-far+hidden combos/gap (1856 + 9216 cases) and noisy
  direct near-collinear/absorbed offsets 0.09-0.75 (0 accepts across 1600
  guard cases) are conservatively refused, and noisy measurement near-
  collinear/far cases refuse; README `:603-650` and `:845-851` document this
  trade. Non-vacuous controls verified independently: low-noise far
  multi-taps delta/smooth A .1-.4 at Gaussian 1e-4/2e-4, 1e-5, clean, seeds
  1-5 accepted 3/3 per config all honest (worst error `-0.001..-0.026 dB`
  except conservative `-1.87 dB` understatement at one 2e-4 smooth config);
  clean delta/smooth/measurement singles, clean below-gate multi-taps and
  clean measurement A=.4 accepted exact. Prior r4-r7 test updates relax
  only noisy acceptance expectations to allow `AmbiguousPeak`, but some
  replacements are tautological (`accepted <= total`, `refused <= 20`,
  `low_proposal_count <= 30`); non-vacuity is still carried by other
  assertions (`accepted_low >= 3`, `below_gate_accepted >= 8`, clean
  controls) and by these independent controls. No action required beyond
  not weakening the remaining non-vacuity assertions.
- **L3 — refusal clamping and safety flags verified.** Across all matrices
  no refusal reported `peak_to_sidelobe_ratio_db >= 6.0` (displayed clamp
  `5.999999999` when fitted ratio exceeded the gate), no accepted numeric
  PSLR below the gate, no `conclusive=false` low-PSLR proposal, and every
  proposal/refusal kept `proposal_only=true`, `requires_user_review=true`,
  `auto_apply=false`, `hardware_gate_required=true`, measured/DSP/hardware
  flags false; refusal safety flags (`proposal_created=false`,
  `hardware_write_attempted=false`, `auto_apply=false`) held in every
  checked case (this is independent of the R1 fail-open, which emits an
  accepted proposal rather than an unsafe refusal).

## Gates reproduced independently

| Gate | Command | Result |
|---|---|---|
| Frontend install | `cd apps/studio && npm ci --offline` | exit 0; 150 packages, 0 vulnerabilities |
| Frontend tests | `npm test -- --run` + `npx vitest run src/test/accessibility.test.tsx` | **18 files / 186 tests passed**; axe **2/2 passed** |
| Frontend build | `npm run build` | exit 0; Vite build succeeded, chunk-size warning only (`dist` removed) |
| Studio Rust format | `cd apps/studio/src-tauri && cargo fmt --all -- --check` | exit 0 |
| Studio Rust clippy | `cargo clippy --all-targets --offline -- -D warnings` | exit 0 |
| Studio Rust tests | `cargo test --offline` | **96 passed**, 0 failed |
| Root offline CI | `PYTHON_BIN=python3 CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/tmp/zac-studio-target ./scripts/ci.sh` | exit 0; fixtures `73 fixtures, 6 metadata, 26 protocol entries`; Python `Ran 308 tests — OK (skipped=7)`; Rust fmt/clippy clean; workspace **326 passed**, 0 failed |
| Diff whitespace | `git diff --check` | exit 0 |
| Independent probe harness | temporary `/tmp` release crate (removed) | r9 exact/seed sweeps fixed; new R1 fail-open reproduced; r8/r7/r6/r5/r4/r3/r2/clean matrices passed |

## Scope, security, packaging, 4D

- **Changed files in remediation window `9c471dd..748ddab`:**
  `crates/zac009-analysis/README.md`,
  `crates/zac009-analysis/src/auto_ta/acoustic.rs`,
  `crates/zac009-analysis/tests/auto_ta_acoustic.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r4/r5/r6/r7_remediation.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r9_remediation.rs` (new),
  `docs/architecture/task-board.md`. No changes to `apps/studio/src/**`,
  `apps/studio/src-tauri/**`, contracts/JSON/CSV goldens, screenshots,
  `package.json`/lock, Cargo files/lock, Tauri config/capabilities,
  `python-zac009/**` or `fixtures/**`.
- **No dependency/config/security drift:** no new dependencies/lockfiles;
  no new plugins/capabilities/permissions; proposal/refusal safety flags
  unchanged; no apply/stage/write action added; contract tests pass. Static
  scan of added analysis code finds no `std::fs`, `std::net`,
  `std::process`/`Command`, `File::open`, `/dev/`, hidraw/hidapi/cpal/alsa,
  socket, audio/playback/capture, `unsafe`, FFI or hardware access.
- **Screenshots/docs:** 54 UI PNG files under `apps/studio/screenshots/`
  unchanged (plus existing `src-tauri/icons/icon.png`); no UI change in this
  window. Packaging notes in `apps/studio/README.md` remain honest: Linux
  debug `.deb` documented; Windows/macOS/signed/release untested/unconfigured.
- **4D:** not performed and not authorized; H1/H2/H3 remain NOT_REQUESTED.
  No ACK, RAM readback, measured audio effect or verified EEPROM persistence
  equivalence is claimed.

## Roadmap Phase 4 scope / exit

- **4A analysis foundation:** delivered/verified; no regression.
- **4B Auto EQ:** M1/M2/L2/L6 closure retained; no regression.
- **4C Auto Time Alignment:** exact r9 R1/R2/R3 repros, seed sweeps, and
  r8/r7/r6/r5/r4/r3/r2/clean matrices pass, but the new **R1 non-finite
  residual-coherent ratio fail-open** allows conclusive above-gate accepts
  (with `PSLR=None`) on edge-truncated wide-pulse/reference-noise geometry;
  L1-L3 above.
- **4D hardware characterization:** not performed/authorized; any future
  real measurement/write requires explicit owner authorization with scope,
  hardware gate/baseline, reversible A/B/A tests, write/restore confirmation,
  operator measurements and a separately approved live audio capture adapter.
- **Exit gate P4 offline:** **CHANGES REQUIRED** until R1 (non-finite ratio
  fail-closed in both single/multi branches and no noisy accepted proposal
  with missing PSLR, plus regressions for edge/wide-pulse/reference-noise
  repros) is fixed; L1 README/merged-class documentation correction
  recommended in the same change. No Blocker/High found; all reproduced
  gates pass.

## Residual verification limitations

- Independent probes are synthetic (deltas, sinc atoms, sampled Gaussian
  pulses, analytically delayed chirps, deterministic LCG/xorshift
  uniform/Gaussian noise); they are not hardware or real acoustic captures,
  and 4D/live audio remains intentionally absent.
- Sweeps are stratified samples, not exhaustive proofs; the exact repros
  cited above were rerun deterministically and are reproducible. The
  sub-0.10 merged-class boundary and conservative refusal trade are
  documented tradeoffs rather than hardware-validated behavior.
- All generated `node_modules`, `dist`, `src-tauri/gen`, `__pycache__`,
  target dirs, `/tmp` probe crates/targets and logs were removed; worktree
  clean apart from this report.
