//! Shared nominal channel-response model for ZAC Studio frontends (Q1-01).
//!
//! This module is the single response model consumed by the Qt bridge (and
//! reusable by the Tauri adapter): given one channel's *decoded* values it
//! produces selectable nominal traces — PEQ cascade, HPF, LPF and a combined
//! nominal channel transfer — plus the metadata that states exactly what is
//! included, excluded and assumed.
//!
//! # Model and evidence boundaries
//!
//! * **PEQ**: standard RBJ peaking biquads cascaded, sampled magnitude in dB
//!   (see [`crate::peq_response`]). The `N` in the octave-bandwidth to `Q`
//!   conversion `Q = sqrt(2**N) / (2**N - 1)` comes from the INFERRED raw
//!   encoding `N = raw * 0.01 + 0.05` (`HYPOTHESIS_STRONGLY_SUPPORTED` in
//!   `zac009-core`); the raw bandwidth word is **not** a direct Q and must
//!   never be read as one. Runtime verification of PEQ behaviour is limited
//!   to H3 Bank04 block 2 record r17 for the tested values; everything else
//!   is a nominal model over inferred encodings.
//! * **Sample rate**: the device DSP sample rate is **not verified**. The
//!   default 48 kHz is a clearly labelled nominal assumption
//!   ([`crate::peq_response::DEFAULT_SAMPLE_RATE_HZ`]); callers must surface
//!   `sample_rate_status` wherever these traces are shown.
//! * **Crossover**: only the HPF/LPF *cutoff frequencies* are decoded from
//!   r32 (Hz unit bench-verified on H8 for the tested values). Filter
//!   family, order and slope codes are UNKNOWN for ZAC-009. The HPF/LPF
//!   traces here are therefore an explicitly labelled **nominal**
//!   Butterworth 2nd-order (12 dB/oct) magnitude model
//!   ([`NOMINAL_CROSSOVER_ORDER`]) used only so the cutoff can be visualised;
//!   they are not claimed device truth, and no cutoff value is ever
//!   invented for a channel whose r32 word is unknown.
//! * **Gain**: the decoded r31 output gain (`(raw - 600) / 10` dB) is applied
//!   to the combined trace only when present. Polarity inversion and delay
//!   are magnitude-neutral: they never change a magnitude trace and are
//!   reported as excluded components instead of being silently dropped.
//! * **Excluded**: limiter/unknown records (r34..r36), routing (r33) and any
//!   acoustic/measuring behaviour are never modelled; a partial trace names
//!   every excluded part in `excluded_components`.
//!
//! All output is a calculated nominal model (`measured=false`), never a
//! measured acoustic response.

use std::fmt;

use crate::grid::{GridError, log_spaced_frequencies_within_nyquist};
use crate::peq_response::{
    CascadeError, DEFAULT_SAMPLE_RATE_HZ, PeqBandSpec, peq_cascade_response_db,
};

/// First plotted frequency in Hz (audio-band lower edge of the grid).
pub const RESPONSE_MIN_HZ: f64 = 20.0;
/// Last plotted frequency in Hz. Requires a sample rate above 40 kHz so the
/// endpoint stays strictly below Nyquist.
pub const RESPONSE_MAX_HZ: f64 = 20_000.0;
/// Default number of log-spaced grid points (20 Hz..20 kHz).
pub const RESPONSE_DEFAULT_POINTS: usize = 121;

/// Nominal crossover order used *only* for the labelled nominal HPF/LPF
/// magnitude model (2nd-order Butterworth, 12 dB/oct). The ZAC-009 crossover
/// family/order/slope are UNKNOWN; this is not device truth.
pub const NOMINAL_CROSSOVER_ORDER: u32 = 2;

/// `sample_rate_status` value when the caller explicitly supplied a rate.
pub const SAMPLE_RATE_STATUS_EXPLICIT: &str = "explicit_model_assumption_not_verified";
/// `sample_rate_status` value when the caller used the 48 kHz default.
pub const SAMPLE_RATE_STATUS_DEFAULTED: &str = "assumed_48000_not_verified";

