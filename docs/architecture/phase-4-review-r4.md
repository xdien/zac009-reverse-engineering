# ZAC Studio — Phase 4 Independent Re-Review r4 (P4-12)

- **Branch / HEAD:** `feat/zac-studio-p4-review-r4` at `073f3a2`
  (`docs: complete residual acoustic gating and start Phase 4 re-review r4`);
  worktree clean at start and at report time apart from this report.
- **Review scope:** Phase 4 r3 remediation window `046ed0a..073f3a2`
  (`a7d4ce0` analysis fix, `7cb77c6`/`073f3a2` task-board docs), reviewed
  independently against `docs/architecture/phase-4-review-r3.md` and the r2/r3
  findings. Prior remediation reports/task-board claims were not treated as
  evidence. Wider Phase 4 scope was rechecked for scope/security regression.
- **Out of scope / not performed:** 4D hardware characterization; H1/H2/H3
  remain NOT_REQUESTED/unauthorized. No hardware, HID, USB, UART, audio
  capture/playback, `/dev/hidraw*`, device node, or network installs were used.
- **Reviewer:** independent QA/reviewer; only
  `docs/architecture/phase-4-review-r4.md` was written.
- **Environment:** offline Linux host, Node `v22.23.4`, npm `10.9.9`,
  rustc/cargo `1.100.1`; `CARGO_TARGET_DIR=/tmp/zac-studio-target`;
  frontend commands run with `npm ci --offline`. Temporary `node_modules`,
  `dist/`, `src-tauri/gen/`, independent `/tmp` probe crate and logs were
  removed.
- **Date:** 2026-12-28.

## Verdict: **CHANGES REQUIRED** — Phase 4 offline exit gate not accepted

No **Blocker** or **High** defect was found (no hardware/security path, no
fabricated ACK/readback/audio claim). The residual-model rewrite fixes the
exact r3 noiseless multi-tap repros, the r2 `sep=1` clean/small-noise matrix,
and the deterministic r3 amplitude-0.1 noise-cliff seed, and all reproduced
gates pass (186 FE tests, 96 Studio Rust, 289 workspace Rust, 308 Python
skipped=7, fixtures 73/6/26, axe assertions pass, diff clean). However
**R1 (Medium, blocking) remains open** in two new well-defined forms:

1. the 3.5-sigma residual sample gate plus the freely refined fractional
   single-arrival fit absorbs above-gate secondary taps under noise (including
   moderate noise SNR ~25-30 dB and Gaussian noise), then reports a conclusive
   proposal with a noise-floor PSLR of 17-24 dB and a blended fractional lag;
2. fractionally shifted integer-separated multi-taps bypass the 6 dB gate
   clean/noiseless because the integer-lag residual projection lets the
   fractional-main mismatch and secondary residual interfere destructively
   (e.g. a half-sample-shifted `[1, 0.9]` or `[1, 1.0]` pair is accepted at
   `6.25`/`6.31` dB despite true ratios `0.92`/`0` dB).

A measurement-block chirp multi-tap (`[1, 0.6]`) is likewise accepted at
`7.33` dB despite a true `4.44` dB ratio. The README claims that the integer
fallback is "conservative for half/three-quarter-sample overlaps", that the
noise-uncertainty bound keeps near-threshold noisy multi-arrivals conservative,
and that noisy multi-taps are reported "noise-limited rather than resolved" are
not true for these cases.

- **R1 (Medium): STILL OPEN / blocking** — residual noise-gating and
  fractional-fit absorption false-accept above-gate multi-taps (noise,
  near-threshold, measurement-block).
- **R2 (Medium): OPEN / blocking** — fractional-offset integer-separated
  multi-taps false-accept clean/noiseless via destructive residual interference
  (contradicts the new README conservative-overlap claim).
- **R3 (Low, non-blocking):** conservative false refusals of pure single
  arrivals from Gaussian noise tails and one-sided clean-reference noise.
- **R4 (Low, non-blocking):** sub-sample fractional-overlap/narrowband merged
  arrivals report single-arrival PSLR (resolution-limit class) with incomplete
  wording, and `second_peak_correlation_abs` semantics drifted without doc/field
  update.
