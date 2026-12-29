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
  common timebase. Measurement blocks are validated and converted with the
  existing regularized `transfer::estimate_transfer_response` estimator for
  trace diagnostics, SNR gating, low-energy checks and the documented
  deconvolution warning/fallback. When both channels are measurement blocks
  sharing the same test-input block, relative residual analysis uses the
  normalized raw measured outputs over an interior observation window that
  excludes the finite-block tail-truncation margin (so chirp/noise-block
  multi-tap ratios are measured honestly rather than from deconvolution edge
  artifacts); incompatible/mixed inputs fall back to the deconvolved impulse
  responses. No playback or capture code exists here.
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
- **Coherent residual matched-filter/OMP gate (Phase 4 r5, fail-closed):**
  ambiguity is resolved from coherent arrivals rather than full-trace residual
  energy, a hard per-sample residual mask, or trace-SNR "noise" accounting.
  Unit-L2 normalized traces are conditioned as follows: a noisy sparse
  reference whose significant samples collapse to a single peak after a
  5-sigma threshold (sigma is the minimum of the outside-window noise estimate
  and a robust MAD/0.6745 estimate) is hard-thresholded and renormalized for
  exact delta-like temporal localization; a noisy smooth reference keeps its
  observed waveform and uses an errors-in-variables signal-Gram correction
  `G_s = G_obs - f_x * sinc(delay_i - delay_j)` (white reference-noise
  covariance `f_x * sinc`), with the reference-noise per-sample variance added
  in quadrature to the channel noise variance; clean/noiseless, dense and
  measurement references are unmodified.
  The primary arrival is fit by least squares; its residual is correlated
  against normalized shifted-reference atoms over the **entire valid linear
  lag range** (including arrivals truncated at the trace edges, ranked with
  per-lag truncated atom-energy normalization and a minimum `1%` atom overlap
  energy so tiny far-outside tails cannot fit numerical mismatch; zero-padded
  integer FFT correlation plus fractional refinement including
  0.01/0.25/0.5/0.75 offsets). Coherent secondary taps are extracted greedily
  (at most 8 taps, >=0.35-sample separation) with joint Levenberg-Marquardt
  refinement of every delay and amplitude. Candidate scoring orthogonalizes
  against already-selected atoms; the matched-filter screen is 3 sigma,
  post-fit tap significance is 4.5 sigma for delta-like references and 8 sigma
  for smooth non-delta references, and each added tap must also reduce the
  residual energy by at least `threshold^2 * sigma^2` (4.5^2 for delta-like,
  8^2 for smooth non-delta; rejects near-collinear LM permutations / noise
  overfit that barely lower cost). Multiple below-gate
  shoulders are summed in quadrature before gating (e.g. `[1,0.40,0.20]` ->
  6.99 dB accepted; `[1,0.4,0.4]` -> 4.95 dB refused; three equal taps gate on
  their combined ratio).
- **Noise model and residual accounting (Phase 4 r5/r6):** the gate never
  derives a noise energy that can be inflated by coherent off-peak arrivals and
  never subtracts such energy to whitelist a residual as noise. Direct impulse
  responses keep a robust trace/MAD noise estimate for extraction and use a
  residual-derived per-sample noise for gating (residual MAD/0.6745 when
  nonzero, otherwise residual RMS, with the conditioned reference error added
  in quadrature); a noiseless but structured residual is not relabelled as
  noise. The residual structural check uses a calibrated noise-energy upper
  bound `N * sigma^2 * (1 + 2*sqrt(2/N) + 2/N)` (r6: not the previous inflated
  `5*sqrt` margin that could hide coherent residual energy); coherent residual
  energy above that bound, a residual matched-filter peak at the model
  threshold, or the hidden-tap confidence bound below is still gated, so
  unmodeled coherent arrivals are never absorbed as "noise". For
  shared-test-input raw measurement blocks, the normalized raw measured output
  is analyzed directly and the channel noise variance is estimated in that
  output domain from the fit residual itself (never from the deconvolved-IR
  noise fraction, which has a different domain/scale and could vanish for raw
  outputs); reference-side noise is included consistently through the fit
  residual. The r6 raw-domain SNR check compares that residual per-sample
  noise against the raw unit-L2 output RMS (`1/sqrt(block_len)`), not the
  deconvolved-IR processing-gained SNR: low raw-output SNR forces a
  conservative `AmbiguousPeak` refusal even when the deconvolved trace SNR
  passes. Pure noisy measurement singles acquire no deterministic fake second
  taps; under the unified floorless absorbed hidden bound (Phase 4 r9) noisy
  measurement singles/multi-taps conservatively refuse `AmbiguousPeak`,
  while literal exact clean model-atom singles and below-gate multi-taps still
  accept honestly. Under the r12/r13 always-on low floor and whole-trace exact
  clean certificate, measurement singles with measurable noise (including
  `1e-6`/`1e-5` speaker-only or reference-only noise, and localized support
  noise) conservatively refuse `AmbiguousPeak`; only exact clean model-atom
  controls (and measurement fits whose hidden bound remains below the gate)
  accept.
