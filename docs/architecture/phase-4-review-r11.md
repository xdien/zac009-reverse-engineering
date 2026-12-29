# ZAC Studio — Phase 4 Independent Re-Review r11 (P4-26)

- **Branch / HEAD:** `feat/zac-studio-p4-review-r11` at `2a2fb14`
  (`docs: complete r10 non-finite fail-closed remediation and start Phase 4
  re-review r11`); worktree clean at start and at report time apart from this
  report.
- **Review scope:** P4-25 remediation commit `f12e545` plus task-board
  `2a2fb14` (equivalent analysis work on `dev` at `49da263`), reviewed
  independently against `docs/architecture/phase-4-review-r10.md` and the
  r9/r8/r7/r6/r5/r4/r3/r2 findings. Worker remediation claims, task-board
  status and the remediation test suite were not treated as evidence. Wider
  Phase 4 scope was rechecked for scope/security drift.
- **Out of scope / not performed:** 4D hardware characterization; H1/H2/H3
  remain NOT_REQUESTED/unauthorized. No hardware, HID, USB, UART, audio
  capture/playback, `/dev/hidraw*`, device node, network install or live audio
  was used.
- **Reviewer:** independent QA/reviewer; only
  `docs/architecture/phase-4-review-r11.md` was written.
- **Environment:** offline Linux host, Node `v22.23.4`, npm `10.9.9`,
  rustc/cargo `1.100.1`; `CARGO_TARGET_DIR=/tmp/zac-studio-target`; frontend
  gate from the offline npm cache. Independent temporary `/tmp` release probe
  crate with a path dependency on `crates/zac009-analysis`, its own LCG
  Gaussian/uniform generators matching the repository test convention for
  cited seeds plus an independent splitmix64 Box-Muller/uniform generator,
  delta/sinc atoms, sampled Gaussian pulses, fractionally delayed chirps,
  measurement blocks, repeat inputs, and helpers enforcing safety-flag,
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
332; `git diff --check` clean.

The **r10 R1 non-finite fail-open is fixed and independently verified closed**:
exact F1–F6 and all breadth matrices refuse `AmbiguousPeak` clamped just below
gate (`5.999999999`), no `NonFiniteResult` leaks, no noisy/multi accepted
proposal lacks a finite PSLR, and legacy clean/noiseless semantics are
preserved. However a **Medium-severity, blocking** residual defect remains in
the documented noisy merged-class boundary:

1. **R1 (Medium, blocking) — edge-truncated fractional-primary delta absorbed
   secondary at true separation 0.10–0.11 is conclusively accepted above the
   6 dB gate with model-relative PSLR overstatement.** The hidden/absorbed scan
   probes candidate delays only at offsets `>= 0.10` **from the fitted delay**
   (`HIDDEN_SCAN_OFFSETS[0] = 0.10`, `HIDDEN_MIN_SEPARATION = 0.10`), while an
   edge-truncated fractional primary absorbs the secondary and shifts the
   fitted delay toward it by ~0.05–0.07 samples. A true 0.10–0.11-sample
   secondary then sits only ~0.03–0.05 samples from the fitted delay, inside
   the skipped region, so the hidden bound never evaluates it and the single
   branch accepts on noise/structural ratio. This produces conclusive
   proposals at reported PSLR 6.1–8.9 dB for true ratios 0.51/0.6 (true PSLR
   5.8486/4.4370 dB, **above-gate false accepts**) and below-gate overstatement
   up to +2.2 dB, including with reference-only and both-channel noise. It
   directly contradicts the README's scope claim that at/above the 0.10 scan
   floor (outside the documented sub-0.10 merged class, "including ... edges,
   both signs, reference noise") an above-gate absorbed secondary cannot be
   conclusively accepted and that `0/20` was accepted at `0.10`/`0.11`; it is
   outside the documented Low sub-0.10 class by true offset.

Residual **Low** notes are listed below.

## R1 (Medium, blocking) — edge-truncated fractional delta secondary at true sep 0.10–0.11 accepted above gate

- **Locations:**
  `crates/zac009-analysis/src/auto_ta/acoustic.rs`:
  `HIDDEN_SCAN_OFFSETS` first offset `0.10` `:128-133`,
  `HIDDEN_MIN_SEPARATION = 0.10` `:135-143`,
  `hidden_tap_ratio_bound` candidate generation from each fitted basis delay
  `:3683-3697` and fitted-distance skip
  `(delay - base).abs() < min_separation - 1.0e-9` `:3704-3709`,
  invocation from `fit_coherent_arrivals` `:4112-4119`,
  single-branch hidden bound/gate `:4735-4775`.
  README claims contradicted:
  `crates/zac009-analysis/README.md:595-619` (sub-0.10 class boundary,
  "measured accepts appear at offsets ~0.01-0.085; 0/20 accepted at
  0.09/0.095/0.10/0.11/0.15/0.22/0.35", "at or above the 0.10-sample scan
  floor ... including ... edges, both signs, reference noise", "outside the
  sub-0.10 merged class an above-gate absorbed secondary cannot be conclusively
  accepted and accepted PSLR never overstates ... by more than the small noise
  tolerance"), and `:627-636` ("noisy delta/smooth offset 0.10-0.35 cases are
  expected to refuse ... the sub-0.10 merged class above is the documented
  exception").
- **Exact deterministic repros (default `AutoTaConfig`, 48 kHz, reference
  `delta[50] = 1.0`, `len = 100`, LCG/Box-Muller Gaussian noise; delta atoms
  `sinc(n - primary) + A*sinc(n - (primary + sep))`; true coherent ratio `A`):**
  - **Primary 0.5, sep 0.10, A=0.51, `sigma=1e-4 seed=1` (speaker-only noise):**
    speaker `sinc(n-0.5) + 0.51*sinc(n-0.6) + Gaussian(seed=1, σ=1e-4)`.
    True PSLR `-20log10(.51) = 5.8486 dB` (above gate; must refuse).
    Actual: **PROPOSAL** `conclusive=true`,
    `peak_to_sidelobe_ratio_db=7.6662` (**+1.818 dB**),
    `lag_samples=49.43266`, `second_peak_lag_samples=None`,
    `worst=7.6662`; safety flags proposal-only. True primary lag `49.5`,
    hidden lag `49.4`; fitted lag shifted `0.0673` toward the hidden arrival,
    leaving it `0.0327` from the fitted delay (< 0.10), so the scan skips it.
  - **Primary 1.5, sep 0.10, A=0.6, `sigma=1e-4 seed=1`:**
    true `4.4370 dB`; actual **PROPOSAL** `conclusive=true` PSLR `8.0681`
    (**+3.631 dB**), lag `48.4483` (hidden is `0.0483` from fitted delay).
  - **Primary 0.5, sep 0.10, A=0.6, `sigma=1e-4 seed=1`:** true `4.4370`;
    actual **PROPOSAL** PSLR `7.3390` (**+2.902 dB**), lag `49.4275`.
  - **Primary 1.5, sep 0.11, A=0.51, `sigma=1e-4 seed=1`:** true `5.8486`;
    actual **PROPOSAL** PSLR `6.3426` (**+0.494 dB**), lag `48.4488`.
  - **Primary 1.5, sep 0.11, A=0.6, `sigma=1e-4 seed=1`:** true `4.4370`;
    actual **PROPOSAL** PSLR `6.9329` (**+2.496 dB**), lag `48.44597`.
  - **Primary 0.5, sep 0.105, A=0.51, `sigma=1e-4 seed=1`:** true `5.8486`;
    actual **PROPOSAL** PSLR `6.6464` (**+0.798 dB**), lag `49.43036`.
  - **Primary 0.0, sep 0.10, A=0.51, `sigma=1e-4 seed=7`:** true `5.8486`;
    actual **PROPOSAL** PSLR `6.3153` (**+0.467 dB**), lag `50.0`.
  - **Primary 0.5, sep 0.10, A=0.51, `sigma=1e-4 seed=1`, negative sign:**
    true `5.8486`; actual **PROPOSAL** PSLR `7.6034` (**+1.755 dB**),
    lag `49.53067`.
  - **Edge primary 1.46, sep 0.10, A=0.4 (below-gate), `sigma=1e-4`,
    independent seed `3841156988080631976`:** true `7.9588`; actual
    **PROPOSAL** PSLR `9.5866` (**+1.628 dB**), lag `48.50969`.
  - **Reference-only noise:** `len=100`, primary 0.5, sep 0.11, A=0.51,
    reference `delta[50] + Gaussian(seed=101, σ=1e-4)`, noiseless speaker:
    reported PSLR `6.372` vs true `5.8486`; accepted **10/10** configurations
    (seeds 1–5 × sigma 1e-4/1e-3); with speaker/both noise at sep 0.10/0.105 it
    also accepts (e.g., p=0.5 sep 0.10 A=0.51: speaker 5/10, reference 10/10,
    both 5/10; p=1.5 sep 0.11 A=0.51: 5/10, 10/10, 5/10; p=1.5 sep 0.11 A=0.6:
    4/10, 10/10, 4/10).
- **Breadth (independent deterministic sweep):** `len=100`, primaries
  `0.0/0.5/1.0/1.5/2.0/3.0`, seps `0.10/0.105/0.11/0.12/0.15`, amplitudes
  `0.4/0.51/0.6`, Gaussian sigmas `1e-4/1e-3/6e-3`, seeds 1–10, both signs =
  2 × 2700 runs:
  - sign `+`: **98 above-gate conclusive accepts / 2700**, 133 accepts with
    overstatement `> +0.2 dB`; concentrated at primaries 0.5 and 1.5 (10/30
    accepted per config at sep 0.10/0.105/0.11 for `sigma=1e-4`, amplitudes
    0.51/0.6; 3–5/30 at sep 0.11), plus primary 0 and one primary-1/2 case;
  - sign `-`: **99 above-gate conclusive accepts / 2700**, 133 overstatement
    accepts; same concentration at primaries 0.5/1.5;
  - no accepts at sep 0.12/0.15; primary 2.0 gave only one conservative
    below-gate accept at sep 0.10; all flags/safety assertions held.
  - **Scope:** interior primary (`p=45`) `len=100` sep 0.10–0.15 sweep had 0
    accepts across 1080 runs; 700 randomized interior boundary cases gave 6
    accepts at sep >= 0.10, all below-gate and honest (`0` above-gate, `0`
    overstatement); unobstructed smooth `sigma_p=0.8` edge sweep (2700 runs,
    sign `+`) had 0 accepts; r10 wide-pulse matrices remain conservative. The
    confirmed failing geometry is delta with fractional primary near a trace
    edge (and the same mechanism applies generically whenever edge-truncated
    absorption shifts the fitted delay enough that a true `>= 0.10` secondary
    lies inside the 0.10-from-fitted-delay skip).
- **Root cause:** `hidden_tap_ratio_bound` builds candidates from each
  **fitted** basis delay `base_delay ± HIDDEN_SCAN_OFFSETS` starting at
  `HIDDEN_MIN_SEPARATION = 0.10`, and skips any candidate within `0.10` of the
  fitted delay. For delta atoms with a fractional primary near the trace edge,
  the single fitted tap absorbs the near-collinear secondary and the fitted
  delay shifts toward it by ~0.05–0.07 samples (larger than the ~interior
  shift), so a true 0.10–0.11-sample separated secondary sits only
  ~0.03–0.05 samples from the fitted delay. The dense scan never evaluates it;
  the residual coherent candidate is below the extraction threshold, so
  `residual_coherent_ratio_bound` contributes ~0 and the single branch accepts
  on `fitted_single_ratio`/3σ noise margin below the gate. This is the same
  class of "absorbed below scan floor" behavior documented as Low for true
  separations `< 0.10`, but here it occurs at true separations at/above `0.10`
  (up to ~0.11) at edges, outside the documented sub-0.10 scope.
- **Minimal fix:**
  1. Do not rely solely on a fixed `0.10` offset from the fitted delay when the
     fitted delay can shift by ~0.05–0.07 under edge-truncated/fractional
     absorption: extend the dense absorbed scan floor lower (covering at least
     the observed edge absorption shift, e.g., down toward ~0.03–0.05), or
     detect edge-truncated/fractional primary geometry (and/or absorbed
     primary-inflation) and fail closed with a lower scan floor / larger
     absorbed bound. Clean/noiseless fits must keep their zero-noise skip and
     goldens.
  2. Add regressions for delta fractional edge primaries (`p = 0/0.5/1.0/1.5/
     2.0`, both ends/signs), true seps `0.10/0.105/0.11/0.12/0.15`, amplitudes
     `0.51/0.6` (and below-gate honesty `0.4`), Gaussian/uniform noise,
     speaker-only/reference-only/both-channel noise, seeds: require no
     above-gate conclusive proposal (clamped/honest `AmbiguousPeak` refusal)
     and no accepted overstatement `> 0.2 dB` at sep `>= 0.10`, while keeping
     clean controls and low-noise far-multi acceptance non-vacuous.
  3. Update the README noisy merged-class section (`:595-636`) to state the
     boundary relative to the **fitted** delay vs true separation correctly
     (the 0.10-from-fitted-delay scan floor can leave true offsets up to
     ~0.11 uncovered at edges) and remove the universal "0/20 accepted at
     0.09/0.095/0.10/0.11..." wording unless it is explicitly limited to the
     cited sweep/geometry.

## r10 R1 closure verification (independently verified fixed)

- **Exact F1–F6 and summary reproductions:** all eight exact inputs (wide-pulse
  edge sigma 2/1.5/0.8, reference-only and both-channel noise, strong-far +
  hidden, pure single edge, summary len128/len300 examples) return
  `Refused(AmbiguousPeak { channel: SPK, peak_to_sidelobe_ratio_db:
  5.999999999, min_ratio_db: 6.0 })`, no `NonFiniteResult`, refusal safety
  flags false (`proposal_created=false`, `hardware_write_attempted=false`,
  `auto_apply=false`).
- **r10 remediation matrices reproduced independently:**
  - wide-pulse edge/reference/both noise matrix: **324/324 refused, 0
    accepted** — 312 clamped `5.999999999` + 12 honest below-gate refusals;
  - strong-far + hidden reference-noise matrix: **192/192 clamped**;
  - pure-single edge/reference-noise matrix: **144/144 clamped**;
  - below-gate pulsefix matrix: 108 cases, **0 accepted** (honest/refused);
  - edge scan: 256 cases (192 hidden, 64 pure), **0 accepted**, hidden
    clamped 79; speaker-only matrix 54/54 refused;
  - no `NonFiniteResult` leak in any case; every refusal `AmbiguousPeak` PSLR
    is finite `< 6.0`; every proposal is conclusive with finite PSLR `>= 6.0`.
- **Non-finite guards both branches / invariant checks:**
  - Static review confirms both branches fail closed: multi branch includes
    `!structural_ratio.is_finite()` / `!combined_ratio.is_finite()` in
    `force_refusal` and `!conservative_ratio.is_finite() || >= gate_ratio`
    (`acoustic.rs:4583-4610`), substituting the gate ratio when the honest
    ratio is non-finite; single branch includes `!structural_ratio.is_finite()`
    / `!fitted_single_ratio.is_finite()` in `hidden_tap_bound` and
    `!conservative_single.is_finite() || >= gate_ratio || hidden_tap_bound`
    (`:4740-4775`), substituting gate ratio before `reported_refusal_db`.
  - Final missing-PSLR guard (`:4791-4798`) refuses any non-legacy `ratio_db
    == None` as clamped; `conclusive` (`:5251-5262`) requires a finite worst
    ratio for noisy fits and permits `None` only for the all-noiseless model.
  - Oracle checks across all probes: no accepted proposal with
    `peak_to_sidelobe_ratio_db == None` when noise or multi-arrival; every
    conclusive proposal carries finite PSLR `>= 6.0`; `worst` finite whenever
    noisy/multi; no `conclusive=false` proposal observed; noisy single and
    two-repeat noisy channels all report finite PSLR; clean legacy delta
    remains conclusive at lag 5 with large legacy roundoff PSLR
    (`Some(313-317 dB)` for tested lengths) and legacy diagnostic second lag;
    no legacy clean noiseless refusal.
  - Direct helper note: `residual_coherent_ratio_bound` returns `0.0` for
    non-finite primary/residual inputs, but both call sites pre-check finite
    primary (`:4535-4538`, `:4724-4725`) and `candidate_score` rejects
    non-finite coefficients, so that branch is unreachable; the reachable
    non-finite value is `+inf` when `primary_lower <= RESIDUAL_RATIO_EPSILON`
    (and `hidden_tap_ratio_bound` non-finite/gram-singular paths), all of which
    now clamp to `5.999999999` or refuse safely. NaN/negative structural
    ratios are not constructible (squares/hypot/nonnegative sqrt); zero ratios
    produce `None` and are refused for noisy/multi or handled by legacy clean.

## Prior regression verification and L1/L2/L3

- **r9/r8/r7/r6/r5/r4/r3/r2 reproduced:** r9 R1 smooth/delta strong-far+hidden
  refused and hidden-only/far-only controls safe (far-only honest or refused);
  r9 R2 measurement chirp matrix 576 cases
  (`len 128/256`, seps .22–.5, amps .3–.6, clean/Gaussian/uniform) 0
  above-gate accepts all pre-gate refusals, exact seeds refused; r9 R3 smooth
  wide-pulse/edge/delta absorbed repros refused/honest; r8 exact R1a/R1b and
  R2a/R2b repros refused or honest below-gate; r7 near-collinear clean/noisy
  and delta edge exact cases refused; r6 smooth seed 500 + 2000–2019 (21/21)
  refused, measurement uniform/Gaussian sweeps 100/100 refused, clean
  measurement single accepted, clean below-gate measurement accepted
  (`7.9588`); r5 far/edge clean/multi refused and clean far below-gate exact
  honored; r3/r2 clean equal-close 8/8 refused, clean delta/smooth/measurement
  singles accepted, clean below-gate multi delta/measurement exact
  (`7.9588`, `6.0032`–`13.9794` etc).
- **r4 693-run matrix:** independent reconstruction (11 offsets × 9 amplitudes
  `.48–.6` × 7 profiles, len300 adjacent delta) = **693 runs, 385 above-gate,
  44 below-gate accepted (all honest, max error `+0.000 dB`), 649 refused, 0
  false above-gate accepts**. Exact convergence with r10 review counts.
- **L1 merged class:** noisy sub-0.10 accepts remain as documented (e.g., delta
  len64 sep .01/.05/.08/.085, delta len300 sep .09/.095, smooth examples) and
  are conservatively refused at sep >= 0.10 for interior primaries in our
  sweeps, but the README parenthetical boundary summary is not general (other
  interior seeds accept at 0.09/0.095 with model-relative overstatement; see
  Low L1). The **blocking Medium R1** above shows true 0.10–0.11 edge accepts
  are outside the documented sub-0.10 class.
- **L2 conservative refusal trade (documented and non-vacuous):** independent
  low-noise far multi-tap controls accepted honest (delta `.4` sep38
  `sigma=1e-4` → `7.9505` vs `7.9588`; `sigma=1e-5` → `7.9580`; delta `.2`
  → `13.9839` vs `13.9794`; delta `.1` → `19.9825` vs `20.0000`; smooth `.4`
  σ1e-4 → `7.9510`; smooth `.2` σ2e-4 conservative `12.0168` vs `13.9794`);
  clean singles/multi/measurement controls accepted; tightened r4–r7 test
  assertions reviewed in `f12e545`: they are exact zero-accept/count
  assertions (no tautological `accepted <= total` / `refused <= 20`
  replacements remain) and pass; remaining non-vacuity assertions/controls
  remain meaningful.
- **L3 refusal clamping and safety flags:** across all independent matrices no
  refusal reported PSLR `>= 6.0` (non-finite/over-gate fitted cases clamp to
  `5.999999999`; honest below-gate refusal values are `< 6.0`), no accepted
  PSLR below `6.0`, no `NonFiniteResult` leak for the non-finite ratio paths,
  all proposal/refusal safety flags (`proposal_only`, `requires_user_review`,
  `auto_apply=false`, `hardware_gate_required=true`, measured/DSP/hardware
  false; refusal `proposal_created=false`, `hardware_write_attempted=false`,
  `auto_apply=false`) held. Extreme inputs (zero traces, `1e308` constant
  traces, huge delta, alternating signs, subnormal `1e-300`, zero measurement
  block, identical measurement blocks, NaN sample, infinite declared SNR)
  returned typed safe proposals/refusals with no panic and no unsafe flags.

## Gates reproduced independently

| Gate | Command | Result |
|---|---|---|
| Frontend install | `cd apps/studio && npm ci --offline` | exit 0; 150 packages, 0 vulnerabilities |
| Frontend tests | `npm test -- --run` + `npx vitest run src/test/accessibility.test.tsx` | **18 files / 186 tests passed**; axe **2/2 passed** |
| Frontend build | `npm run build` | exit 0; 66 modules, Vite build succeeded, chunk-size warning only (`dist` removed) |
| Studio Rust format | `cd apps/studio/src-tauri && cargo fmt --all -- --check` | exit 0 |
| Studio Rust clippy | `cargo clippy --all-targets --offline -- -D warnings` | exit 0 |
| Studio Rust tests | `cargo test --offline` | **96 passed**, 0 failed |
| Root offline CI | `PYTHON_BIN=python3 CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/tmp/zac-studio-target ./scripts/ci.sh` | exit 0; fixtures `73 fixtures, 6 metadata, 26 protocol entries`; Python `Ran 308 tests — OK (skipped=7)`; Rust fmt/clippy clean; workspace **332 passed**, 0 failed |
| Diff whitespace | `git diff --check` | exit 0 |
| Independent probe harness | temporary `/tmp` release crate (removed) | r10 R1 fixed; r9/r8/r7/r6/r5/r4/r3/r2 matrices pass; new edge-sep 0.10–0.11 R1 reproduced deterministically and in sweeps |

## Scope, security, packaging, 4D

- **Changed files in remediation window `f12e545` (+ task-board `2a2fb14`):**
  `crates/zac009-analysis/README.md`,
  `crates/zac009-analysis/src/auto_ta/acoustic.rs`,
  `crates/zac009-analysis/tests/auto_ta_phase4_r10_remediation.rs` (new, 837
  lines / 6 tests),
  `crates/zac009-analysis/tests/auto_ta_phase4_r4/r5/r6/r7_remediation.rs`,
  `docs/architecture/task-board.md`. No changes to `apps/studio/src/**`,
  `apps/studio/src-tauri/**`, contracts/JSON/CSV goldens, screenshots,
  `package.json`/lock, Cargo files/lock, Tauri config/capabilities,
  `python-zac009/**` or `fixtures/**`.
- **No dependency/config/security drift:** no new dependencies, lockfiles,
  plugins, capabilities or permissions; proposal/refusal safety flags
  unchanged; no apply/stage/write action added; contract/golden tests pass.
  Static scan of added analysis source finds no `std::fs`, `std::net`,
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

- **L1 — README sub-0.10 boundary parenthetical overstates the observed
  boundary.** `README.md:598-599` reports "measured accepts appear at offsets
  ~0.01-0.085; 0/20 accepted at 0.09/0.095/0.10/0.11/0.15/0.22/0.35 in the
  review sweep", but independent seeds/geometries still accept below 0.10 at
  0.09/0.095: e.g., delta len64 p=27 sep 0.09 A=0.51 σ=0.001 seed7 → PSLR
  6.298 vs true 5.849 (+0.449); delta len300 p=145 sep 0.09 A=0.51/0.6 σ=0.001
  seeds 4/5 → 7.014/6.334 (true 5.849) and 6.926/6.344 (true 4.437); delta
  len100 p=45 sep 0.09 A=0.51 σ=0.001 uniform splitmix seed →
  6.2766. These remain inside the documented sub-0.10 merged class; only the
  absolute "0/20 at 0.09..." wording is geometry/sweep-specific. Update together
  with the Medium R1 README correction (define fitted vs true offset).
- **L2 — defensive non-finite guard in `residual_coherent_ratio_bound`
  (`acoustic.rs:4143-4157`).** The helper returns `0.0` for non-finite
  primary/residual inputs; this is unreachable through both call sites because
  primary coefficients are finiteness-checked and `candidate_score` rejects
  non-finite coefficients, and the reachable non-finite result (`+inf` from
  `primary_lower <= RESIDUAL_RATIO_EPSILON`) is now fail-closed. Optional
  hardening would make the helper return `INFINITY` on non-finite inputs too,
  but no behavioral defect is reachable from the current API.
- **L3 — legacy clean/noiseless diagnostic fields.** Clean noiseless single
  delta proposals still carry the documented legacy roundoff-level fields
  (`peak_to_sidelobe_ratio_db` ~`313-317 dB`, `second_peak_lag_samples` Some
  e.g. `1.0`/`37.0`, `second_peak_correlation_abs` ~1e-16) rather than `None`;
  this matches the README legacy diagnostic note and contract/golden tests.
  No change required; legacy `None` omission remains permitted by the final
  guard for exact zero legacy second-peak cases.

## Roadmap Phase 4 scope / exit

- **4A analysis foundation:** delivered/verified; no regression.
- **4B Auto EQ:** M1/M2/L2/L6 closure retained; no regression.
- **4C Auto Time Alignment:** r10 non-finite fail-open R1 is fixed and
  verified; r9/r8/r7/r6/r5/r4/r3/r2/clean matrices pass; but **new Medium R1**
  remains: edge-truncated fractional delta absorbed secondaries at true sep
  0.10–0.11 conclusively accepted above the 6 dB gate with accepted PSLR
  overstatement, contradicting README sub-0.10 scope; L1–L3 above.
- **4D hardware characterization:** not performed/authorized; any future real
  measurement/write requires explicit owner authorization with scope, hardware
  gate/baseline, reversible A/B/A tests, write/restore confirmation, operator
  measurements and a separately approved live audio capture adapter.
- **Exit gate P4 offline:** **CHANGES REQUIRED** until R1 (extend/adapt the
  absorbed hidden scan / fail-closed edge fractional geometry so true
  separation >=0.10 edge secondaries cannot be conclusively accepted above
  gate or overstate PSLR, add regressions, update README merged-class scope)
  is fixed. No Blocker/High found; all reproduced gates pass.

## Residual verification limitations

- Independent probes are synthetic (deltas, sinc atoms, sampled Gaussian
  pulses, analytically delayed chirps, deterministic LCG/splitmix uniform and
  Gaussian noise); they are not hardware or real acoustic captures, and
  4D/live audio remains intentionally absent.
- Sweeps are stratified samples, not exhaustive proofs; the exact cited edge
  repros are deterministic and reproducible.
- All generated `node_modules`, `dist`, `src-tauri/gen`, `__pycache__`, `/tmp`
  probe crates/targets and logs were removed; worktree clean apart from this
  report.