- **Prior R2–R5 and M1/M2/L1/L2/L4–L7 closure retained**; L3/L8 residuals
  unchanged.

## Gates reproduced independently

| Gate | Command | Result |
|---|---|---|
| Frontend install | `cd apps/studio && npm ci --offline` | 150 packages added, 0 vulnerabilities |
| Frontend tests | `npm test -- --run` | **18 files, 186 tests passed**, 0 failed (~19 s); includes axe-core accessibility suite (`src/test/accessibility.test.tsx`) |
| Frontend build | `npm run build` | `tsc --noEmit` + Vite build OK; `dist` JS 579.60 kB (gzip 151.84 kB), >500 kB chunk warning unchanged |
| Studio Rust format | `cd apps/studio/src-tauri && cargo fmt --all -- --check` | exit 0 |
| Studio Rust clippy | `cargo clippy --all-targets --offline -- -D warnings` | exit 0 |
| Studio Rust tests | `cargo test --offline` | **96 passed**, 0 failed |
| Root offline CI | `PYTHON_BIN=python3 CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/tmp/zac-studio-target ./scripts/ci.sh` | exit 0; fixtures `73 fixtures, 6 metadata, 26 protocol entries`; Python `Ran 308 tests — OK (skipped=7)`; workspace Rust **289 passed** |
| Diff whitespace | `git diff --check` | exit 0 |
| Independent acoustic probe harness | temporary `/tmp` crate with path dependency to `crates/zac009-analysis` (own CLI signal/noise/block generator, not worker tests; removed) | r2/r3 exact repros fixed; R1 noise/fractional/measurement bypasses reproduced (details below) |

## R1 (Medium, blocking) — residual noise gate + fractional single-arrival absorption false-accepts above-gate multi-taps under noise

- **Location:** `crates/zac009-analysis/src/auto_ta/acoustic.rs`:
  `fit_single_arrival_residual` residual noise gate `:2314-2350`;
  `structured_ratio`/`total_ratio` `:2356-2367`; fractional delay refinement
  and single-arrival branch selection `:2618-2638`; integer fallback
  `:2690-2712`; conservative margin `:2750-2765`.
- **What the remediation did fix (independently reproduced):**
  - Exact r3 suite, `len=300`, `center=128` (or 150), reference
    `delta=1`, speaker primary lag 5 plus secondary lag 4/3, noiseless:
    `[1,0.52,0.15]` → `AmbiguousPeak 5.333 dB`; `[1,0.51,0.11]` → `5.651`;
    `[1,0.90,0.19]` → `0.726`; `[1,0.52,0.50]` → `2.837`;
    `[1,0.60,0.50]` → `2.147` (all refused, honest combined ratios);
    `[1,0.40,0.20]` → proposal `lag 5.0`, `PSLR 6.990 dB` (true
    `sqrt(0.4²+0.2²)=6.990`), second lag 4, separation 1, conclusive.
  - r2 `sep=1` matrix `A ∈ {0.40,0.50,0.501,0.51,0.52,0.53,0.54}` with
    zero and `1e-4` uniform noise: `≤0.50` accepted with honest
    `7.959/6.021` dB; `0.51..0.54` refused `AmbiguousPeak` honestly;
    `A=0.502` refused 12/12 at `±0.01..0.02` noise with `len=300`
    (near-boundary caveat in R1 noise bullets below).
  - Deterministic r3 seed-7/seed-24 amplitude-0.1 noise cliff
    (`[1, 0.51]`, uniform noise): refused `AmbiguousPeak 5.571 dB`; the
    matching pure noisy single arrival is accepted with honest noise-limited
    `21.737 dB`, no second lag.
  - Clean integer multi-taps: `[1,1]` sep 1..12 both sides refused `0.000 dB`;
    `[1,0.51]` sep 1..12 both sides refused `5.849 dB`; `[1,0.4]` sep 1..12
    both sides accepted `7.959 dB` with correct integer primary lag 5 and
    second lag at the secondary; multiple shoulders `[0.3,0.3,0.2]` →
    `6.576 dB`, `[0.3,-0.3]` → `7.447 dB`, `[0.2,0.2,0.2,0.2]` → `7.959 dB`
    (honest `sqrt(sum a²)`); stronger secondary `[1, 2.0]` flips primary to
    lag 4 at honest `6.021 dB`.
  - Sample-rate invariance (`44.1/48/96/192 kHz`): identical sample-domain
    lag/PSLR, `delay_ms` scales with rate.
  - Clean narrowband single arrivals (`sinc` bw `0.25/0.125/0.0625`, offsets
    `0/0.25/0.5/0.75`) accepted with accurate lag and finite PSLR
    `31.15-31.17 / 25.16-25.40 / 17.72-17.77 dB`; clean Gaussian singles
    accepted; clean single delta preserves legacy diagnostics; `sigma=0.5`
    half-sample Gaussian refused `2.204 dB`; clean measurement-block delta /
    noise / chirp single shifts accepted (`PSLR 158.9 / 11.674 / 6.715 dB`).