- **Unified orthogonalized geometry (Phase 4 r7/r8):** candidate scoring,
  residual extraction, the hidden-arrival bound and extraction acceptance all
  use the same signal-corrected orthogonalization basis: every fitted atom
  together with its **delay derivative**, with the errors-in-variables noise
  covariance correction for dense noisy references (atom/derivative auto- and
  cross-covariances `sinc`, `sinc'`, `sinc''`). A candidate's significance is
  `z = |<r, P_perp x>| / (sigma * ||P_perp x||)` where `P_perp` projects
  against the fitted atoms and delay derivatives; extraction requires both the
  3-sigma candidate screen and a full nonlinear joint-model residual-energy
  reduction of at least `threshold^2 * sigma^2` (`threshold` = 4.5 for
  delta-like references, 8 for smooth non-delta references). Additional
  coherent taps must also be robustly resolved: significance at least
  `1.5 * threshold` (or a coefficient at least 25% of the existing primary,
  preserving strongly overlapping coherent multi-taps), so a single
  threshold-crossing noise peak cannot turn a single-arrival fit into a
  multi-tap fit and bypass the hidden/absorbed-arrival confidence bound. The
  hidden-tap geometry uses the **exact truncated atom energy and
  orthogonalized energy** at each scanned hidden delay `d`:
  `perp(d) = <x_d, x_d>_s - b_d^T G^{-1} b_d` (no fixed `0.01` floor). Phase 4
  r9 removes the fixed 0.22 scan floor and the measurement special case: both
  delta and smooth references, direct impulse responses and measurement
  blocks use the identical dense absorbed near-collinear grid from
  `HIDDEN_MIN_SEPARATION = 0.10` through `0.35` in `0.01` steps (0.10 is the
  physically/derivation-consistent minimum: the ~0.15-sample merged-class
  true separation divided by `1 + gate_ratio` gives the closest fitted offset
  an above-gate absorbed arrival can occupy), then coarser offsets out to 8,
  plus delta edge-truncated fractional lobes; the delay/amplitude ridge can
  shift the fitted delay ~0.11-0.16 samples toward an absorbed arrival, so
  offsets below the old 0.22 floor (delta sep 0.22/0.25 and wide-pulse/edge
  absorption) are now evaluated with the actual truncated `perp`. The hidden
  amplitude bound is the **full-threshold** (undiscounted; scale 1.0 for both
  delta and smooth)
  `B(d) = threshold * scale * sigma / sqrt(perp(d))` plus the observed
  coherent residual amplitude projected along the same orthogonalized hidden
  direction (from the final fit residual; `numerator / perp(d)`, so an
  absorbed/edge-merged arrival whose residual sits above threshold or is
  missed by the residual peak search cannot be understated). The hidden atom's
  coupling coordinate `c(d)` on the fitted primary atom basis is taken from
  the same inverse Gram, and the primary lower bound is
  `a_min(d) = |A_primary| - B(d) * |c(d)|`, accounting for primary coefficient
  inflation / collinear absorption; the reported bound is
  `hidden_ratio = max_d B(d) / a_min(d)` (infinite if the basis cannot be
  inverted or `a_min <= 0`). The residual coherent coefficient is converted
  to a hidden ratio as `a_hidden / (|A_primary_fit| - a_hidden)`, compensating
  the fitted-primary inflation instead of dividing directly by the inflated
  coefficient. **The hidden/absorbed bound is applied unconditionally to every
  noisy fit** — single- and multi-tap, including strongly resolved multi-taps
  with strong far extra taps (a strong extra tap can never disable it), and
  measurement blocks and direct impulse responses alike. Since Phase 4 r12
  the dense low-floor scan (`HIDDEN_FRACTIONAL_MIN_SEPARATION = 0.001`,
  offsets 0.001..0.009 then 0.01..0.09, plus the regular scan from 0.10) is
  **always on for every noisy fit**; no fitted-delay geometry heuristic
  (fractional distance from an integer, edge margin, smooth atom energy or
  pre-fit peak) can disable it, so absorption that shifts a fitted delay to
  within `0.0025` of an integer cannot escape the low scan. Non-finite gate
  noise or a non-finite hidden/residual ratio fails closed (infinite bound,
  clamped `AmbiguousPeak` refusal below the gate). The clean skip is restricted
  to a literal **whole-trace roundoff-level exact model match** (Phase 4 r13):
  the fitted atoms are re-solved at the fitted delays without the internal
  `1e-12` Gram jitter and the residual RMS must be `<= 1e-13` of the
  observation RMS over **every** observation sample (signal support, edges
  and quiet/far regions alike; traces are unit-L2 normalized so this ratio is
  the full residual L2 norm). This certifies only deterministic exact model
  atoms (clean delta/sinc/measurement and integer-shift smooth goldens,
  roundoff ~`1e-15` relative). There is no quiet-region or far-region subset
  test and no residual-magnitude allowance for deterministic interpolation
  mismatch: any additive or reference noise anywhere in either trace —
  including localized speaker-support/reference-support/peak/edge/quiet/far
  noise and full-trace uniform or Gaussian noise at `1e-12` and above —
  perturbs the whole-trace residual above the limit and denies the skip (the
  legacy clean-only single diagnostics are likewise guarded by the exact
  certificate so localized in-support noise cannot trigger them). Non-clean
  fits always evaluate the always-on low-floor hidden bound: there is no
  `HIDDEN_GEOMETRY_NOISE_FLOOR` noise cutoff and no zero-sigma skip, and the
  hidden atom's orthogonalized vector is computed explicitly (`atom - basis *
  coords`, with the errors-in-variables noise norm) instead of by subtracting
  nearly equal energies, removing a ~`1e-12` cancellation floor that previously
  weakened the low-offset bound (e.g. smooth merged separations). Clean
  continuous-shift smooth fractional pulses (Gaussian/windowed-sinc sampled
  waveforms with deterministic interpolation mismatch ~`1e-6`, numerically
  indistinguishable from `1e-9` additive noise) and clean near-collinear
  merged delta/smooth geometries cannot be certified noise-free and now fail
  closed as conservative `AmbiguousPeak` refusals below gate (documented
  clean-control change; literal exact model-atom goldens remain accepted).
  Refusal is clamped below gate; measured residual energy from the final fit
  always contributes via the observed-amplitude term and
  `residual_coherent_ratio_bound` (never an `Option`/non-finite bypass). Thus
  any additive or reference noise (`>= 1e-12` in r13 regression sweeps,
  including localized support/peak/edge/quiet/far and full-trace uniform or
  Gaussian noise on delta, smooth and measurement geometries) denies the clean
  skip and stays inside the always-on hidden bound / fails closed rather than
  exploiting it.
  The single-arrival branch uses the same per-sample coefficient noise sigma as
  the fit/gate (raw output-domain residual noise for raw measurement blocks). A
  single arrival is refused when `single_ratio + 3*noise_ratio >= gate_ratio`
  or `hidden_ratio >= gate_ratio`, where
  `single_ratio = max(hypot(noise_ratio, structural_ratio), hidden_ratio)` and
  `noise_ratio = sigma/|a_primary|`. Accepted singles report
  `-20log10(single_ratio)` — a conservative lower bound on PSLR from the same
  structural/hidden-tap bound, not just the noise floor — and no synthetic
  second tap; when the hidden bound reaches the gate the arrival is
  conservatively refused `AmbiguousPeak` rather than accepted with a
  noise-floor PSLR, and refusals never report an above-gate value. Clean
  smooth/delta/measurement singles and resolved clean below-gate multi-taps
  still accept honestly.
- **Gate/delay policy with conservative joint covariance:** the PSLR threshold
  is `gate_ratio = 10^(-min_peak_to_sidelobe_ratio_db/20)` (default 6 dB).
  For a resolved multi-arrival, the total coherent secondary amplitude is
  `sqrt(sum_j a_j^2) / |a_primary|` relative to the dominant fitted tap, plus
  any residual coherent energy above an upper noise confidence bound and any
  full-range residual matched-filter peak at/above the extraction threshold.
  `sigma_ratio` is propagated from the **joint delay+amplitude** inverse normal
  matrix `(J^T J)^{-1}` (not only fixed-delay coefficient covariance), and
  under noise refusal is `ratio + 5*sigma_ratio >= gate_ratio`; a singular or
  ill-conditioned joint fit (no defensible covariance), a raw-output low-SNR
  block, a hidden/absorbed bound reaching the gate, or a noisy fit whose
  fitted atom-pair normalized signal correlation exceeds 0.05 (near-collinear
  ambiguity) is refused `AmbiguousPeak` rather than accepted. The pair
  correlation uses the untruncated full reference autocorrelation (so
  edge-adjacent near-collinear pairs are not masked by observation-window
  truncation) and adds the atom/derivative cross-correlations for
  edge-truncated fitted atoms. This deliberately fails closed for
  near-collinear/edge-truncated multi-tap ridges (including noisy measurement
  chirp adjacent multi-taps), where overlapping atoms can fit almost as well
  with a different amplitude split; clean/noiseless fits retain exact goldens.
  Multi-tap cumulative sub-gate energies are combined before gating, and
  **every** multi-tap's hidden/absorbed bound (including strong-multi fits)
  is included in both the gate and the reported ratio (never overstating the
  true coherent ratio).
  Refusals report the honest fitted PSLR when it is below threshold, otherwise
  a value clamped below the configured gate (never an above-gate "conclusive"
  PSLR). Clean accepted multi-arrivals report the fitted point PSLR. Noisy
  accepted multi-arrivals report an adaptive conservative confidence margin:
  `k = max(1.645, 3.15 - 0.1/L)` with
  `L = (20/ln 10) * sigma_ratio / ratio_point_gate` (dB of PSLR change per ratio
  sigma), and ratio `min(gate_ratio, ratio_point_gate + k * sigma_ratio)`, so
  accepted PSLR is a conservative lower bound with an overstatement tail
  target near 0.1 dB (including conditional-on-acceptance selection tails);
  conservative under-reporting is preferred and tested across randomized
  seed sweeps (measurement chirp 100-seed sweep conservatively refuses, direct
  delta/smooth sweeps stay below true ratio with max error ≤ 0.1 dB and mean
  ≤ 0; clean/noiseless values are unchanged). Clean noiseless single delta
  arrivals preserve the legacy deterministic diagnostic fields (including
  roundoff-level local peaks) and contract goldens, gated against the legacy
  non-primary local peak.
  The secondary-lag diagnostic is the lag of the largest non-primary fitted
  tap; `second_peak_correlation_abs` is the normalized magnitude of that
  largest secondary fitted coefficient (matching the legacy cross-correlation
  magnitude on clean delta multi-taps; the legacy clean noiseless
  single-arrival branch keeps the worst non-primary correlation local-peak
  magnitude). JSON/CSV contract shapes and fields are unchanged.
- **Snapping policy (Phase 4 r5):** the gate decision and accepted PSLR always
  use the unsnapped fractional fit; noise-enabled integer snapping never
  decides the gate. A report-only integer-lattice fixed-delay fit (direct
  impulse responses, or noisy measurement refusal reporting) is used only
  after the gate decision, bounded by a drift limit and residual-cost tolerance
  within the noise variance, to keep clean/negligible-noise integer lags
  unblended and to report a bounded refusal PSLR. Clean fractional offsets are
  preserved (their snap cost far exceeds the numerical tolerance) and accepted
  below-gate fractional lags remain unconfused. Low residual (documented): in
  noisy direct impulse responses the report-only `reported_lag` may round a
  fractional lag to the nearest integer when `|delay - round| <= 0.05` and noise
  is nonzero; gate decisions and accepted PSLR always use the unsnapped fit,
  and clean fractional offsets beyond negligible noise are unrounded.
- **Resolution limits and tradeoffs (documented, not deconvolved):**
  - Fractionally shifted discrete multi-taps are resolved by the joint
    fractional-delay matched-filter/OMP fit (including offsets 0.01-0.75,
    fractional main arrival offsets and adjacent integer-separated taps), so
    the earlier destructive integer-lag residual interference and any
    "conservative integer fallback" claim are no longer part of the estimator.
  - Sub-sample overlapping arrivals closer than the 0.35-sample tap-separation
    guard (e.g. separation 0.20-0.27) are merged into a single model-relative
    fit rather than deconvolved into exact hidden taps; any reported PSLR there
    is model-relative, not an exact hidden-tap ratio. Under the r13 whole-trace
    exact clean certificate clean near-collinear merged delta/smooth fits
    (including the former sub-0.35 merged clean class) fail closed as
    conservative `AmbiguousPeak` below gate because their deterministic
    absorbed residual cannot be certified noise-free against `1e-9` additive
    noise (documented clean-control change); any remaining narrowband/single
    model-relative report does not mean hidden or overlapping taps were
    resolved or that an exact-tap gate was satisfied.
  - **Noisy absorbed/overlapping coverage and sub-0.001 boundary (Low,
    irreducible model-relative):** the dense absorbed scan floor is **0.001
    samples from every fitted delay** (0.001-step through 0.009, 0.01-step
    through 0.09, on top of the regular 0.10+ scan) and is applied to **every
    noisy fit** — direct and measurement blocks, delta and smooth references,
    single and multi-tap, interior and edge, fractional near-integer or
    integer fitted delays alike. There is no geometry-gated low-floor class
    and no fitted-delay detection condition that can disable the low scan:
    absorption shifts a fitted delay by ~0.03-0.08 samples and can land it
    within `0.02` (e.g. `0.0025`) of an integer, and the always-on low floor
    still probes the hidden secondary. Covered noisy fits with measurable
    noise therefore refuse conservatively rather than accepting above-gate
    hidden arrivals or overstating PSLR (r12 exact R1 delta/smooth and R2
    smooth/delta-edge repros, plus fractional/interior/edge/reference-noise
    sweeps down to `1e-6` noise, and r13 localized/full-trace sweeps down to
    `1e-12`/`1e-9`, all produce 0 proposals and 0 accepted PSLR
    overstatement). The only remaining noisy boundary is the inherently
    unresolved **within ~0.001 of a fitted delay** class: if the true hidden
    offset from the fitted delay itself is below the 0.001 scan floor (for
    example a true 0.001 separation with absorption, or reference-only noise
    on a delta at the 0.001 boundary), the merged fit is model-relative and
    can still be conclusively accepted (r12's delta sweep at sep 0.001 had
    5/12 such boundary accepts; seps `>= 0.002` had 0 proposals). This is the
    within ~0.001 of a fitted delay, not a resolved hidden-tap or gate claim;
    honesty/conservatism claims apply outside this sub-0.001 fitted-offset
    class. (Clean noiseless merged fits no longer take the former clean skip;
    they fail closed under the r13 exact certificate.) Older sub-0.10 noisy accepts
    from the geometry-gated r9/r10 scans (e.g. delta len64 p=27 sep 0.09) are
    closed by the always-on low floor.
  - Noisy near-collinear/absorbed arrivals under measurable noise at or above
    the 0.001 fitted-offset scan floor (always on for every fit, no geometry
    gate) are covered by the hidden/absorbed bound (including offsets below
    the old fixed 0.22 floor, edges, fractional near-integer primaries,
    interior positions, both signs, reference-only/both-channel noise,
    measurement blocks, strong-far multi-taps, wide pulses sigma_p <= 2 and
    delta sep 0.22/0.25), with the full threshold plus observed residual
    amplitude and primary-inflation compensation. Thus outside the sub-0.001
    fitted-offset boundary an above-gate absorbed secondary cannot be
    conclusively accepted and accepted PSLR stays within the small noise
    tolerance of the true coherent ratio. A non-finite residual-coherent ratio
    bound (including the infinite primary-inflation bound when the residual
    coherent amplitude reaches the fitted primary) always fails closed as an
    `AmbiguousPeak` refusal clamped just below the gate (`5.999999999` dB);
    it never becomes a conclusive proposal with a missing (`None`) PSLR. Any
    noisy/measurable-noise fit (and any multi-arrival fit) accepted must carry
    a finite PSLR; only the clean/noiseless legacy single-arrival contract may
    omit it.
    Because the always-on low-floor bound is deliberately conservative,
    measurable-noise fits — including noisy measurement near-collinear
    multi-taps, low-noise wide-pulse singles, noisy delta/smooth offset
    0.10-0.35 cases, noisy fractional/edge/interior geometry, and low-noise
    far-separated multi-taps that previously cleared the regular scan — now
    conservatively refuse `AmbiguousPeak` (r11/r12 low-noise far-multi
    controls: 0 accepted, 15/15 + 12/12 conservatively refused). The policy
    remains non-vacuous: literal exact clean model-atom controls — delta
    integer/fractional single arrivals, clean delta/smooth far-multi-taps,
    integer-shift smooth singles, and clean measurement single/below-gate
    controls — remain accepted exactly; clean continuous-shift smooth
    fractional pulses and clean merged geometries fail closed conservatively;
    and any noise `>= 1e-12` (r13 sweeps `1e-12`–`1e-5`, full-trace and
    localized support/peak/edge/quiet/far) injected into clean geometries
    denies the clean skip and is refused/served by the always-on hidden
    bound.
    Overlapping
    band-limited smooth/narrowband arrivals within the correlation main lobe
    (e.g. bandwidth 0.125 sinc pulses separated by 1-7 samples, or Gaussian
    pulses within the main lobe) likewise remain a resolution-limit class;
    narrowband smooth references use the stricter 8-sigma non-delta
    significance and errors-in-variables correction. Defensive notes (no
    contract change): `residual_coherent_ratio_bound` returns an infinite
    (fail-closed) bound for non-finite inputs, though that branch is
    unreachable through the current API because callers pre-check primary
    finiteness and candidate scoring rejects non-finite coefficients; legacy
    clean/noiseless single-arrival diagnostic fields (roundoff-level local
    peaks) are intentionally preserved unchanged for contract/golden
    compatibility.
  - Noisy smooth (non-delta) references retain shape-preserving error-in-
    variables correction instead of hard truncation, avoiding shape-mismatch
    false taps; noisy sparse/delta references use noise conditioning. Under
    noise, near-gate fractional/chirp collinearity, or a hidden-tap bound that
    reaches the gate (including near-primary collinear and edge-truncated
    atoms), the joint covariance margin and hidden-tap bound deliberately fail
    closed: conservative `AmbiguousPeak` refusals are preferred over false
    confidence. Under the always-on r12 low-floor absorbed bound, many noisy
    pure singles, noisy far multi-taps (including low-noise 1e-4/1e-5/1e-6
    controls), low-noise wide-pulse smooth arrivals and noisy measurement
    singles/multi-taps conservatively refuse; clean/noise-free fits are
    accepted and report a conservative structural/noise-limited PSLR (the
    hidden-tap bound, not a bare noise-floor value); never a low-PSLR
    inconclusive proposal.
    Clean wideband fractional shifts (e.g. Gaussian sigma=0.8 shifted by a
    half-sample, or the sigma=0.5 alias) are model-resolution limited and may
    conservatively refuse `AmbiguousPeak` (Low, documented). Dense Gaussian
    noise on direct single arrivals may produce a rare spurious low-amplitude
    secondary candidate near the extraction threshold; it must pass the robust
    extra-tap rule (or is rejected), cannot disable the hidden/absorbed bound,
    and never produces a false above-gate accept or an accepted PSLR below the
    gate; non-Gaussian / sparse / non-stationary noise and unresolved
    near-collinear residuals can also yield conservative `AmbiguousPeak`
    refusals. Near-collinear noisy smooth/delta pairs (including edges,
    fractional primaries, absorbed 0.10-0.35 offsets and reference-noise
    variants, with every noisy fit scanned densely down to 0.001 from fitted
    delays) above the true gate are deliberately refused
    `AmbiguousPeak`
    rather than conclusively accepted, and accepted noisy near-collinear
    below-gate cases either refuse conservatively or report an honest
    conservative PSLR; literal exact clean model-atom controls and resolved
    clean below-gate multi-taps accept honestly. The sub-0.001 noisy
    fitted-offset boundary remains documented above; the former clean merged
    class now fails closed under the r13 whole-trace exact clean certificate.
    Conservative refusal is the intended tradeoff rather than a conclusive
    hidden-tap claim, and is non-vacuous: exact clean delta/smooth integer and
    fractional-delta singles, clean below-gate far multi-taps, clean
    measurement single/below-gate controls, and clean A=0.4 exact/honest
    proposals remain accepted (r12/r13 verify each exact golden, confirm
    non-exact continuous-shift/merged clean controls fail closed, and inject
    noise `>= 1e-12` to confirm refusal/clean-skip denial); low-noise far
    multi-taps are expected to refuse conservatively under the always-on
    floor.
  - Measurement blocks: deconvolution remains the validation/SNR/fallback path;
    shared-test-input raw-output analysis excludes the finite-block tail
    truncation margin and estimates output-domain noise directly from the fit
    residual. Clean chirp singles and below-gate clean multi-taps are accepted
    with honest PSLR, clean above-gate multi-taps refuse honestly (e.g.
    `[1,0.6]` -> 4.44 dB). Noisy speaker-only/reference-only/both-channel
    multi-taps — including absorbed sub-0.5/sub-0.35 chirp arrivals, near-
    collinear `0.35`-sample pairs, and both-channel/reference noise — are
    conservatively refused `AmbiguousPeak` by the same always-on dense
    absorbed hidden bound as direct impulse responses (offsets down to 0.001
    from every fitted delay; full threshold, observed residual amplitude) plus
    the raw-domain residual/SNR check and near-collinear ambiguity limit,
    never conclusive. Pure noisy measurement singles keep no fake second tap;
    under the unified always-on bound the tested noisy measurement singles
    (including small `1e-6`/`1e-5` speaker/reference noise and uniform >=0.005
    or Gaussian >=0.05 on the 128-sample chirp) are conservatively refused
    `AmbiguousPeak`, while literal exact clean model-atom singles and clean
    below-gate multi-taps accept with honest PSLR.
    Band-limited sinc test inputs remain subject to the documented
    reference-pulse resolution/PSLR tradeoff.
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
  no clear peak, ambiguous peak (coherent secondary-to-primary amplitude ratio
  at/above the PSLR gate, including noisy/shoulder/fractional multi-taps and
  resolved fractional-offset pairs), peak at search boundary,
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
~6.99 dB with an integer primary lag and a second residual lag),
deterministic amplitude-0.1 noise-cliff refusal with noisy pure-single
acceptance and an adversarial multi-tap/pure-arrival property matrix. Phase 4
r4 (`tests/auto_ta_phase4_r4_remediation.rs`) adds coherent residual
matched-filter/OMP regressions: exact noisy adjacent/shoulder R1 probes across
lengths/seeds/uniform/Gaussian noise, near-threshold small-noise seeds,
measurement-block chirp single/multi ratios, the full fractional-offset R2
matrix (`0..0.75`, `[1,0.9/1.0/0.6/0.51]` refused, `[1,0.4]` accepted with
honest PSLR and unblended fractional lags, triple-tap fractional cases,
cumulative-energy shoulders), R3 Gaussian-sigma-0.08 and one-sided
exact-zero-reference pure-single acceptance, clean fractional delta singles,
field-semantics checks for `second_peak_correlation_abs`, and a randomized
length/sample-rate/noise-type/above-gate/low-tap property matrix. Phase 4 r5
(`tests/auto_ta_phase4_r5_remediation.rs`) adds the fail-closed regressions:
full-range/out-of-window far separations (32-50 both sides), edge samples
`0/N-1` and fractional edge truncation, lengths 100-1000, noisy far taps,
measurement raw-output noise sweeps (30-seed pure noisy singles with no fake
second taps, uniform/Gaussian multi-taps A=.51/.52/.6/.9/1.0 refused with
bounded PSLR, reference-only/both-channel noise, longer chirp), fractional
near-threshold near-integer seed sweeps (`off .01/.05/.1/.25/.5/.75`,
A=.5012-.6), clean fractional-delta/r2-sep1/equal-close/narrowband/smooth-
singleton controls (under r13 continuous-shift Gaussian fractional singleton
controls conservatively refuse `AmbiguousPeak` while exact delta controls
remain accepted), L2 Gaussian-pulse/delta pure-single fail-closed checks, and a
randomized length/rate/noise/far/fractional adversarial property matrix
including cumulative multi-tap ratios and pure singletons. Phase 4 r6
(`tests/auto_ta_phase4_r6_remediation.rs`) adds the unified smooth/delta/raw-
measurement hidden-tap regressions: exact smooth Gaussian seed 500 plus
20-seed/A/sigma/edge/sign/fractional/uniform sweeps refused with no
conclusive proposals; exact raw-noise measurement chirp 0.2/0.4/0.8
20-seed sweeps refused; 180 pure noisy measurement singles with no fake
second taps (all noisy levels conservatively refused under the r9 floorless
absorbed bound; clean controls accepted); exact r6 R2 seeds conservatively
refused while low-noise counterparts may also conservatively refuse (accepted
ones report PSLR near true: delta 0.3/0.4/0.48 and smooth 0.4/0.48; exact
seed loops); accepted noisy singles reporting the structural hidden bound
rather than a noise-floor PSLR; a randomized smooth/measurement/noise
adversarial matrix (refusals allowed, accepted honest); and clean
delta/measurement golden/contract checks. Phase 4 r7
(`tests/auto_ta_phase4_r7_remediation.rs` plus the in-module geometry unit
tests) adds the near-collinear/edge-truncated hidden-arrival fail-closed
regressions and accepted-PSLR honesty sweeps: clean/noisy smooth near-collinear
pairs (sep 0.35/0.5, edges, fractional primaries, positive-only/sparse noise),
delta interior and edge p=0/N-1 fractional cases across lengths 128/256/512,
amplitudes 0.51-0.6, both signs, Gaussian/uniform noise, exact edge
orthogonalized-energy checks against independent truncated sums, clean smooth
single acceptance, exact measurement chirp R2 repros plus the 100-seed sweep
(conservative refusal, no overstatement), direct delta/smooth/both-channel
noise sweeps asserting accepted PSLR <= true + 0.2 dB (max <= 0.1 dB, mean <=
0), no accepted PSLR below the gate, and a randomized near-collinear/edge/
fractional/noise adversarial matrix. Phase 4 r8
(`tests/auto_ta_phase4_r8_remediation.rs`) adds the absorbed-offset/noise-peak
hidden-arrival and honest-PSLR regressions: exact delta/smooth/edge/amp/
reference-noise R1a/R1b repros and stratified sweeps across lengths
64/128/256/300/512, edges/interior, both signs, amplitudes 0.51/0.6, Gaussian
noise seeds/sigmas and reference noise (no conclusive above-gate proposals),
exact R2a/R2b below-gate repros plus seed sweeps (accepted PSLR error <= +0.2
dB or conservative `AmbiguousPeak` refusal), an absorbed near-collinear matrix
and clean controls (clean smooth/delta singles and clean below-gate multi-taps
accepted honestly, no fake second tap), and in-module geometry checks for the
untruncated reference autocorrelation/edge derivative correlation and
absorbed hidden bound. Phase 4 r9
(`tests/auto_ta_phase4_r9_remediation.rs` plus updated in-module geometry
tests) adds the unconditional hidden bound and floorless absorbed-scan
regressions: exact strong-far + hidden smooth/delta repros (0 conclusive
above-gate proposals, refusals clamped below gate), exact measurement chirp
sub-sample absorbed repros across seeds 1-5, noise amplitudes/types, both-
channel noise, len 128/256 and below-gate A=.48 honesty, exact wide-pulse
sigma_p=1.5 len 64/128/300 repros plus seed sweeps, canonical sigma_p=0.8 edge
seed2, delta sep 0.22/0.25/0.30/0.35 A .51/.6, a stratified measurement/ref-
noise matrix, randomized sweeps across smooth/delta offsets .15-.6, pulse
widths .8/1.5/2, lengths/edges/rates/noise/reference-noise (0 conclusive
above-gate accepts, accepted PSLR error <= +0.2 dB, refusals clamped below
gate), clean merged-class / single / measurement controls (the clean merged
delta control now fails closed under the r13 exact clean certificate; low-noise
far-multi-tap controls are conservatively refused under the r12 always-on low
floor), and geometry unit tests for the
floorless dense scan, wide-pulse and strong-multi hidden bounds, residual
inflation conversion, and observed-residual edge-merged lift. Phase 4 r10
(`tests/auto_ta_phase4_r10_remediation.rs`) adds the non-finite-ratio
fail-closed regressions: exact F1-F6 wide-pulse edge / reference-only / both
noise / strong-far+hidden / pure-single repros, wide-pulse edge
sigma/reference-noise/both-noise and strong-far+hidden length/sigma matrices,
pure-single edge/reference-noise matrices, all asserting `AmbiguousPeak`
refusals clamped just below gate (`5.999999999`), plus clean/noiseless legacy
single and low-noise controls and an assertion that no accepted noisy proposal
omits a finite PSLR; prior r4-r7 relaxed bounds were tightened to exact
conservative zero-acceptance counts. Prior r4-r8 noisy acceptance tolerances
were updated only to allow these conservative
`AmbiguousPeak` refusals; clean/golden/contract assertions are unchanged.
Phase 4 r11 (`tests/auto_ta_phase4_r11_remediation.rs` plus geometry unit
tests) closes the edge/fractional absorbed-offset gap: exact r11 edge/
fractional repros refuse `AmbiguousPeak` (clamped or honest below gate), a
delta fractional/edge-primary matrix across both ends, seps 0.10/0.105/0.11/
0.12/0.15, amplitudes 0.4/0.51/0.6, both signs, Gaussian/uniform noise and
speaker-only/reference-only/both-channel profiles with multiple seeds has zero
above-gate conclusive proposals and zero accepted PSLR overstatement above
+0.2 dB at sep >= 0.10, below-gate outcomes are honest or conservatively
refused, and clean/noiseless controls remain accepted and honest (low-noise
far multi-tap controls are conservatively refused under the always-on r12
floor). The fractional/edge scan floor is 0.001 samples (dense 0.001..0.009
plus 0.01..0.09); an exact regression matrix over
true seps 0.01/0.02/0.03/0.04/0.05/0.06/0.08/0.10, fractional edge primaries
0/0.5/1/1.5/2, amplitudes 0.51/0.6, sigma 1e-4/1e-3, both signs, seeds 1/7
and speaker-only/reference-only/both-channel Gaussian noise asserts zero
above-gate conclusive proposals (all 1920 cases refuse `AmbiguousPeak` below
gate) and no accepted PSLR overstatement above +0.2 dB. Phase 4 r12
(`tests/auto_ta_phase4_r12_remediation.rs`) closed the r12 R1/R2 bypasses:
the low-floor dense scan is always on for every noisy fit (geometry detection
removed from the decision path), non-finite gate/hidden ratios fail closed,
and residual-coherent observed amplitude always contributes. Under r13 its
clean controls were updated honestly: clean continuous-shift Gaussian
fractional goldens and clean merged delta/smooth controls now fail closed as
safe `AmbiguousPeak` below gate, while exact clean integer/fractional-delta,
delta-far, smooth-far and measurement controls remain accepted; exact R1
delta/smooth repros (including mirror, A=0.4, seps 0.105/0.11 and smooth
p=30.97) and R2 smooth/delta-edge repros (uniform/Gaussian/reference-only/both
at `1e-5` and `1e-6`, len 32/64/100) produce 0 proposals and 0 accepted PSLR
overstatement; broad delta (84 strict cases, seps 0.002-0.15 + 12 sub-0.001
boundary cases), smooth (148 cases, lengths 32-1024, pulse widths 1.5/2.0,
seps 0.001-0.15, amplitudes 0.4-0.6, sigma 1e-6-6e-3, Gaussian/uniform
speaker/reference/both, both signs, seeds 1/7) sweeps produce 0 proposals/0
above-gate accepts/0 overstatement; 22 clean-skip noise injections (`>=1e-6`)
are refused; low-noise far-multi controls are conservatively refused 15/15
(r9 0/3, r11 0/12). Phase 4 r13
(`tests/auto_ta_phase4_r13_remediation.rs`) closes R1 localized-support and R2
full-trace tiny-noise clean-skip bypasses: the clean skip is the literal
whole-trace roundoff-level exact model certificate (`<= 1e-13` relative
residual over every sample from an unjittered re-solve; no quiet/far subset
check and no residual allowance), the hidden bound always runs for non-clean
fits with no noise-floor cutoff and uses an explicit orthogonalized vector
(removing the ~`1e-12` cancellation floor in the low-offset hidden bound), and
legacy clean single diagnostics are guarded by the exact certificate. Exact R1
localized-support repros (smooth len 32/64/100 speaker/reference/both
localized uniform/Gaussian `1e-6`/`1e-5`; delta len 64/100 and edge len 32
localized `1e-6`/`1e-5`; 23 cases) and exact R2 full-trace tiny-noise repros
(smooth/delta merged sep .004-.02, uniform/Gaussian `1e-9`, speaker/reference;
5 cases) all refuse `AmbiguousPeak` clamped/honest below gate (0 proposals, 0
above-gate, 0 accepted overstatement). Sweeps: localized patterns
(full/support/peak/edge/quiet/far x speaker/reference/both, lengths 32-300,
uniform/Gaussian, amplitudes `1e-12`–`1e-5`; 1,608 cases) and full-trace
merged (delta/smooth, seps .002-.02, A .51/.6, levels `1e-9`/`1e-8`/`1e-7`,
speaker/reference/both, lengths 64/100; 900 cases) all produce 0 proposals and
0 accepted overstatement; exact clean controls (delta integer/fractional,
delta/smooth far multi, integer-shift smooth, measurement single/below-gate:
7) remain accepted, non-exact clean continuous-shift smooth fractional and
merged controls fail closed (7), and localized/full noise `1e-12`–`1e-5` on
exact golden delta singles denies the legacy clean skip (75 variants).

The Phase 4B tests add synthetic RBJ-helper scenarios (broad peak cut, narrow
deep cancellation not filled, editable target override, multi-position
averaging, cuts-only/boost budget, filter/slot/constraint limits, refusal
reasons, uncertainty summary, repeatability, bounded iterations, export
stability and pathological grids) and require no external data or hardware.

The crate adds no third-party dependencies. `zac009-simulator` now depends on
`zac009-analysis` so its `peq_response` module re-exports the single shared
implementation without changing simulator public API, labels or errors.