/// Combined-trace status when both cutoffs are decoded (the crossover curve
/// is still only the nominal model, hence "nominal").
pub const COMBINED_STATUS_NOMINAL: &str = "nominal_includes_nominal_crossover_model";
/// Combined-trace status when a cutoff is unknown and therefore excluded.
pub const COMBINED_STATUS_PARTIAL: &str = "partial_excludes_unknown_crossover";

/// Whether the modelled values came from a device snapshot or a local draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseSource {
    /// Decoded device/simulator snapshot values.
    Snapshot,
    /// Local unsaved draft values (preview only, not written anywhere).
    Draft,
}

impl ResponseSource {
    /// Stable string label for JSON/UI.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Snapshot => "snapshot",
            Self::Draft => "draft",
        }
    }
}

/// Validation error for nominal channel-response construction.
#[derive(Debug, Clone, PartialEq)]
pub enum ResponseError {
    /// A floating-point input was NaN or infinite.
    NonFinite {
        /// Parameter name.
        field: &'static str,
    },
    /// A floating-point input that must be positive was not.
    NotPositive {
        /// Parameter name.
        field: &'static str,
    },
    /// Sample rate too low for the 20 Hz..20 kHz grid (must exceed 40 kHz).
    UnsupportedSampleRate {
        /// Rejected sample rate in Hz.
        sample_rate_hz: f64,
    },
    /// Frequency-grid construction failed.
    Grid(GridError),
    /// A PEQ band failed validation/evaluation.
    Peq(CascadeError),
    /// The caller could not decode the PEQ records at all (explicit
    /// unavailable state; never rendered as a flat 0 dB cascade).
    PeqDecodeFailed,
}

impl fmt::Display for ResponseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite { field } => write!(f, "{field} must be finite"),
            Self::NotPositive { field } => write!(f, "{field} must be > 0"),
            Self::UnsupportedSampleRate { sample_rate_hz } => write!(
                f,
                "sample_rate_hz {sample_rate_hz} does not support the 20 Hz..20 kHz \
                 grid below Nyquist (fs must exceed 40000 Hz)"
            ),
            Self::Grid(error) => write!(f, "frequency grid: {error}"),
            Self::Peq(error) => write!(f, "peq cascade: {error}"),
            Self::PeqDecodeFailed => write!(f, "peq decode failed (unavailable)"),
        }
    }
}

impl std::error::Error for ResponseError {}

/// One decoded-crossover cutoff marker (frequency only; no family claim).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossoverMarker {
    /// `"hpf_cutoff"` or `"lpf_cutoff"`.
    pub kind: &'static str,
    /// Decoded cutoff frequency in Hz.
    pub freq_hz: f64,
}

/// Inputs for one channel response build. Borrows the band slice so callers
/// keep ownership of decoded/draft records.
#[derive(Debug, Clone, Copy)]
pub struct ChannelInput<'a> {
    /// Public channel label (`H1`..`H10`).
    pub label: &'static str,
    /// Internal Bank04 block index (`0..=9`).
    pub block_index: u8,
    /// Snapshot vs draft provenance of every value below.
    pub source: ResponseSource,
    /// Decoded channel gain in dB, when known. Applied to `combined_db`.
    pub gain_db: Option<f64>,
    /// Evidence label for the gain value (surfaced in metadata).
    pub gain_evidence: &'static str,
    /// PEQ bands in cascade order (zero-gain bands are harmless no-ops).
    pub peq: &'a [PeqBandSpec],
    /// Decoded HPF cutoff in Hz, when known. Never invented.
    pub hpf_hz: Option<f64>,
    /// Decoded LPF cutoff in Hz, when known. Never invented.
    pub lpf_hz: Option<f64>,
    /// Model sample rate in Hz (assumption unless the caller verified it).
    pub sample_rate_hz: f64,
    /// Whether `sample_rate_hz` was defaulted by the caller (see the
    /// `SAMPLE_RATE_STATUS_*` constants).
    pub sample_rate_defaulted: bool,
    /// Number of log-spaced grid points, 20 Hz..20 kHz.
    pub points: usize,
    /// Polarity inversion flag. Magnitude-neutral: reported, never applied
    /// to a magnitude trace.
    pub polarity_inverted: bool,
    /// Delay in seconds. Magnitude-neutral: reported, never applied.
    pub delay_seconds: f64,
}