- **Remaining defect — exact repros (independent probe, default config
  `AutoTaConfig`, `len=300`, `center=150`, reference `delta[150]=1`,
  speaker `delta[145]=1` + `0.51·delta[146]`; deterministic uniform noise
  using the test-helper LCG, amplitude 0.08, speaker seed 1 / reference seed
  48):**
  - True combined secondary/primary ratio is `0.51` = **5.849 dB** (< 6 dB
    gate), so policy requires `AmbiguousPeak`.
  - Actual: **PROPOSAL**, `conclusive=true`, `lag=4.737143` (blended
    fractional; primary is integer 5), `peak_to_sidelobe_ratio_db=23.832`,
    `second_peak_lag_samples=None`, `second_peak_correlation_abs=0.0`,
    `peak_corr=0.6283`, trace SNR `27.48/26.29 dB`.
  - Same bypass at other lengths/noise/seeds:
    - `len=64`, `center=32`, `[1, 0.51]`, uniform noise 0.08, speaker seed 2 /
      ref 85 → PROPOSAL `lag=4.695920`, `PSLR=23.843`, no second lag,
      `peak_corr=0.846432`, SNR `27.02/26.69`.
    - `len=64`, uniform noise 0.10, `[1, 1.0]` (true **0 dB**), seed 2/ref 85
      → PROPOSAL `lag=4.412109`, `PSLR=22.153`, no second lag, SNR
      `25.19/25.13`.
    - `len=100`, `center=50`, Gaussian noise `sigma=0.05`, `[1, 0.51]`,
      speaker seed 1 / ref 48 → PROPOSAL `lag=4.748140`, `PSLR=23.640`,
      no second lag, SNR `25.85/27.63`.
    - `len=100`, Gaussian `sigma=0.08`, `[1, 1.0]` (true 0 dB), seed 1/ref 48
      → PROPOSAL `lag=4.520741`, `PSLR=19.576`, SNR `21.66/23.76`.
    - Across 12 distinct seeds: uniform noise 0.08 / `len=64` / `A=0.51`
      gave 7/12 proposals, `len=64` / `A=1.0` / noise 0.10 gave 8/12,
      `len=300` / `A=0.51` / noise 0.08 gave 7/12; Gaussian `sigma=0.05` /
      `len=100` / `A=0.51` gave 5/12; Gaussian `sigma=0.08` / `len=100` /
      `A=1.0` gave 7/12.
  - Even small noise perturbs near-threshold above-gate cases across the gate
    with insufficient margin: uniform noise 0.005 / `len=300` / `A=0.502`
    (true `5.986 dB`) seed 91/ref 3378 → PROPOSAL `PSLR=6.148`; uniform 0.02 /
    `A=0.51` seed 169/ref 6264 → `PSLR=6.587`; uniform 0.05 / `A=0.51` seed
    91/ref 3378 → `PSLR=7.720` (all reported `lag=5.0`, second lag 4, but
    ratio above gate vs true 5.85/5.99 dB).
  - Measurement blocks: `len=128` chirp (`500→16000 Hz`, amplitude 0.8),
    reference output shifted 10, speaker output shifted 5 plus `0.6 × shift 6`
    → PROPOSAL `lag=5`, `PSLR=7.326` (true ratio 0.6 = 4.437 dB); with `A=0.51`
    → PROPOSAL `PSLR=7.983` (true 5.849 dB). The single-tap chirp control is
    `PSLR=6.715`; adding the secondary *improved* reported PSLR.
