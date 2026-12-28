# `zac009-analysis` — Phase 4A/4B/4C offline measurement analysis, Auto EQ and Auto TA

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
| `auto_ta` | Phase 4C Auto Time Alignment: shared manual distance calculator (`manual`) with `INFERRED` raw-policy comparison, gated acoustic impulse cross-correlation estimator (`acoustic`) with fractional-sample interpolation, confidence/ambiguity/SNR/repeatability gating and typed refusals, deterministic JSON/CSV exports. **Proposal only; never applied.** |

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
  frequencies above Nyquist (including editable target control-point
  frequencies), insufficient points (`< 4`), out-of-range measurement/target
  magnitudes (`|dB| > 600`), invalid uncertainty/weights, invalid
  targets/constraints, analysis grid outside the measured range (no
  extrapolation), and grids with no frequency inside the allowed filter range.
- `MeasurementFlags::calibrated_spl` and `calibration_validated` are caller
  **self-declarations only**: this crate has no microphone/SPL calibration
  chain or validation workflow and performs none. Calling the library directly
  with `calibrated_spl = true` and `calibration_validated = true` is still
  accepted as a generic caller capability, but the proposal carries the
  `CalibrationClaimSelfDeclaredUnvalidated` warning
  (`calibration_claim_self_declared_unvalidated` in JSON) and remains a
  self-declared, not ZAC-validated, flag. Any refusal that accompanies
  caller-true calibration flags also includes the
  `SelfDeclaredCalibrationUnvalidated` reason. The Studio bridge does not
  expose this generic capability: it rejects requests claiming calibrated SPL
  or validated calibration with a structured `calibration_validation_unsupported`
  error and always constructs Auto EQ inputs uncalibrated (`calibrated_spl =
  false`, `calibration_validated = false`; `uncalibrated_relative_input`
  warning).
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
  `boost_cap_limit`, `cut_cap_limit`, `narrow_notch_boost_excluded`,
  `min_separation_constraint`, `cut_only_mode`, `filter_count_limit`,
  `no_improving_candidate`, `residual_excess_not_corrected`), attributing
  blocked regions to the concrete constraint that blocked improving
  candidates where known,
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

## Phase 4C Auto Time Alignment (`auto_ta`)

`auto_ta` is a pure, `std`-only, offline module with two entry points:

- `calculate_manual_time_alignment(&ManualTimeAlignmentInput) -> ManualTaResult`
- `estimate_auto_time_alignment(&AutoTaInput) -> AutoTaResult`

Both return `Proposal(Box<...>)` or `Refused(...)` with typed reasons. There is
no playback, capture, audio-device, filesystem, network, clock, random,
scheduling or hardware-write path, and no function applies a value to a device.
Every proposal carries `proposal_only = true`, `requires_user_review = true`,
`auto_apply = false`, `hardware_gate_required = true`,
`measured_before_after = false`, `dsp_effect_verified = false`,
`hardware_validated = false`, plus model/hypothesis labels.

### Manual distance calculator (`auto_ta::manual`)

- **Inputs:** `channels: Vec<ManualChannelDistance>` where each entry has a
  non-empty unique label and `distance: Option<f64>` (missing is explicit and
  refused, not defaulted), `distance_unit` (`cm`/`in`; strict
  `parse_distance_unit` refuses other labels), `display_unit` (`ms`/`cm`/`in`;
  strict `parse_display_unit`), `temperature_c` (finite and `> -273.15`),
  `reference: ManualReference` (`AutoFarthest` default or explicit channel),
  `encoding_model`, and display `rounding`.
- **Formula:** `c(T) = 343.0 * sqrt((273.15 + T) / 293.15)` m/s (ideal-gas
  anchor at 20 degC = 343.0 m/s); proposed electronic delay
  `= (reference_distance - speaker_distance) / c(T)` seconds. Distance
  conversions: `cm -> m / 100`, `in -> m * 2.54 / 100`.
- **Reference:** default is the farthest speaker by distance; exact ties break
  deterministically to the earliest channel in input order (lowest index). An
  explicit reference may be selected; channels farther than it produce negative
  proposed delays, flagged and refused for apply (never clamped).
- **Unrounded calculations / display rounding:** all fields, conversions and raw
  mappings use unrounded `f64`. Display text rounds half-up on the magnitude to
  configured decimals (default ms 3, cm/in 2) and is presentation only;
  precision outside `0..=9` is refused.