/// Nominal response traces plus full provenance metadata for one channel.
///
/// The four booleans are independent provenance facts surfaced verbatim to
/// frontends (`measured`, `gain_included`, `hpf_present`, `lpf_present`);
/// collapsing them into a state enum would lose orthogonal combinations.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelResponse {
    /// Public channel label (`H1`..`H10`).
    pub label: &'static str,
    /// Internal Bank04 block index (`0..=9`).
    pub block_index: u8,
    /// Snapshot vs draft provenance.
    pub source: ResponseSource,
    /// Always `false`: calculated nominal model, never a measurement.
    pub measured: bool,
    /// Sample rate used for the PEQ model (assumption; see status).
    pub sample_rate_hz: f64,
    /// `SAMPLE_RATE_STATUS_*` describing the sample-rate provenance.
    pub sample_rate_status: &'static str,
    /// Evidence label attached to the gain value.
    pub gain_evidence: &'static str,
    /// Gain in dB when decoded, else `None` (and `gain_included == false`).
    pub gain_db: Option<f64>,
    /// Whether the gain was added into `combined_db`.
    pub gain_included: bool,
    /// Whether an HPF cutoff was decoded (else the HPF trace is not modelled).
    pub hpf_present: bool,
    /// Whether an LPF cutoff was decoded (else the LPF trace is not modelled).
    pub lpf_present: bool,
    /// Decoded HPF cutoff marker, when present.
    pub hpf_marker: Option<CrossoverMarker>,
    /// Decoded LPF cutoff marker, when present.
    pub lpf_marker: Option<CrossoverMarker>,
    /// Combined-trace status (`COMBINED_STATUS_*`).
    pub combined_status: &'static str,
    /// Every component excluded from the traces, by name.
    pub excluded_components: Vec<&'static str>,
    /// Model assumptions and evidence limits, human-readable.
    pub assumptions: Vec<String>,
    /// Polarity flag echoed for the UI (magnitude-neutral).
    pub polarity_inverted: bool,
    /// Delay echoed for the UI (magnitude-neutral).
    pub delay_seconds: f64,
    /// Log-spaced grid frequencies in Hz, 20 Hz..20 kHz inclusive.
    pub frequencies_hz: Vec<f64>,
    /// PEQ cascade magnitude in dB (zeros when no bands are supplied).
    pub peq_db: Vec<f64>,
    /// Nominal HPF magnitude in dB (empty when `hpf_present == false`).
    pub hpf_db: Vec<f64>,
    /// Nominal LPF magnitude in dB (empty when `lpf_present == false`).
    pub lpf_db: Vec<f64>,
    /// Combined nominal magnitude in dB: PEQ + present nominal crossovers +
    /// gain when decoded. Polarity/delay do not affect magnitude.
    pub combined_db: Vec<f64>,
}

impl ChannelResponse {
    /// Convenience accessor returning `false` (never measured).
    #[must_use]
    pub const fn is_measured(&self) -> bool {
        self.measured
    }

    /// Build the default 48 kHz-assumed snapshot response for one channel.
    ///
    /// Equivalent to [`ChannelResponse::build`] with the default sample rate
    /// and [`RESPONSE_DEFAULT_POINTS`].
    ///
    /// # Errors
    ///
    /// Returns [`ResponseError`] for invalid sample rate/grid/band/gain or
    /// cutoff inputs.
    pub fn build_default(input: ChannelInput<'_>) -> Result<Self, ResponseError> {
        let mut input = input;
        input.sample_rate_hz = DEFAULT_SAMPLE_RATE_HZ;
        input.sample_rate_defaulted = true;
        input.points = RESPONSE_DEFAULT_POINTS;
        Self::build(&input)
    }