- **Root cause:** the single-arrival fractional fit uses a mildly refined
  fractional lag that can drift up to ±0.5 sample toward an adjacent tap and
  absorb most of it (e.g. `lag=4.79` for tap positions 5 and 4). The leftover
  residual is concentrated in one or two samples; the 3.5-sigma per-sample gate
  zeroes those samples, yielding `structured_ratio ≈ 0` and
  `is_single_arrival = true`. The report then falls back to the per-sample
  noise floor (`noise_floor_ratio ≈ 0.05-0.08` → `19-24 dB` at SNR 21-27 dB),
  reports a blended fractional lag, and marks `conclusive=true`. The
  `conservative_ratio = gate_ratio + 2·gate_noise_floor` check cannot rescue
  this because the measured `structured_ratio` was already driven near zero,
  and for near-threshold taps the 2× margin is smaller than the noise-induced
  downward bias of the one-sample residual ratio. In the measurement-block
  path `noise_rel_peak` is forced to 0 (`:1995-2008`), so the noise gate is not
  the cause there; deconvolution residual artifacts and the single-arrival
  absorption/fit selection produce the inflated ratio instead.
- **Minimal fix (suggested):**
  1. Do not select the single-arrival branch or zero residual samples with a
     hard per-sample 3.5-sigma gate. Compute structured residual energy from the
     ungated L2 residual (or a statistically calibrated noise-energy subtraction
     with an explicit upper confidence bound over the observation window), and
     refuse `AmbiguousPeak` whenever the conservative upper bound on the
     residual ratio exceeds the gate.
  2. When the fractional single-arrival fit is used, bound the lag-absorption
     drift/uncertainty (e.g. evaluate the residual over both the integer-lag
     model and the fractional model, or over the ±0.5-lag worst case) and treat
     a single concentrated residual sample as potentially coherent rather than
     noise unless its amplitude is consistent with the trace noise model.
  3. Apply the conservative refusal margin to the noise-induced *decrease* in
     the measured ratio (e.g. use ratio + k·sigma with k covering several
     standard deviations of the residual noise covariance, not 2× per-sample
     noise RMS), and require the noise-limited PSLR itself to exceed the gate
     with margin before accepting a noise-limited single-arrival proposal.
  4. Do not treat deconvolved measurement-block artifacts as zero-noise;
     apply the same noise-aware conservative residual test (or conservatively
     refuse when deconvolution residual structure is comparable to the gate).
  5. Add regression tests beyond the worker matrix: uniform/Gaussian noise
     over multiple seeds and trace lengths 48-300 at SNR 20-30 dB for integer
     `[1, A]` with `A ≥ 0.502`, near-threshold `A=0.502..0.51` with small
     noise, and measurement-block chirp/noise multi-taps (`[1, 0.6]`,
     `[1, 0.9]`, `[1, 1.0]`); require refusal with honest PSLR, no blended
     fractional lag, and no `conclusive=true` proposal.

## R2 (Medium, blocking) — fractional-offset integer-separated multi-taps bypass gate clean/noiseless via destructive integer-lag residual interference

- **Location:** `crates/zac009-analysis/src/auto_ta/acoustic.rs`:
  integer fallback `:2690-2712`; integer shift construction `:2210-2216`;
  residual ratio `:2326-2367`; README claims
  `crates/zac009-analysis/README.md:450-458`.