- **Per-channel output:** `proposed_electronic_delay_seconds/ms`,
  `acoustic_arrival_offset_vs_reference_ms = -proposed_electronic_delay_ms`,
  `delay_cm`, `delay_inches`, `display_value`, `display_text`, `is_reference`,
  `core_48k_raw`, `dcp680_raw`, `selected_raw`, `apply_policy_valid`.
  `crossover_group_delay_included = false`: this geometric model does not
  include crossover/loudspeaker group delay, and electronic delay, acoustic
  arrival and crossover group delay are documented as separate quantities.
- **Raw mapping (explicitly `INFERRED`; never a verified hardware mapping):**
  - `core48k`: `delay_seconds = raw / 48000` and inverse
    `raw = round_ties_even(delay_ms * 48)` (u16 `0..=65535`), 48 kHz assumed.
  - `dcp680`: legacy DCP680 formatter hypothesis: `raw < 100 -> raw * 0.1 ms`;
    `raw >= 100 -> raw - 90 ms`; inverse `delay_ms < 10 -> round_ties_even(delay_ms * 10)`
    in `0..=99`, `delay_ms >= 10 -> round_ties_even(delay_ms + 90)` in
    `100..=65535`; no UI clamp is applied.
  - **Verified policy:** only raw set `{0, 5, 10, 20}` is runtime-verified on H3
    Bank04 block 2 for `r31[4:6]`; mapping is `INFERRED`; maximum delay,
    persistence and other channels/values are `UNKNOWN`.
  - Every mapping reports the unclamped `candidate_raw` (including out-of-range
    values), transport-valid `raw` if any, decoded/quantization error,
    `in_verified_policy_set`, `apply_policy_valid`, and typed
    `RawPolicyIssue`s (`NegativeDelay`, `NonFiniteDelay`, `OutOfRange`,
    `OutsideVerifiedPolicy`). Out-of-policy/out-of-range/negative rows remain
    visible in the proposal with `apply_policy_valid = false`; no value is
    clamped.
- **Refusals:** no channels, empty/duplicate label, missing/negative/non-finite
  distance, invalid temperature, unknown reference, unsupported unit/model
  label, invalid display precision, and non-finite computed results return
  `Refused` with typed `ManualTaRefusalReason`s (no partial proposal).

### Gated acoustic estimator (`auto_ta::acoustic`)

- **Context (documentation only):** inputs are caller-supplied impulse
  responses or equal-length `MeasurementBlock { test_input, measured_output }`
  blocks captured with a repeatable isolated per-channel test signal and a
  common timebase. Measurement blocks are converted with the existing
  regularized `transfer::estimate_transfer_response` estimator. No playback or
  capture code exists here.
- **Inputs:** common `sample_rate_hz`, `reference_channel` (included in
  `channels`, receives a zero-delay reference row), per-channel repeats (each
  with its own declared sample rate and optional `declared_snr_db`),
  `AcousticCalibration` flags, `AcousticValidationFlags` and `AutoTaConfig`.
  All channels must share the reference channel's repeat count.
- **Calibration/latency gating:** `reference_validated = true`,
  `common_clock_session = true`, explicit finite `latency_uncertainty_ms`
  within `max_latency_uncertainty_ms` (default 0.5 ms), and no
  `reference_unreliable`/clipping/low-SNR/sample-rate mismatch flags are
  required. `bluetooth_path = true` requires `loopback_calibrated = true` with
  a finite nonnegative `loopback_latency_ms` (Bluetooth/OS latency guard).
  `loopback_calibrated = false` is allowed only as an explicitly labeled
  `UncalibratedRelativeOnlyHypothesis` (relative-only, no absolute latency
  claim); supplying a loopback latency without the calibrated flag is refused.
  `sequential_capture = true` requires `sequential_drift_bound_ms <=
  max_sequential_drift_ms` (default 0.5 ms). Common loopback path latency
  cancels in relative channel differences; no absolute latency is claimed.
- **Algorithm:** traces are validated (finite, non-empty, bounded length,
  peak-scaled RMS energy, estimated/declared SNR) and normalized to unit L2
  norm. Linear cross-correlation is computed by zero-padded radix-2 FFT
  (`c[lag] = sum_n speaker[n] * reference[n + lag]`): a positive peak lag means
  the speaker arrives earlier than the reference and equals the electronic
  delay that would align it. The integer peak is checked for search-boundary
  placement and minimum normalized correlation (default 0.5). Fractional peak
  reporting uses windowed-sinc interpolation (Blackman-Harris, default
  half-width 24 samples) with a 0.01-sample coarse scan plus bounded ternary
  refinement within +-0.5 sample of the integer peak; accuracy is limited by
  input bandwidth, noise and dispersion.