    /// Build nominal traces for one channel from decoded (or draft) values.
    ///
    /// # Errors
    ///
    /// Returns [`ResponseError`] when the sample rate cannot host the grid,
    /// a band is invalid, or gain/cutoff values are non-finite/non-positive.
    /// Unknown (absent) values are never errors: they exclude the component
    /// and name it in `excluded_components`.
    pub fn build(input: &ChannelInput<'_>) -> Result<Self, ResponseError> {
        let fs = require_positive_finite("sample_rate_hz", input.sample_rate_hz)?;
        if fs <= 2.0 * RESPONSE_MAX_HZ {
            return Err(ResponseError::UnsupportedSampleRate { sample_rate_hz: fs });
        }
        if let Some(gain_db) = input.gain_db {
            require_finite("gain_db", gain_db)?;
        }
        // Cutoffs must be positive finite when present; absence is excluded,
        // never synthesised.
        if let Some(hz) = input.hpf_hz {
            require_positive_finite("hpf_hz", hz)?;
        }
        if let Some(hz) = input.lpf_hz {
            require_positive_finite("lpf_hz", hz)?;
        }
        let delay_seconds = require_finite("delay_seconds", input.delay_seconds)?;

        let frequencies_hz = log_spaced_frequencies_within_nyquist(
            RESPONSE_MIN_HZ,
            RESPONSE_MAX_HZ,
            input.points,
            fs,
        )
        .map_err(ResponseError::Grid)?;
        let peq_db =
            peq_cascade_response_db(&frequencies_hz, input.peq, fs).map_err(ResponseError::Peq)?;

        // Absent/unknown crossover = EMPTY trace (never a flat 0 dB line:
        // an empty array is what a frontend renders as "not modelled").
        // The combined trace adds the present components only.
        let hpf_db = match input.hpf_hz {
            Some(cutoff) => nominal_highpass_db(&frequencies_hz, cutoff, NOMINAL_CROSSOVER_ORDER)?,
            None => Vec::new(),
        };
        let lpf_db = match input.lpf_hz {
            Some(cutoff) => nominal_lowpass_db(&frequencies_hz, cutoff, NOMINAL_CROSSOVER_ORDER)?,
            None => Vec::new(),
        };

        let gain_included = input.gain_db.is_some();
        let combined_db: Vec<f64> = frequencies_hz
            .iter()
            .enumerate()
            .map(|(index, _)| {
                let mut total = peq_db[index];
                if input.hpf_hz.is_some() {
                    total += hpf_db[index];
                }
                if input.lpf_hz.is_some() {
                    total += lpf_db[index];
                }
                if let Some(gain_db) = input.gain_db {
                    total += gain_db;
                }
                total
            })
            .collect();

        let both_cutoffs = input.hpf_hz.is_some() && input.lpf_hz.is_some();
        let combined_status = if both_cutoffs {
            COMBINED_STATUS_NOMINAL
        } else {
            COMBINED_STATUS_PARTIAL
        };

        let mut excluded_components: Vec<&'static str> = vec![
            "crossover_family_order_slope: UNKNOWN for ZAC-009 (nominal Butterworth \
             2nd-order magnitude model only, from decoded cutoffs)",
            "limiter_unknown_records_r34_r36: UNKNOWN, excluded",
            "routing_r33: not a magnitude-transfer component, excluded",
            "polarity_and_delay: magnitude-neutral, not applied to magnitude traces",
            "acoustic_measurement: not measured (calculated nominal model only)",
        ];
        if !both_cutoffs {
            if input.hpf_hz.is_none() {
                excluded_components.push("hpf_response: cutoff unknown, excluded");
            }
            if input.lpf_hz.is_none() {
                excluded_components.push("lpf_response: cutoff unknown, excluded");
            }
        }
        if !gain_included {
            excluded_components.push("channel_gain: unknown, not applied");
        }

        let sample_rate_status = if input.sample_rate_defaulted {
            SAMPLE_RATE_STATUS_DEFAULTED
        } else {
            SAMPLE_RATE_STATUS_EXPLICIT
        };
        let assumptions = vec![
            format!(
                "sample_rate: {fs} Hz is a nominal model assumption (device DSP rate NOT \
                 verified); audit against runtime evidence before claiming device truth"
            ),
            "peq: RBJ peaking-biquad cascade; octave bandwidth N from the INFERRED \
             raw*0.01+0.05 encoding (HYPOTHESIS_STRONGLY_SUPPORTED), Q = sqrt(2**N)/(2**N-1); \
             the raw bandwidth word is not a direct Q"
                .to_owned(),
            format!(
                "crossover: nominal Butterworth {NOMINAL_CROSSOVER_ORDER}nd-order (12 dB/oct) \
                 magnitude from decoded r32 cutoff Hz only; ZAC family/order/slope UNKNOWN"
            ),
            "gain: r31 output gain (raw-600)/10 dB applied to the combined trace only when \
             decoded; polarity/delay are magnitude-neutral"
                .to_owned(),
            "measured: false — calculated nominal filter response, not an acoustic \
             measurement and not proof of DSP effect"
                .to_owned(),
        ];