- **Exact repros (independent probe, default config, `len=300`,
  `center=150`, reference `delta[150]=1`, speaker =
  `sinc(n-(150-(5+off))) + A·sinc(n-(150-(4+off)))`, i.e. a two-tap
  `[1, A]` response with integer separation 1 shifted by fractional `off`
  samples; no noise, both traces synthetic exact):**
  - `off=0.5`, `A=0.9` (true secondary ratio 0.9 = **0.915 dB**):
    **PROPOSAL**, `lag=5.000000`, `PSLR=6.251 dB`, second lag 6, conclusive.
  - `off=0.5`, `A=1.0` (true **0 dB**): **PROPOSAL**, `lag=5.000000`,
    `PSLR=6.313 dB`, conclusive.
  - `off=-0.5`, `A=1.0`: **PROPOSAL**, `lag=4.000000`, `PSLR=6.313 dB`.
  - `off=0.4`, `A=0.9` (true 0.915 dB): **PROPOSAL** `PSLR=6.301 dB`,
    `lag=5.0`; `off=0.4`, `A=0.51` (true 5.849 dB): `PSLR=6.480 dB`.
  - `off=0.1`, `A=0.6` (true **4.437 dB**): **PROPOSAL** `PSLR=6.282 dB`,
    `lag=5.0`.
  - `off=0.01`, `A=0.51` (true 5.849 dB): **PROPOSAL** `PSLR=6.062 dB`.
  - `off=0.05`, `A=0.52` → `6.705 dB`; `off=0.2`, `A=0.8` (true 1.938 dB)
    refused 5.209, but `off=0.3`, `A=0.8` accepted 6.303.
  - Offsets `0.6-0.9` are mostly refused and negative offsets are mostly
    refused except the `-0.5` strong-secondary cases, showing the result is
    sign/interference-dependent rather than a safe conservative bound.
  - README claim `:453` "the integer-lag residual fallback is conservative for
    half/three-quarter-sample overlaps" is contradicted by `off=±0.5`
    `A=0.9/1.0`; the `near-integer ... about 0.25 sample` wording `:454-456`
    understates that `0.01-0.1` already flips `A=0.51/0.52/0.6`.
- **Root cause:** for multi-arrival paths the code fits one *integer-shifted*
  delta-like reference to the channel. When the true response is a
  fractionally shifted pair, the residual vector contains both the intrinsic
  fractional-shift mismatch of the main arrival and the secondary residual.
  Their inner product can be negative (destructive interference), so total
  residual energy — and thus the reported ratio — is smaller than the true
  secondary/main ratio. The gate trusts this residual ratio without bounding
  the cross term or evaluating alternative integer lags/fractional fits.
- **Minimal fix (suggested):**
  1. Compute a conservative residual ratio for fractional/overlapping inputs,
     e.g. bound the ratio using the fractional-arrival residual plus secondary
     candidate energy orthogonalized against the main (or take the worst-case
     residual over both adjacent integer lags and the fractional fit) so
     destructive cross terms cannot reduce the estimate below the true
     two-arrival ratio.
  2. Alternatively detect a fractional main arrival (fractional fit residual
     small) and then fit a two-arrival model or evaluate the integer-lag
     residual only after removing the fractional main component; refuse when
     either candidate secondary ratio is at/above the gate.
  3. Add regression tests for two-tap fractional shifts: `[1, A]` with
     `A ∈ {0.51, 0.52, 0.6, 0.9, 1.0}`, `off ∈ {0.01, 0.05, 0.1, 0.25, 0.4,
     0.5}` and both signs, plus 3-tap fractional variants and measurement-block
     chirp multi-taps; require refusal with honest PSLR whenever the true
     combined ratio ≥ gate and no blended/midpoint integer lag on equal-tap
     cases.

## R3 (Low, non-blocking) — conservative false refusals of pure single arrivals under noise

- **Location:** `crates/zac009-analysis/src/auto_ta/acoustic.rs`:
  noise gate computation `:2302-2324`, residual energy loop `:2326-2350`,
  conservative margin `:2750-2765`.
- **Repros (pure single arrival, reference `delta` at center, speaker `delta`
  at center-5, no secondary):**
  - Gaussian noise `sigma=0.08`, `len=100`, speaker seed 18 / ref 677
    (distinct seeds): **REFUSED `AmbiguousPeak 4.218 dB`** despite no
    secondary (SNR ~22 dB); `len=300`, `sigma=0.05`, same seeds → refused
    `5.476 dB`.
  - One-sided noise with an exactly-zero clean reference: `len=300`, clean
    reference `delta[150]`, speaker `delta[145]` + uniform noise 0.05 seed
    5/ref 196 → **REFUSED `AmbiguousPeak 5.050 dB`**; `len=64`/`len=100`,
    uniform noise 0.08 → refused `5.911`/`4.877 dB`. With a reference whose
    outside-window samples are tiny non-zero (`sinc` tails ~1e-16, estimated
    SNR ~323 dB) the same channel noise is gated and accepted; behavior is
    representation-sensitive because `noise_gate_applicable` requires both
    `noise_energy_fraction > 0` (`:2318-2319`).