- **Principled single-arrival residual gate (Phase 4 r3):** the PSLR/ambiguity
  gate is derived from a least-squares single-arrival model instead of local
  shoulder/cliff heuristics. On the unit-norm traces (observation window =
  channel trace support; full-window norms), for a candidate delay `d` the
  ideal full-band band-limited shifted reference `x_shifted(d)` is evaluated
  by zero-padded FFT phase ramp (generously padded so the periodic
  interpolation kernel approximates the infinite sinc kernel over the
  observation window; integer shifts are exact linear shifts). The optimal
  signed projection is `A = <y, x_d> / ||x_d||^2`, with fitted energy
  `E_main = |<y, x_d>|^2 / ||x_d||^2` and residual vector
  `r = y - A_signal x_d` (with the reference additive-noise energy fraction
  normalized out of the fitted signal amplitude/energy). The residual
  amplitude ratio is `sqrt(E_residual / E_main_signal)`; the modeled
  secondary/main amplitude ratio for orthogonal integer secondary taps equals
  `sqrt(sum a_j^2)` and the physical PSLR in dB is `-20 log10(ratio)`.
  Trace noise floors are used soundly: residual samples below a 3.5-sigma
  noise gate are attributed to additive noise when both traces carry a
  measurable noise floor; residual-limited single arrivals report the
  per-sample noise-limited (SNR-derived) PSLR in quadrature rather than a
  fabricated 300 dB roundoff value unless the numerical residual is exactly
  zero/noiseless. The reported PSLR is the residual-derived value on noisy
  paths; for clean noiseless single delta arrivals the legacy deterministic
  diagnostic fields (and contract golden values) are preserved. A
  noise-uncertainty margin of twice the per-sample noise-limited ratio is
  applied conservatively when deciding whether the residual crosses the
  refusal threshold (the reported refusal PSLR is the conservative bound), so
  noisy near-threshold multi-arrivals are not accepted through an adverse
  noise realization.
- **Gate/delay policy:** the fractional single-arrival residual is evaluated
  at a mildly refined fractional delay using a wider internal interpolation
  kernel; if its noise-gated structured residual ratio is at most the
  single-arrival model tolerance (0.03, about 30 dB), the arrival is treated
  as a single arrival and the fractional windowed-sinc lag is reported. If
  the structured residual exceeds that tolerance, the trace is treated as a
  discrete/overlapping multi-arrival and the gate is evaluated on the
  orthogonal integer-lag residual at the integer correlation peak: the
  primary integer lag is reported (not a blended fractional lag) and the
  residual energy ratio is compared with the 6 dB policy threshold. If the
  residual-derived PSLR is below `min_peak_to_sidelobe_ratio_db`, the result
  is refused `AmbiguousPeak` with that honest (or conservative noise-bounded)
  PSLR and no proposal is created. The legacy plateau/shoulder/cliff
  detectors are removed as gate authority; only the diagnostic local-maximum
  scan remains for clean noiseless single-arrival contract diagnostics.
  Secondary residual peak lag is mapped from the largest gated residual
  sample relative to the reference peak index and only reported when
  structured residual exists (no garbage second lag for noise-limited single
  arrivals). `AmbiguityDiagnostics::conclusive` is derived from the
  per-repeat correlation/ratio gates (not hardcoded), and returned proposals
  only exist when all gates passed. JSON/CSV contract shapes and fields are
  unchanged.