        Ok(Self {
            label: input.label,
            block_index: input.block_index,
            source: input.source,
            measured: false,
            sample_rate_hz: fs,
            sample_rate_status,
            gain_evidence: input.gain_evidence,
            gain_db: input.gain_db,
            gain_included,
            hpf_present: input.hpf_hz.is_some(),
            lpf_present: input.lpf_hz.is_some(),
            hpf_marker: input.hpf_hz.map(|freq_hz| CrossoverMarker {
                kind: "hpf_cutoff",
                freq_hz,
            }),
            lpf_marker: input.lpf_hz.map(|freq_hz| CrossoverMarker {
                kind: "lpf_cutoff",
                freq_hz,
            }),
            combined_status,
            excluded_components,
            assumptions,
            polarity_inverted: input.polarity_inverted,
            delay_seconds,
            frequencies_hz,
            peq_db,
            hpf_db,
            lpf_db,
            combined_db,
        })
    }
}

fn require_finite(field: &'static str, value: f64) -> Result<f64, ResponseError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ResponseError::NonFinite { field })
    }
}

fn require_positive_finite(field: &'static str, value: f64) -> Result<f64, ResponseError> {
    let value = require_finite(field, value)?;
    if value <= 0.0 {
        return Err(ResponseError::NotPositive { field });
    }
    Ok(value)
}

/// Nominal Butterworth low-pass magnitude in dB: `-10*log10(1 + (f/fc)^(2n))`.
/// Analog-prototype magnitude; labelled nominal (see module docs).
///
/// # Errors
///
/// Returns [`ResponseError`] for non-finite/non-positive inputs or a
/// non-finite result.
pub fn nominal_lowpass_db(
    freqs_hz: &[f64],
    cutoff_hz: f64,
    order: u32,
) -> Result<Vec<f64>, ResponseError> {
    nominal_crossover_db(freqs_hz, cutoff_hz, order, true)
}

/// Nominal Butterworth high-pass magnitude in dB: `-10*log10(1 + (fc/f)^(2n))`.
///
/// # Errors
///
/// Returns [`ResponseError`] for non-finite/non-positive inputs or a
/// non-finite result.
pub fn nominal_highpass_db(
    freqs_hz: &[f64],
    cutoff_hz: f64,
    order: u32,
) -> Result<Vec<f64>, ResponseError> {
    nominal_crossover_db(freqs_hz, cutoff_hz, order, false)
}