- **Root cause:** Gaussian tail samples above 3.5 sigma are counted as
  structured residual; the conservative margin then refuses pure noise.
  For exact-zero noiseless reference traces, `noise_gate_applicable` is false
  (`gate_threshold = 0`), so all channel-noise samples are counted as
  structured residual and refused as ambiguous. Direction is conservative
  (no false proposal), hence Low, but it contradicts README `:406-418`
  "noise floor used soundly / noise-limited" wording.
- **Minimal fix:** compute residual noise variance from each trace
  independently (one side may be zero) and gate only when a noise floor is
  actually measurable; replace the hard per-sample 3.5-sigma zeroing with an
  L2 noise-energy consistency/hypothesis test that accounts for the number of
  samples and Gaussian tails, and do not add a 2× per-sample margin to a
  residual that is statistically indistinguishable from noise.

## R4 (Low, non-blocking) — resolution-limit merged arrivals / field semantics

- **Sub-sample overlaps merged as high-PSLR single arrival:** `len=300`,
  reference `delta[150]`, speaker main delay 5 plus secondary at fractional
  separation: `sep=0.25, A=1.0` (true secondary amplitude 1.0, equal
  amplitude) → PROPOSAL `lag=4.887330`, `PSLR=32.358 dB`, `second_lag=4`,
  conclusive; `sep=0.5, A=1.0` → `PSLR=6.546 dB`, `lag=5`; `sep=0.75,
  A=0.51` → `PSLR=7.499 dB`. `SINGLE_ARRIVAL_RESIDUAL_TOLERANCE = 0.03`
  (`:50`, `:2638`) absorbs near-collinear sub-sample arrivals as a fractional
  single arrival; the reported PSLR is relative to the single-arrival model,
  not the secondary tap ratio. Narrowband clean multi-taps at 1-sample
  separation (`sinc` bw 0.25/0.125/0.0625, `A=0.6`: PSLR `31.39/25.20/17.72
  dB`; Gaussian `sigma=1.5, A=0.6`: `15.18 dB`) likewise fall under the
  documented correlation-main-lobe resolution limit. README `:441-449` says
  "equal arrivals" and `:454` says "about 0.25 sample"; broaden wording to
  unequal/secondary amplitudes and state the reported PSLR is model-relative
  in merged-resolution cases. This matches the r3 residual-Low resolution
  class rather than the R1/R2 false-confidence bypasses above.
- **Field semantics drift:** `AcousticRepeatEstimate::second_peak_correlation_abs`
  doc `:1114-1116` says "Magnitude of the worst non-primary correlation peak"
  and the legacy branch reports correlation magnitude (e.g. `[1,0.4]` clean
  delta `0.371391` at 0.928 peak), while non-legacy branches report the
  normalized residual amplitude (e.g. noisy/multi-tap cases). JSON/CSV shape
  is unchanged, so this is a Low doc/semantic-consistency residual; update the
  field doc/README or normalize units in a schema-aware follow-up.

## Prior findings closure verification

- **r3 R2–R5 closure retained (no regression):** remediation window changes
  only `crates/zac009-analysis/README.md`,
  `crates/zac009-analysis/src/auto_ta/acoustic.rs`,
  `crates/zac009-analysis/tests/auto_ta_acoustic.rs` and
  `docs/architecture/task-board.md` (`git diff --stat 046ed0a..HEAD`). No
  changes to `apps/studio/src/**`, `apps/studio/src-tauri/**`,
  `apps/studio/contracts/**`, screenshots, `package.json`/lock,
  `Cargo.lock`, Tauri config/capabilities, `python-zac009/**` or `fixtures/**`.
  FE 186 and Studio 96 tests (including R2 stale-README/contract goldens,
  R3 noiseless-floor boundary, R4 resolution-limit docs, R5 reference-drift
  diagnostics and contract tests) all pass; independent probes confirm the
  r3 R3 boundary (9 required outside-window samples; `noiseless_floor_assumed`
  not exported) and R5 reference drift behavior unchanged.
- **Contract/JSON shape:** unchanged; all contract goldens pass; no contract
  files changed. `git diff --check` clean.
