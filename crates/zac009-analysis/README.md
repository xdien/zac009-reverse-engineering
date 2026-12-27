# `zac009-analysis` — Phase 4A/4B offline measurement analysis and Auto EQ

Pure `std`-only Rust library (no external crates, `unsafe_code = "forbid"`)
for offline measurement/DSP analysis in ZAC Studio. It has **no** filesystem,
network, audio-device, HID, USB or UART access and **no** UI/Tauri dependency.
Every entry point works on caller-supplied values, `&[f64]`, `&[u8]` or `&str`.

## Scope (Phase 4A, P4-01)

| Module | Responsibility |
|---|---|
| `peq_response` | Shared nominal RBJ peaking-biquad model (`H(e^{jw})`, dB, phase), bandwidth/Q mapping, cascade, frequency grids. The simulator re-exports this module, so one implementation serves both crates. |
| `grid` | Deterministic log-spaced frequency grids, validation, monotonic/dedupe helpers, log-frequency linear dB interpolation. |
| `units` | Validated dB/linear magnitude, phase degree/radian and Hz-to-rad/sample conversions. |
| `fft` | Deterministic radix-2 FFT/IFFT with explicit zero-pad/truncate policy and metadata; bounded input size. |
| `window` | Periodic Rectangular/Hann/Hamming/Blackman-Harris windows with coherent gain and ENBW metadata; one-sided magnitude/dB spectrum. |
| `transfer` | Regularized FFT transfer-function/impulse-response estimation from equal-length, same-rate input/output blocks; diagnostics; multi-frame magnitude-squared coherence. |
| `wav` | Pure-byte RIFF/WAVE validation and decoding for 16/24/32-bit PCM and 32-bit IEEE float, mono/multichannel. |
| `measurement` | Typed measurement/metadata model and strict CSV import from `&str`/bytes with declared units. |
| `auto_eq` | Phase 4B deterministic offline Auto EQ optimizer: validated inputs, editable target, constrained greedy/coordinate PEQ proposal, baseline-vs-proposal metrics, residual/rejected reasons, uncertainty summary, deterministic JSON/CSV export. **Proposal only; never applied.** |

## Evidence and label limits

- The PEQ response is the documented **INFERRED_NOMINAL_MODEL** (standard RBJ
  peaking EQ, `Q = sqrt(2^N) / (2^N - 1)`, raw bandwidth candidate
  `oct = round(raw*0.01 + 0.05, 4)`, configurable `sample_rate_hz` defaulting
  to 48 kHz). It is always labeled `nominal-unmeasured` with `measured = false`
  and is **never** a measured, calibrated or hardware-verified response.
  Sample rate, exact DSP topology/Q and full operating range remain inferred;
  runtime PEQ evidence is limited to H3 Bank04 block2 r17 (TEST-010/012/013).
- Transfer responses and coherence are **relative, uncalibrated** estimates
  from the provided blocks (`calibrated_spl = false`). They are not calibrated
  SPL and not absolute accuracy claims. Single-frame transfer diagnostics
  report `coherence: None` because coherence cannot be estimated truthfully
  from one input/output pair; use `estimate_coherence` with >= 2 frame pairs.
- Imported WAV/CSV levels are uncalibrated/relative. CSV metadata such as
  `mic:`/`calibration:` is recorded as text only; `spl_calibrated` is always
  `false` and warnings state that calibration metadata was not validated.
- Unsupported/compressed WAV encodings, malformed headers/chunks, non-finite
  values, duplicate/non-monotonic frequencies, undeclared/unsupported CSV units
  and out-of-range parameters return typed errors. Values are never silently
  clamped or extrapolated.

## Numerical algorithms and limits

- **PEQ validation/stability:** positive finite sample rate, positive finite
  frequencies `<= fs/2`, center `< fs/2`, finite gain, positive finite Q or
  octave bandwidth `(0, 64]`, raw bandwidth integer `0..=65535`. Extreme gains
  whose coefficients overflow finite `f64` return `ModelOverflow` instead of
  NaN/Inf. `freq == Nyquist` is allowed for the query frequency; `center ==
  Nyquist` is rejected. Cascade validates all bands even for an empty
  frequency slice; empty band lists produce unity complex / `0.0` dB.