fn nominal_crossover_db(
    freqs_hz: &[f64],
    cutoff_hz: f64,
    order: u32,
    lowpass: bool,
) -> Result<Vec<f64>, ResponseError> {
    let cutoff_hz = require_positive_finite("cutoff_hz", cutoff_hz)?;
    if order == 0 {
        return Err(ResponseError::NotPositive { field: "order" });
    }
    let exponent = 2.0 * f64::from(order);
    let mut out = Vec::with_capacity(freqs_hz.len());
    for &freq_hz in freqs_hz {
        let freq_hz = require_positive_finite("freq_hz", freq_hz)?;
        let ratio = if lowpass {
            freq_hz / cutoff_hz
        } else {
            cutoff_hz / freq_hz
        };
        let value = -10.0 * (1.0 + ratio.powf(exponent)).log10();
        if !value.is_finite() {
            return Err(ResponseError::NonFinite {
                field: "crossover_response_db",
            });
        }
        out.push(value);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::peq_response::Bandwidth;

    const FS: f64 = 48_000.0;

    fn input(peq: &[PeqBandSpec]) -> ChannelInput<'_> {
        ChannelInput {
            label: "H1",
            block_index: 0,
            source: ResponseSource::Snapshot,
            gain_db: None,
            gain_evidence: "UNKNOWN",
            peq,
            hpf_hz: None,
            lpf_hz: None,
            sample_rate_hz: FS,
            sample_rate_defaulted: false,
            points: 121,
            polarity_inverted: false,
            delay_seconds: 0.0,
        }
    }

    fn at(response: &ChannelResponse, trace: &[f64], freq_hz: f64) -> f64 {
        // Log-frequency linear interpolation between grid neighbours so
        // golden comparisons are not biased by grid-point placement
        // (grid spacing is 1/3 octave; nearest-point error can reach
        // ~0.02 dB on steep slopes).
        let freqs = &response.frequencies_hz;
        if freq_hz <= freqs[0] {
            return trace[0];
        }
        if freq_hz >= *freqs.last().expect("grid") {
            return *trace.last().expect("trace");
        }
        let upper = freqs.partition_point(|f| *f < freq_hz);
        let (f_lo, f_hi) = (freqs[upper - 1], freqs[upper]);
        let t = (freq_hz.ln() - f_lo.ln()) / (f_hi.ln() - f_lo.ln());
        trace[upper - 1] + t * (trace[upper] - trace[upper - 1])
    }

    fn close(actual: f64, expected: f64, tolerance: f64) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "{actual} != {expected} within {tolerance}"
        );
        assert!(actual.is_finite(), "response must be finite");
    }

    #[test]
    fn unity_no_bands_no_gain_is_flat_zero() {
        let response = ChannelResponse::build(&input(&[])).expect("build");
        assert_eq!(response.frequencies_hz.len(), 121);
        assert!((response.frequencies_hz[0] - 20.0).abs() < 1e-9);
        assert!((response.frequencies_hz[120] - 20_000.0).abs() < 1e-6);
        for &db in &response.combined_db {
            close(db, 0.0, 1e-12);
        }
        assert!(!response.is_measured());
        assert!(!response.hpf_present && !response.lpf_present);
        assert_eq!(response.combined_status, COMBINED_STATUS_PARTIAL);
        assert!(
            response
                .excluded_components
                .iter()
                .any(|c| c.starts_with("hpf_response")),
            "missing cutoff must be named: {:?}",
            response.excluded_components
        );
        assert!(
            response
                .excluded_components
                .iter()
                .any(|c| c.starts_with("channel_gain"))
        );
    }

    #[test]
    fn single_peaking_band_matches_independent_golden() {
        // Independent golden values computed from the textbook RBJ formulas
        // (Python, pre-implementation): +6 dB at 1 kHz, Q=1.
        let bands = [PeqBandSpec::new(1000.0, 6.0, Bandwidth::Q(1.0))];
        let response = ChannelResponse::build(&input(&bands)).expect("build");
        close(at(&response, &response.peq_db, 1000.0), 6.0, 1e-2);
        close(
            at(&response, &response.peq_db, 100.0),
            0.065_186_887_2,
            1e-3,
        );
        close(
            at(&response, &response.peq_db, 10_000.0),
            0.047_601_908_6,
            1e-3,
        );
        // Near Nyquist the RBJ peaking magnitude returns to unity (0 dB).
        close(at(&response, &response.peq_db, 20_000.0), 0.0, 0.05);
    }

    #[test]
    fn octave_bandwidth_conversion_not_direct_q() {
        // N=1 octave -> Q = sqrt(2)/(2-1) = sqrt(2) ≈ 1.4142135624, and the
        // peaking gain at centre still equals the band gain exactly.
        let bands = [PeqBandSpec::new(1000.0, 6.0, Bandwidth::Octaves(1.0))];
        let response = ChannelResponse::build(&input(&bands)).expect("build");
        close(at(&response, &response.peq_db, 1000.0), 6.0, 1e-2);
        // A direct-Q misreading (Q=1 for raw 100) would differ off-centre;
        // assert the octave-converted curve instead.
        let direct_q = [PeqBandSpec::new(1000.0, 6.0, Bandwidth::Q(1.0))];
        let direct = ChannelResponse::build(&input(&direct_q)).expect("build");
        assert!(
            (at(&response, &response.peq_db, 2000.0) - at(&direct, &direct.peq_db, 2000.0)).abs()
                > 0.05,
            "octave-converted and direct-Q curves must differ off-centre"
        );
    }

    #[test]
    fn cascade_matches_independent_golden() {
        // Golden (independent RBJ): 1 kHz +6 dB Q1 and 4 kHz -3 dB Q1.
        let bands = [
            PeqBandSpec::new(1000.0, 6.0, Bandwidth::Q(1.0)),
            PeqBandSpec::new(4000.0, -3.0, Bandwidth::Q(1.0)),
        ];
        let response = ChannelResponse::build(&input(&bands)).expect("build");
        close(
            at(&response, &response.peq_db, 1000.0),
            5.806_697_716_2,
            1e-2,
        );
        close(
            at(&response, &response.peq_db, 4000.0),
            -2.594_688_255_6,
            1e-2,
        );
    }

    #[test]
    fn nominal_crossover_golden_and_markers() {
        // Independent golden Butterworth values: -3.010_299_956_6 dB at cutoff
        // for any order; 2nd-order at 2x cutoff = -12.304_489_213_8 dB.
        let mut spec = input(&[]);
        spec.hpf_hz = Some(1000.0);
        spec.lpf_hz = Some(1000.0);
        let response = ChannelResponse::build(&spec).expect("build");
        close(
            at(&response, &response.lpf_db, 1000.0),
            -3.010_299_956_6,
            1e-2,
        );
        close(
            at(&response, &response.lpf_db, 2000.0),
            -12.304_489_213_8,
            1e-3,
        );
        close(
            at(&response, &response.hpf_db, 1000.0),
            -3.010_299_956_6,
            1e-2,
        );
        close(
            at(&response, &response.hpf_db, 500.0),
            -12.304_489_213_8,
            1e-3,
        );
        assert_eq!(response.hpf_marker.expect("marker").freq_hz, 1000.0);
        assert_eq!(response.lpf_marker.expect("marker").freq_hz, 1000.0);
        assert_eq!(response.combined_status, COMBINED_STATUS_NOMINAL);
        // Butterworth still passes deep in-band: ~0 dB at 10x below LP cutoff.
        close(
            at(&response, &response.lpf_db, 100.0),
            -0.000_434_272_8,
            1e-3,
        );
    }

    #[test]
    fn gain_included_only_when_decoded() {
        let bands = [PeqBandSpec::new(1000.0, 6.0, Bandwidth::Q(1.0))];
        let mut with_gain = input(&bands);
        with_gain.gain_db = Some(-3.0);
        with_gain.gain_evidence = "VERIFIED_RUNTIME";
        let gained = ChannelResponse::build(&with_gain).expect("build");
        assert!(gained.gain_included);
        close(at(&gained, &gained.combined_db, 1000.0), 3.0, 1e-2);

        let plain = ChannelResponse::build(&input(&bands)).expect("build");
        assert!(!plain.gain_included);
        close(at(&plain, &plain.combined_db, 1000.0), 6.0, 1e-2);
    }

    #[test]
    fn polarity_and_delay_do_not_change_magnitude() {
        let bands = [PeqBandSpec::new(1000.0, 6.0, Bandwidth::Q(1.0))];
        let base = ChannelResponse::build(&input(&bands)).expect("build");
        let mut flipped = input(&bands);
        flipped.polarity_inverted = true;
        flipped.delay_seconds = 0.004;
        let flipped = ChannelResponse::build(&flipped).expect("build");
        assert_eq!(base.peq_db, flipped.peq_db);
        assert_eq!(base.combined_db, flipped.combined_db);
        assert!(flipped.polarity_inverted);
        assert!((flipped.delay_seconds - 0.004).abs() < 1e-15);
        assert!(
            flipped
                .excluded_components
                .iter()
                .any(|c| c.starts_with("polarity_and_delay"))
        );
    }

    #[test]
    fn invalid_inputs_fail_closed_and_boundaries_are_finite() {
        // Sample rate too low for the 20 kHz endpoint.
        let mut low_fs = input(&[]);
        low_fs.sample_rate_hz = 32_000.0;
        assert!(matches!(
            ChannelResponse::build(&low_fs),
            Err(ResponseError::UnsupportedSampleRate { .. })
        ));
        // Non-finite gain.
        let mut bad_gain = input(&[]);
        bad_gain.gain_db = Some(f64::NAN);
        assert!(matches!(
            ChannelResponse::build(&bad_gain),
            Err(ResponseError::NonFinite { field: "gain_db" })
        ));
        // Non-positive cutoff (0 Hz must never be modelled as a real cutoff).
        let mut bad_cutoff = input(&[]);
        bad_cutoff.hpf_hz = Some(0.0);
        assert!(matches!(
            ChannelResponse::build(&bad_cutoff),
            Err(ResponseError::NotPositive { field: "hpf_hz" })
        ));
        // Band centre at/above Nyquist is rejected by the PEQ evaluator.
        let bands = [PeqBandSpec::new(24_000.0, 6.0, Bandwidth::Q(1.0))];
        assert!(ChannelResponse::build(&input(&bands)).is_err());
        // Band centre just below Nyquist still yields finite traces.
        let bands = [PeqBandSpec::new(23_900.0, 6.0, Bandwidth::Q(1.0))];
        let response = ChannelResponse::build(&input(&bands)).expect("build");
        assert!(response.peq_db.iter().all(|v| v.is_finite()));
        assert!(response.combined_db.iter().all(|v| v.is_finite()));
        // Too few grid points.
        let mut few = input(&[]);
        few.points = 1;
        assert!(matches!(
            ChannelResponse::build(&few),
            Err(ResponseError::Grid(_))
        ));
    }

    #[test]
    fn draft_and_snapshot_sources_are_labelled() {
        let mut draft = input(&[]);
        draft.source = ResponseSource::Draft;
        let response = ChannelResponse::build(&draft).expect("build");
        assert_eq!(response.source, ResponseSource::Draft);
        assert_eq!(response.source.as_str(), "draft");
        let snapshot = ChannelResponse::build(&input(&[])).expect("build");
        assert_eq!(snapshot.source.as_str(), "snapshot");
        assert_eq!(snapshot.sample_rate_status, SAMPLE_RATE_STATUS_EXPLICIT);
    }

    #[test]
    fn default_build_uses_assumed_48khz_label() {
        let response = ChannelResponse::build_default(input(&[])).expect("build");
        assert!((response.sample_rate_hz - 48_000.0).abs() < 1e-9);
        assert_eq!(response.sample_rate_status, SAMPLE_RATE_STATUS_DEFAULTED);
        assert!(
            response
                .assumptions
                .iter()
                .any(|a| a.contains("NOT") && a.contains("verified")),
            "assumption must warn: {:?}",
            response.assumptions
        );
    }

    #[test]
    fn absent_crossover_traces_are_empty_not_flat() {
        // Q1-07 Medium-3: absent HPF/LPF must not be a flat 0 dB trace.
        let plain = ChannelResponse::build(&input(&[])).expect("build");
        assert!(!plain.hpf_present && !plain.lpf_present);
        assert_eq!(
            plain.hpf_db,
            [] as [f64; 0],
            "absent HPF trace must be empty"
        );
        assert_eq!(
            plain.lpf_db,
            [] as [f64; 0],
            "absent LPF trace must be empty"
        );
        assert_eq!(plain.combined_status, COMBINED_STATUS_PARTIAL);
        assert!(plain.combined_db.iter().all(|v| *v == 0.0));

        let mut only_hpf = input(&[]);
        only_hpf.hpf_hz = Some(1000.0);
        let r = ChannelResponse::build(&only_hpf).expect("build");
        assert!(r.hpf_present && !r.lpf_present);
        assert_eq!(r.hpf_db.len(), r.frequencies_hz.len());
        assert_eq!(r.lpf_db, [] as [f64; 0]);
        assert_eq!(r.combined_status, COMBINED_STATUS_PARTIAL);
        // Combined carries the present HPF component only (plus peq=0).
        assert_eq!(r.combined_db, r.hpf_db);
    }

    #[test]
    fn peq_decode_failed_error_is_explicit() {
        // Q1-07 Low L1 variant surface in the analysis model.
        let e = ResponseError::PeqDecodeFailed;
        assert!(e.to_string().contains("decode failed"), "{e}");
        assert_eq!(e.to_string(), "peq decode failed (unavailable)");
    }
}