- **No dependency/config drift:** no dependencies or lockfiles changed; no
  new plugins/capabilities/permissions; workspace `unsafe_code = "forbid"`
  unchanged.
- **No hidden hardware/fs/network/audio paths:** static scan of changed
  `acoustic.rs` and wider analysis/Studio scope finds no `std::fs`, `std::net`,
  `std::process`/`Command`, hidraw/hidapi/cpal/alsa, sockets, `File::open` or
  `/dev/` device access; probe/CI used no device nodes or network installs.
- **Proposal safety flags unchanged:** proposals still carry
  `proposal_only=true`, `requires_user_review=true`, `auto_apply=false`,
  `hardware_write_attempted=false`; refusals carry
  `proposal_created=false`, `hardware_write_attempted=false`,
  `auto_apply=false`; no apply/stage/write action added.
- **Docs/review claims:** r3 README limits note added, but the new claims at
  `crates/zac009-analysis/README.md:453` (half/three-quarter fallback
  conservative), `:459-463` (noise margin keeps near-threshold multi-arrivals
  conservative) and `:464-468` (noise-limited rather than resolved) are not
  truthful for the R1/R2 repros; they must be corrected when the fix lands.
  The deterministic amplitude-0.1 seed-7/24 noise-cliff case itself reproduces
  the refusal, but the general claim does not.
- **Screenshots / packaging / 4D:** screenshots unchanged (54 PNG files, 54
  README rows, 16 current Analysis + 38 historical Phase 3 per retained
  inventory); no UI changed in this window. Packaging notes (`apps/studio/README.md`
  `:1034`, `:1147-1190`) remain honest: Linux debug `.deb` documented, no
  Windows/macOS/signed/release packaging claimed; full `.deb` rebuild was not
  attempted this review (config unchanged). 4D hardware characterization and
  H1/H2/H3 remain NOT_REQUESTED/unauthorized; no ACK, RAM readback, measured
  audio effect or verified EEPROM persistence is claimed.
- **Task-board nit:** P4-11 cites remediation-branch commit `f0abdeb`; the
  integrated commit on this branch is `a7d4ce0` (docs-only metadata; not
  modified by reviewer).

## Roadmap Phase 4 scope / exit and 4D

- **4A (analysis foundation):** delivered/verified; no regression.
- **4B (Auto EQ):** M1/M2/L2/L6 closure retained; no regression found.
- **4C (Auto Time Alignment):** r3 closure retained for clean integer taps,
  clean narrowband singles, equal-peak refusals and noiseless honest ratios,
  but **R1 remains open** for noise-gated/fractional absorption and **R2**
  remains open for fractional-offset multi-taps (plus R3/R4 Low residuals).
- **4D (hardware characterization):** **not performed and not authorized**
  (H1/H2/H3 NOT_REQUESTED). Before any real measurement/write the owner must
  explicitly authorize exact scope and provide the hardware gate/baseline,
  single-variable reversible A/B/A tests, write/restore confirmation, operator
  measurements, and a separately approved live audio capture adapter with
  calibrated mic/SPL chain and real latency/drift data; Windows/macOS
  packaging remains future work. No ACK, RAM readback, measured audio effect
  or verified EEPROM persistence equivalence is claimed anywhere.
- **Exit gate P4 offline:** **CHANGES REQUIRED** until R1/R2 false-acceptance
  paths are fixed, regression-tested, and the README conservative/noise
  claims are corrected. No Blocker/High found; all other gates pass; prior
  M1/M2 and R2–R5 closure retained.

## Residual verification limitations

- Independent acoustic probes are synthetic (delta, ideal bandlimited/shifted
  deltas, windowed-sinc and Gaussian pulses, uniform/Gaussian deterministic
  noise, shifts, and synthetic chirp/noise measurement blocks); they are not
  hardware or real acoustic captures, and 4D/live audio remains intentionally
  absent.
- axe-core assertions ran inside `npm test -- --run` (0 violations asserted in
  the existing accessibility suite); `color-contrast` remains disabled in
  jsdom and no real WebView/browser E2E was rerun beyond r3's Xvfb capture
  verification (UI unchanged).
- Full `.deb` packaging smoke and Windows/macOS packaging were not verified in
  this re-review (host disk-quota constraint; config unchanged).