- **FFT:** radix-2 Cooley-Tukey in `f64` with a hard maximum transform length
  `MAX_FFT_LENGTH = 2^22`. Arbitrary length inputs use an explicit
  `FftLengthPolicy`: `ZeroPad` to the next power of two or `Truncate` to the
  previous power of two (trailing samples are still checked for finiteness).
  `IFFT` divides by `N`. Empty, non-power-of-two (core), oversized or
  non-finite inputs return `SignalError`.
- **Windows/spectrum:** periodic windows (`Hann = 0.5 - 0.5 cos(2*pi*n/N)`,
  etc.). A single-sample window is defined as `[1.0]`. One-sided magnitudes
  normalize a bin-centered sinusoid of amplitude `A` to `A` using coherent
  gain (DC/Nyquist by `1/sum(w)`, interior bins by `2/sum(w)`); zero magnitude
  maps to `-inf` dB. This is relative amplitude, not SPL.
- **Transfer:** `H[k] = Y[k] conj(X[k]) / (|X[k]|^2 + lambda)` with `lambda =
  absolute_regularization + relative_regularization * max_k |X[k]|^2`.
  Default `fft_length` is the next power of two of `2 * input_len` (room for
  impulse response without circular wrap for typical cases); callers can set an
  explicit power-of-two `>= input_len`. Zero denominators force `H[k] = 0`
  with diagnostic flags rather than NaN/Inf; input RMS at or below
  `min_input_rms` is rejected (`LowInputEnergy`). Impulse response is the
  circular IFFT of `H` (flagged `CircularImpulseResponse`). Coherence is
  Welch-style without overlap over >= 2 equal-length frame pairs, biased for
  small frame counts and clamped to `[0, 1]` only against rounding.
- **WAV:** supports PCM 16/24/32-bit little-endian and 32-bit IEEE float,
  1..=64 channels, strict exact RIFF size, bounds/padding checks, `fmt `
  consistency (block align/byte rate), data alignment, frame cap 8,000,000 and
  16 MiB byte cap. Integer PCM normalizes by `2^(bits-1)` to `[-1, 1)`;
  float samples are kept raw (never clamped) and must be finite; values outside
  `[-1, 1]` produce a warning. Samples are interleaved frame-major; use
  `WavFile::channel(index)` to extract one channel. `WavFile.calibrated_spl` is
  always `false`.
- **CSV:** UTF-8 (optional BOM), 4 MiB/100,000-row caps. Optional metadata
  lines before the header use `# key: value` with keys `source`, `provenance`,
  `sample_rate_hz`, `mic`, `calibration` (other `#` lines without `:` are
  plain comments). Header requires `frequency_hz`, exactly one of
  `magnitude_db`/`magnitude_linear`, and optionally one of
  `phase_deg`/`phase_rad` (columns may be in any order; units are declared in
  the column name, unsupported unit names are rejected). Data rows must be
  non-empty, finite, strictly ascending in frequency, with no interior blank
  rows; when `sample_rate_hz` is declared, frequencies must be `<= fs/2`.
  `Measurement::magnitude_db()`/`phase_radians()` convert to canonical units;
  `metadata.spl_calibrated` is always `false`.

## Acquisition adapter boundary (Phase 4A)

No capture implementation exists in this phase and no live microphone,
playback, audio device or network path is touched. A future acquisition
adapter (desktop `cpal` or mobile adapter, selected/validated separately under
owner approval) is expected to be a **separate layer** that only produces:

- calibrated-out false raw sample blocks with explicit `sample_rate_hz`,
  channel layout and finite-sample validation suitable for `transfer` and
  `wav::WavFile`-like buffers; and/or
- `Measurement`-shaped frequency/level data with explicit units and mic/SPL
  calibration metadata.