- **Resolution limit / tradeoffs (documented, not deconvolved):**
  - Overlapping band-limited equal arrivals closer than the correlation main
    lobe (e.g. bandwidth 0.125 sinc pulses separated by 1-7 samples, or
    Gaussian pulses within ~3 samples) merge into a single correlation main
    lobe with no discrete local maximum; the estimator can return a
    conclusive proposal at the merged midpoint delay with high PSLR. This is
    the known resolution limit of peak cross-correlation, not a deconvolution
    result, and is not hidden by the 6 dB PSLR gate; arrival separations
    below the main-lobe width cannot be resolved.
  - Fractionally shifted/overlapping discrete multi-taps (e.g. a whole
    multi-tap response shifted by a fractional sample) have no unique
    orthogonal integer-tap ratio: the integer-lag residual fallback is
    conservative for half/three-quarter-sample overlaps, while near-integer
    fractional partial overlaps (about 0.25 sample) can have a single
    fractional band-limited arrival partially absorb some orthogonal tap
    energy and fall below the orthogonal ratio formula. This is documented
    as a resolution/overlap limit of the single-arrival residual model, not
    a claimed exact orthogonal ratio for fractional/overlapping cases.
  - Additive uniform/Gaussian noise perturbs residual energy at a single
    secondary-lag sample; the exact orthogonal ratio is honored in the
    noiseless/small-noise regime, and the noise-uncertainty bound keeps
    near-threshold noisy residual gates conservative (including the
    deterministic amplitude-0.1 adjacent-tap noise-cliff repro). Very small
    secondary taps buried below the per-sample noise floor, or multi-taps
    whose residual is absorbed below the per-sample noise gate by a
    band-limited fractional shift under very high noise (~0.1 amplitude across
    the whole trace), are reported noise-limited rather than resolved; this is
    the documented noise/gating limit, not an exact orthogonal-ratio claim in
    that high-noise regime. A clean very-wideband half-sample Gaussian
    (`sigma = 0.5`) aliases into two equal adjacent samples and is
    conservatively refused `AmbiguousPeak`.
  - Measurement blocks: deconvolution uses the existing regularized
    `transfer::estimate_transfer_response`; the returned circular IFFT is
    conditioned to the observed input length (trailing circular pre-ring/wrap
    beyond the observed block is discarded) and white-noise residual
    correction is not applied to deconvolved artifacts (the existing SNR gate
    still applies). Delta and wideband chirp/noise-block inputs with a
    5-sample shift are accepted (delays within ~0.1 sample; residual-derived
    PSLR ~6-12 dB), while band-limited sinc test inputs deconvolve to
    band-limited impulse responses whose residual sidelobes can trip
    `AmbiguousPeak` (documented PSLR threshold tradeoff; the Studio UI only
    shows the refusal and limits note and has no configuration override).
- **Gates and defaults:** `min_rms = 1e-6` (peak-scaled), `min_snr_db = 20`
  (declared and/or estimated SNR outside the peak exclusion radius),
  `min_peak_correlation = 0.5`, `min_peak_to_sidelobe_ratio_db =
  6.0`, `max_repeat_spread_ms = 0.25` (mean/min/max/spread/population-std-dev
  across repeats; aggregate is the arithmetic mean), `max_samples_per_trace =
  262144`, `max_channels = 32`, `max_repeats = 16`, optional
  `max_lag_samples`, and optional nominal `distance_speed_of_sound_mps`
  (default 343.0 m/s at 20 degC) for equivalent distance. **Noiseless-floor
  SNR rule:** when every sample outside the peak exclusion window is exactly
  zero, the trace is accepted only if there are at least
  `2 * peak_exclusion_radius_samples + 1` outside-window samples (default
  **9**); such a trace is explicitly labeled with
  `AcousticTraceDiagnostics::noiseless_floor_assumed = true` and reports
  `estimated_snr_db = None` (not a silent skip). A trace with no outside-window
  samples, or fewer than that minimum (e.g. 9-, 10- or 12-sample peaks),
  is refused `SnrNotMeasurable` even if a declared SNR is supplied. Long clean
  synthetic delta impulses keep working. Sequential capture
  (`sequential_capture = true`) requires at least **2 repeats per channel** so
  drift can be measured; a single-repeat sequential capture is refused as
  `SequentialDriftUnmeasurable` and never reports `drift_within_bound = true`
  from an unmeasurable spread. **Reference-channel drift is N/A:** each repeat
  is aligned to its own reference, so the reference row's
  `measured_repeat_spread_ms` is always `0.0` by construction (a sentinel, not
  a measured spread). For repeated captures (`repeat_count >= 2`) the
  reference row sets `drift_within_bound = false` (not applicable/not assessed)
  and the proposal includes the `reference_drift_not_applicable` warning;
  single-repeat captures keep the legacy row. Invalid configuration fields
  return `InvalidConfig`. All lengths are bounded and correlation FFT length is
  checked against `MAX_FFT_LENGTH`.
- **Refused conditions (typed `AutoTaRefusalReason`, no guessed delay, no
  clamp):** no channels, empty/duplicate label, missing reference, no repeats,
  repeat-count mismatch, too many channels/repeats, invalid/mismatched sample
  rates, empty/short/oversized traces, non-finite samples, measurement block
  length mismatch or conversion error, low RMS/energy, clipping flag,
  low-SNR/noise-floor flag or low effective SNR, unmeasurable trace SNR
  (`SnrNotMeasurable`), invalid declared SNR, unreliable/unvalidated reference,
  missing/inconsistent loopback calibration, Bluetooth without loopback,
  missing common clock/session, missing/invalid/excessive latency uncertainty,
  missing/invalid/excessive sequential drift bound, single-repeat sequential
  capture (`SequentialDriftUnmeasurable`), invalid config, non-finite result,
  no clear peak, ambiguous peak (single-arrival residual-derived PSLR
  below threshold, including orthogonal integer multi-taps and fractional
  residual mismatch), peak at search boundary,
  correlation buffer too large, FFT error, inconsistent repeat spread,
  sequential drift exceeded, and internal invariant failures. Refusals carry
  `proposal_created = false`, `hardware_write_attempted = false`,
  `auto_apply = false`.
