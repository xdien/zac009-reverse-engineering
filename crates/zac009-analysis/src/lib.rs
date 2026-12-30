//! Offline measurement analysis foundation for ZAC Studio (Phase 4A).
//!
//! This is a pure library: no filesystem, network, audio, HID/USB/UART or
//! hardware access, and no UI dependencies. All functions operate on values,
//! byte slices or string slices supplied by the caller. It currently provides:
//!
//! * [`peq_response`] — the shared nominal RBJ peaking-biquad model (also
//!   re-exported by `zac009-simulator`), complex response/phase, frequency
//!   grids and cascades. Always labeled `nominal-unmeasured` /
//!   `INFERRED_NOMINAL_MODEL`; never a measured response.
//! * [`fft`] / [`window`] — deterministic radix-2 FFT/IFFT with explicit
//!   padding/truncation policy, periodic windows with coherent gain/ENBW and
//!   one-sided magnitude/dB spectrum helpers.
//! * [`transfer`] — regularized FFT deconvolution from equal-length,
//!   same-rate input/output blocks with diagnostics, circular impulse
//!   response and multi-frame magnitude-squared coherence. Relative and
//!   uncalibrated; never calibrated SPL.
//! * [`wav`] / [`measurement`] — strict pure-byte WAV (PCM 16/24/32, float32,
//!   multichannel) and CSV measurement import with typed errors, units,
//!   metadata and explicit uncalibrated warnings.
//! * [`units`] — validated dB/linear/phase/angular conversions.
//! * [`auto_eq`] — Phase 4B deterministic offline Auto EQ proposal optimizer.
//! * [`auto_ta`] — Phase 4C manual distance calculator and gated acoustic
//!   relative-arrival estimator with fractional-sample interpolation, raw
//!   policy comparison and deterministic exports. Proposal only; never applied.
//!
//! Live audio acquisition is intentionally absent in Phase 4A; a future
//! capture adapter is expected to produce the same validated sample/measurement
//! values consumed here (see the crate README for the adapter boundary).

#![forbid(unsafe_code)]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::doc_markdown,
    clippy::missing_errors_doc,
    clippy::module_name_repetitions,
    clippy::must_use_candidate,
    clippy::similar_names,
    clippy::too_many_lines
)]

pub mod auto_eq;
pub mod auto_ta;
pub mod complex;
pub mod fft;
pub mod grid;
pub mod measurement;
pub mod peq_response;
pub mod response;
pub mod transfer;
pub mod units;
pub mod wav;
pub mod window;

pub use auto_eq::{
    AUTO_EQ_CLASSIFICATION, AUTO_EQ_LABEL, AUTO_EQ_POLICY_NOTE, AUTO_EQ_PROPOSAL_VERSION,
    AutoEqConstraints, AutoEqInput, AutoEqProposal, AutoEqRefusal, AutoEqResult, BandDirection,
    ComparisonMetrics, EffectiveMeasurement, MAX_ABS_LEVEL_DB, MAX_BAND_SLOTS_LIMIT,
    MAX_BOOST_DB_LIMIT, MAX_CUT_DB_LIMIT, MAX_FILTER_FREQ_HZ, MAX_ITERATIONS_LIMIT,
    MAX_OCTAVE_BANDWIDTH, MAX_TOTAL_BOOST_BUDGET_DB_LIMIT, MIN_ANALYSIS_POINTS, MIN_FILTER_FREQ_HZ,
    MIN_OCTAVE_BANDWIDTH, MeasurementFlags, MeasurementInput, MeasurementPosition,
    MeasurementUnits, OptimizerRegularization, OptimizerSummary, PositionAveraging, ProposalFlags,
    ProposalStatus, ProposalWarning, ProposedPeqBand, RefusalReason, RegionResidual,
    ResidualConfidence, ResidualIssue, ResidualReason, ResidualUncertaintySummary, ResponseMetrics,
    StopReason, TargetCurve, TargetSource, TargetSpec, TargetUsed, optimize_auto_eq,
    proposal_bands_to_csv, proposal_diagnostics_to_csv, proposal_to_json, refusal_to_json,
};
pub use auto_ta::*;
pub use complex::Complex;
pub use fft::{
    FftLengthPolicy, FftOutput, MAX_FFT_LENGTH, SignalError, fft_complex, fft_radix2, fft_real,
    ifft_radix2, plan_transform_length,
};
pub use grid::{
    GridError, dedupe_frequency_grid, interpolate_db_curve, log_spaced_frequencies,
    log_spaced_frequencies_within_nyquist, validate_frequency_grid,
    validate_frequency_grid_with_sample_rate,
};
pub use measurement::{
    MAX_CSV_BYTES, MAX_MEASUREMENT_ROWS, MagnitudeUnit, Measurement, MeasurementError,
    MeasurementMetadata, MeasurementWarning, PhaseUnit, parse_measurement_csv,
    parse_measurement_csv_bytes,
};
pub use peq_response::{
    Bandwidth, CascadeError, DEFAULT_SAMPLE_RATE_HZ, NominalPeqBandComplexResponse,
    NominalPeqBandResponse, NominalPeqCascadeResponse, NominalPeqResponse,
    PEQ_RESPONSE_ASSUMPTIONS, PEQ_RESPONSE_CLASSIFICATION, PEQ_RESPONSE_LABEL, PEQ_RESPONSE_MODEL,
    PeqBandSpec, PeqResponseError, bandwidth_oct_to_q, bandwidth_raw_to_oct,
    nominal_peq_band_complex_response, nominal_peq_band_response_db, nominal_peq_cascade_response,
    nominal_peq_response_db, nominal_peq_response_delta_db, peq_band_response_complex,
    peq_band_response_db, peq_band_response_delta_db, peq_cascade_complex_response,
    peq_cascade_db_sum, peq_cascade_response_db, peq_response_complex, peq_response_db,
    peq_response_delta_db,
};
pub use response::{
    COMBINED_STATUS_NOMINAL, COMBINED_STATUS_PARTIAL, ChannelInput, ChannelResponse,
    CrossoverMarker, NOMINAL_CROSSOVER_ORDER, RESPONSE_DEFAULT_POINTS, RESPONSE_MAX_HZ,
    RESPONSE_MIN_HZ, ResponseError, ResponseSource, SAMPLE_RATE_STATUS_DEFAULTED,
    SAMPLE_RATE_STATUS_EXPLICIT, nominal_highpass_db, nominal_lowpass_db,
};
pub use transfer::{
    CoherenceEstimate, TRANSFER_RESPONSE_CLASSIFICATION, TRANSFER_RESPONSE_LABEL,
    TRANSFER_RESPONSE_NOTE, TransferConfig, TransferDiagnostics, TransferFlag, TransferResponse,
    estimate_coherence, estimate_transfer_response,
};
pub use units::{
    UnitError, db_to_linear, hz_to_radians_per_sample, linear_to_db, phase_degrees_to_radians,
    phase_radians_to_degrees,
};
pub use wav::{
    MAX_WAV_BYTES, MAX_WAV_CHANNELS, MAX_WAV_FRAMES, WavEncoding, WavError, WavFile, WavWarning,
    parse_wav,
};
pub use window::{Spectrum, Window, WindowKind, apply_window, one_sided_spectrum};