Analysis code must not depend on capture types, and live captures must not be
labeled calibrated SPL unless a real calibration chain is supplied and
validated. Phase 4A accepts only imported/offline data.

## Phase 4B Auto EQ optimizer (`auto_eq`)

`optimize_auto_eq(&AutoEqInput) -> AutoEqResult` is a pure, deterministic
offline planner. It returns either `AutoEqResult::Proposal(Box<AutoEqProposal>)`
or `AutoEqResult::Refused(AutoEqRefusal)` with typed `RefusalReason`s; it never
panics, never fabricates a fit and never encodes/queues/applies a device write.
There is no filesystem, network, audio-device, capture/playback or UI path in
this module.

### Inputs, validation and labels

- `AutoEqInput` is fully explicit: `channel_label: Option<String>` (one channel
  per call; UIs may call per channel), `sample_rate_hz` (required; no hidden
  sample-rate default), `MeasurementInput`, `TargetSpec`, `grid_hz`,
  `AutoEqConstraints` and optional per-grid `weights` (`None` resolves to
  uniform `1.0` and is recorded as such in the proposal).
- `MeasurementInput` holds one or more `MeasurementPosition`s plus
  `MeasurementFlags` and an explicit `PositionAveraging` strategy:
  `ArithmeticDb` (arithmetic mean of dB values) or `PowerEnergy`
  (`10*log10(mean(10^(dB/10)))`). Multi-position inputs must share an identical
  frequency grid, and either all positions supply `uncertainty_db` or none do;
  otherwise optimization is refused (`IncompatiblePositionGrids`,
  `IncompatibleUncertaintyAcrossPositions`), never silently averaged.
  Combined uncertainty is `sqrt(sum_i u_i^2) / n` (documented approximation,
  not a statistical guarantee). `MeasurementPosition::from_measurement_db`
  adapts an imported `Measurement` only when it is declared in dB; linear units
  are refused rather than silently converted.
- `TargetSpec` supports `TargetCurve::PerGrid { values_db }` or editable
  `TargetCurve::ControlPoints { frequencies_hz, values_db }` interpolated
  linearly in log10-frequency (no extrapolation). `TargetSource::UserEdited`
  records `overrides_global_target = true`; the proposal returns target source,
  label, control points (if any), grid frequencies and evaluated `target_db`, so
  overrides are never hidden.
- Validation refuses (with typed reasons) clipping, low-SNR/noise-floor
  failure, incompatible units (only relative `dB` accepted), unvalidated
  `calibrated_spl` claims, phone-mic claimed as calibrated SPL, sample-rate
  mismatch/invalid rates, NaN/Inf values, non-monotonic/duplicate grids,
  frequencies above Nyquist, insufficient points (`< 4`), out-of-range
  measurement/target magnitudes (`|dB| > 600`), invalid uncertainty/weights,
  invalid targets/constraints, analysis grid outside the measured range
  (no extrapolation), and grids with no frequency inside the allowed filter
  range.
- Raw/uncalibrated/phone-mic measurements are accepted only as relative shape
  data and remain explicitly labeled uncalibrated in the proposal:
  `effective_measurement.calibrated_spl = false`,
  `uncalibrated_relative = true`, `flags.input_calibrated_spl = false` and the
  `UncalibratedRelativeInput` warning. They are **not** absolute SPL.
- The analysis grid must be finite, positive, strictly increasing and
  `<= Nyquist`; a query point at Nyquist is evaluated safely, while filter
  centers must be strictly below Nyquist. Measurement/target curves are mapped
  onto the grid by log-frequency linear dB interpolation only inside their
  measured range.

### Constraints and documented defaults

`AutoEqConstraints::default()` (nominal policy values, not measured hardware
capabilities):