- **Per-channel output:** `estimated_relative_delay_ms`,
  `proposed_electronic_delay_ms`, `acoustic_arrival_offset_vs_reference_ms`
  (negative when the channel arrives earlier), optional `equivalent_distance_m`,
  `confidence` with per-repeat `AcousticRepeatEstimate`s (fractional lag,
  peak correlation signed/abs, peak-to-sidelobe ratio, second-peak lag and
  separation, SNRs, RMS/peak diagnostics, boundary flag), aggregate
  `AcousticConfidenceMetrics` (repeat spread/std-dev, peak/ratio/SNR summaries),
  `ambiguity_diagnostics`, `drift_diagnostics`, `reference_latency`,
  `trace_diagnostics` (including the Rust-side `noiseless_floor_assumed`
  diagnostic; the JSON export schema is unchanged for contract stability),
  raw mappings (`core_48k_raw`, `dcp680_raw`, `selected_raw`) and
  `apply_policy_valid`. The reference channel row has register delay zero,
  `is_reference = true`, no correlation confidence, and the same raw-policy
  check; its drift fields are labeled N/A for repeated capture as described
  above. `crossover_group_delay_separated = false`:
  measured relative arrival includes whatever crossover/loudspeaker/room
  group delay is in the supplied traces and cannot be separated from
  propagation delay by this estimator.
- **Limits / non-claims:** no absolute latency, calibrated SPL or
  arbitrary-microphone-position/reflectivity accuracy is implied. No live
  capture, playback or hardware write exists; any later write requires explicit
  user review, policy/range validation and a separate hardware gate.

### Exports (pure, deterministic)

- Manual: `manual_proposal_to_json`, `manual_proposal_to_csv`,
  `manual_refusal_to_json`, `manual_refusal_to_csv`.
- Acoustic: `auto_ta_proposal_to_json`, `auto_ta_proposal_to_csv`,
  `auto_ta_repeat_diagnostics_to_csv`, `auto_ta_refusal_to_json`,
  `auto_ta_refusal_to_csv`.
- All export helpers are pure string functions with stable field/column/row
  order; non-finite values serialize as JSON `null` / CSV `null`. No filesystem
  I/O is performed.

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

The Phase 4C tests add manual calculator scenarios (known distances/temperature,
tie-break, custom reference, conversions/rounding, invalid inputs, raw policy
mapping and out-of-range/no-clamp behavior, deterministic exports) and acoustic
scenarios (delta/band-limited pulses, fractional 0.25/0.5/0.75-sample recovery,
low-energy/noisy/ambiguous/correlation-gate refusals, repeated spread and
sequential drift, calibration/loopback/Bluetooth/latency gating, malformed
inputs and config bounds, measurement-block conversion, equivalent distance,
raw policy, deterministic exports and pathological arrays). Phase 4 r3 adds
single-arrival residual-gate regressions: adjacent multi-tap shoulder repros
(`[1,0.52,0.15]`, `[1,0.51,0.11]`, `[1,0.90,0.19]`, `[1,0.52,0.50]`,
`[1,0.60,0.50]` refused with honest PSLR; `[1,0.40,0.20]` accepted at
~6.99 dB with an integer primary lag and a real second residual lag),
deterministic amplitude-0.1 noise-cliff refusal with noisy pure-single
acceptance, fractional-shift overlap notes, and an adversarial multi-tap/
pure-arrival property matrix across sample rates and trace lengths.

The Phase 4B tests add synthetic RBJ-helper scenarios (broad peak cut, narrow
deep cancellation not filled, editable target override, multi-position
averaging, cuts-only/boost budget, filter/slot/constraint limits, refusal
reasons, uncertainty summary, repeatability, bounded iterations, export
stability and pathological grids) and require no external data or hardware.

The crate adds no third-party dependencies. `zac009-simulator` now depends on
`zac009-analysis` so its `peq_response` module re-exports the single shared
implementation without changing simulator public API, labels or errors.