| Constraint | Default | Validation / policy |
|---|---|---|
| `min_frequency_hz` / `max_frequency_hz` | `20` / `20_000` | `>= 20`, `<= 20_000`, min < max, max < Nyquist |
| `max_boost_db` / `max_cut_db` | `6` / `12` | finite, `0..=12` / `0..=24`, not both zero; cuts-only requires cut > 0 |
| `min_bandwidth_oct` / `max_bandwidth_oct` | `0.20` / `3.0` | finite within core raw software sanity range `0.05..=10.05` (= raw `0..=1000`), min <= max |
| `min_boost_bandwidth_oct` | `0.50` | within bandwidth range; positive-gain bands narrower than this are excluded (no narrow-notch boosts) |
| `available_band_slots` / `max_filter_count` | `31` / `10` | slots `1..=64` (configurable, never hard-coded to 31 in validation), blocked slots unique/in-range, `max_filter_count <= usable slots` |
| `blocked_slots` | `[]` | zero-based slots that may not receive a proposed band |
| `cuts_only` | `false` | when true, no positive-gain band is proposed |
| `max_total_boost_db` / `max_predicted_boost_db` | `6` / `6` | caps on sum of positive gains and on modeled max positive-band boost over the grid; validated `0..=24` / `0..=12` |
| `min_frequency_separation_oct` | `0.25` | pairwise center separation `>=` value in octaves (`0` disables) |
| `max_iterations` | `32` | validated `1..=128` |
| `convergence_tolerance_db` | `0.05` | weighted-RMS convergence threshold, `0..=24` |
| `deep_cancellation_threshold_db` | `6.0` | residual depth reported as deep cancellation, `(0, 60]` |

`OptimizerRegularization::default()`: `filter_count_penalty = 0.01`,
`boost_penalty_per_db2 = 0.01`, `cut_penalty_per_db2 = 0.001`,
`bandwidth_penalty_per_oct = 0.005`, `density_penalty_per_pair = 0.01`,
`density_reference_oct = 0.5`. Bandwidth in octaves is converted to
`Q = sqrt(2^N) / (2^N - 1)` using the shared nominal mapping; both values are
reported per proposed band. Proposed frequency/gain/bandwidth values are
continuous nominal-model values, **not** protocol words; any protocol
rounding/validation is a separate explicit step.

### Deterministic optimizer algorithm and limits

- Objective: weighted mean squared dB residual over the supplied grid
  (`sum(w*r^2)/sum(w)`; residual = modeled response - target) plus
  regularization on filter count, squared boost/cut gain, `1/bandwidth` and
  close band-pair density. All weights/terms come from explicit inputs and
  defaults recorded in the proposal. No random numbers, clocks, hash maps or
  iteration-order dependence are used; ties break deterministically (cut over
  boost, then lower center frequency, lower bandwidth, lower gain).
- Candidate generation: deterministic center candidates are grid frequencies
  inside the allowed range strictly below Nyquist (evenly subsampled to at
  most 64 centers), paired with deterministic octave-bandwidth candidates
  inside the configured range including bounds and the boost-minimum boundary.
  Candidate shapes use the nominal RBJ response at a 1 dB probe for a bounded
  weighted projection; selected bands are evaluated with the actual nominal
  RBJ response at their gain (not only the linear shape approximation).
- Greedy matching-pursuit loop: repeatedly picks the best improving candidate
  respecting frequency range, gain limits, bandwidth range, boost bandwidth
  minimum, cuts-only mode, total/predicted boost budgets, per-band boost cap,
  minimum separation and blocked slots; refines the chosen band's gain with a
  bounded coarse scan + ternary search on the actual model, plus a bounded
  neighbor check on center frequency and bandwidth. Accepts only strict
  objective improvements. The loop stops on convergence tolerance, filter
  count limit, iteration limit, no improving candidate, cuts-only blocking a
  needed boost, or boost budget/cap exhaustion.
- Output: proposed bands ordered by frequency with provisional deterministic
  slot assignment from usable (non-blocked) slots; baseline vs proposed
  modeled response over the same grid (weighted RMS, weighted/unweighted max
  abs error, min/max signed residual, per-region residuals for sub-bass, bass,
  low-mid, mid, high-mid, presence, treble), improvement, total positive gain,
  predicted max boost, residual issues with reasons (e.g.
  `deep_cancellation_not_filled`, `boost_budget_exhausted`,
  `cut_only_mode`, `filter_count_limit`, `residual_excess_not_corrected`),
  residual uncertainty summary/confidence derived only from supplied
  uncertainty, and optimizer accounting. It does not promise a flat response.
- Safety/evidence flags on every proposal: `proposal_only = true`,
  `requires_user_review = true`, `auto_apply = false`,
  `hardware_gate_required = true`, `measured_before_after = false`,
  `dsp_effect_verified = false`, `hardware_validated = false`,
  `model_label = "nominal-unmeasured"`, `model_classification =
  "INFERRED_NOMINAL_MODEL"`. The proposal is a nominal RBJ model prediction
  only: no DSP effect has been measured, no audio was captured/played, and no
  device state was written or scheduled.
- Refusal reasons and `AutoEqRefusal` also carry
  `proposal_created = false`, `hardware_write_attempted = false`,
  `auto_apply = false`; no partial or fabricated fit is returned. Internal
  invariant failures return a typed `InternalInvariant` / `NumericalOverflow`
  refusal rather than NaN/Inf or panic.

### Exports (pure, deterministic)

- `proposal_to_json(&AutoEqProposal) -> String`: stable field order JSON
  containing labels/flags, model, constraints, target metadata/points, grid,
  effective measurement/weights/uncertainty, bands (slot/frequency/gain/
  bandwidth/Q/direction), status/stop reason, baseline/proposed metrics and
  per-point curves, residual issues/reasons, uncertainty summary, warnings and
  optimizer accounting.
- `proposal_bands_to_csv` and `proposal_diagnostics_to_csv`: stable header and
  row order CSV for bands and for per-grid baseline/proposed residuals.
- `refusal_to_json(&AutoEqRefusal) -> String`: deterministic refusal export.
- All exports are pure string functions; no filesystem I/O is performed.

### Auto EQ limits / non-claims

- Nominal model only; inferred RBJ shape, assumed/Q mapping and sample rate are
  caller-supplied nonzero metadata, not hardware measurements.
- Continuous band values are proposals for review, not validated protocol
  writes or verified EEPROM/DSP state.
- Uncalibrated/relative or phone-mic input never becomes absolute SPL.
- Deep narrow acoustic cancellations are deliberately not filled with large or
  narrow boosts; the residual is reported with a reason and may remain large.
- Uncertainty confidence reflects only caller-supplied per-point uncertainty;
  it is not a statistical confidence or proof of measured improvement.
- Deterministic bounded candidate search (max 64 centers, fixed bandwidth
  candidates, bounded iterations/refinements) may miss a globally optimal band
  set; no global-optimum or flat-response claim is made.

## Fixtures

`tests/fixtures/measurement_synthetic.csv` is a `SYNTHETIC` fixture generated
from the nominal RBJ model for import tests (provenance inside the file). No
real capture data is copied. WAV test files are constructed in tests as
synthetic byte buffers.

## Tests / checks

```bash
export PATH="$HOME/.cargo/bin:$PATH"
CARGO_TARGET_DIR=/tmp/zac-studio-target cargo fmt --all -- --check
CARGO_TARGET_DIR=/tmp/zac-studio-target cargo clippy --workspace --all-targets --offline -- -D warnings
CARGO_TARGET_DIR=/tmp/zac-studio-target cargo test --workspace --offline
PYTHON_BIN=python3 CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/tmp/zac-studio-target ./scripts/ci.sh
```

The Phase 4B tests add synthetic RBJ-helper scenarios (broad peak cut, narrow
deep cancellation not filled, editable target override, multi-position
averaging, cuts-only/boost budget, filter/slot/constraint limits, refusal
reasons, uncertainty summary, repeatability, bounded iterations, export
stability and pathological grids) and require no external data or hardware.

The crate adds no third-party dependencies. `zac009-simulator` now depends on
`zac009-analysis` so its `peq_response` module re-exports the single shared
implementation without changing simulator public API, labels or errors.
