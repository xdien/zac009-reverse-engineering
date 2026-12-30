//! Q1-01 shared nominal response model wiring for the Qt bridge.
//!
//! Converts one decoded Bank04 block (via `zac009-core` field codecs) into
//! the shared nominal traces from `zac009-analysis::response`, and emits
//! the per-channel `response` JSON object embedded in snapshot/export
//! documents. Formula/evidence boundaries live in that module; this file
//! only maps decoded fields to inputs and explicitly excludes anything
//! whose encoding is unknown (no cutoff/gain is ever invented here).

use serde_json::{Value, json};
use zac009_analysis::response::{ChannelInput, ChannelResponse, ResponseSource};
use zac009_core::ChannelId;
use zac009_core::fields::crossover::decode_r32;
use zac009_core::fields::output::decode_output;
use zac009_core::fields::peq::{PeqBand, decode_block as decode_peq_block};

fn evidence_label(evidence: &zac009_core::evidence::FieldEvidence) -> String {
    evidence.class.as_str().to_owned()
}

/// Build the nominal channel response from one decoded Bank04 block.
///
/// Decoding failures degrade per-component (PEQ unknown -> excluded, gain
/// unknown -> not applied, cutoff unknown -> excluded) rather than failing
/// the whole channel.
///
/// # Errors
///
/// Propagates [`zac009_analysis::response::ResponseError`] only for invalid
/// *values* (non-finite/non-positive cutoffs, band centres at/above the
/// assumed Nyquist, or a sample rate that cannot host the grid).
pub fn response_for_block(
    channel: ChannelId,
    block: &[u8],
    source: ResponseSource,
) -> Result<ChannelResponse, zac009_analysis::response::ResponseError> {
    let (gain_db, gain_evidence, polarity_inverted, delay_seconds) = match decode_output(block) {
        Ok(state) => (
            Some(state.gain.gain_db),
            evidence_label(state.gain.evidence),
            state.polarity.inverted.unwrap_or(false),
            state.time.inferred_delay_ms / 1000.0,
        ),
        Err(_) => (None, "UNKNOWN".to_owned(), false, 0.0),
    };
    let (hpf_hz, lpf_hz) = match decode_r32(block) {
        // A decoded 0 Hz cutoff word is not a usable cutoff: treat it as
        // unknown (excluded) instead of modelling a 0 Hz filter.
        Ok(state) => (
            filter_cutoff(state.hpf_freq.hz),
            filter_cutoff(state.lpf_freq.hz),
        ),
        Err(_) => (None, None),
    };
    let bands: Vec<zac009_analysis::PeqBandSpec> =
        match decode_peq_block(block, Some(channel.block_index())) {
            Ok(decoded) => decoded.bands.iter().map(band_spec).collect(),
            // Q1-07 L1: a PEQ decode failure is an explicit unavailable
            // state, never an invented flat 0 dB cascade.
            Err(_) => {
                return Err(zac009_analysis::response::ResponseError::PeqDecodeFailed);
            }
        };
    let gain_evidence: &'static str = Box::leak(gain_evidence.into_boxed_str());
    ChannelResponse::build_default(ChannelInput {
        label: channel.label(),
        block_index: channel.block_index(),
        source,
        gain_db,
        gain_evidence,
        peq: &bands,
        hpf_hz,
        lpf_hz,
        sample_rate_hz: zac009_analysis::DEFAULT_SAMPLE_RATE_HZ,
        sample_rate_defaulted: true,
        points: zac009_analysis::RESPONSE_DEFAULT_POINTS,
        polarity_inverted,
        delay_seconds,
    })
}

fn filter_cutoff(hz: u16) -> Option<f64> {
    if hz == 0 { None } else { Some(f64::from(hz)) }
}

fn band_spec(band: &PeqBand) -> zac009_analysis::PeqBandSpec {
    zac009_analysis::PeqBandSpec::new(
        f64::from(band.freq.hz),
        band.gain.db,
        zac009_analysis::Bandwidth::Raw(i64::from(band.bandwidth.raw)),
    )
}

/// Round a dB value for wire payloads (4 decimals keeps curves smooth while
/// bounding JSON size; plotting precision needs no more).
fn round4(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

fn trace_json(values: &[f64]) -> Vec<Value> {
    values.iter().map(|v| json!(round4(*v))).collect()
}

/// JSON object for one channel's nominal traces + metadata (schema in
/// `docs/architecture/q1-01-audit-response.md`).
#[must_use]
pub fn response_json(response: &ChannelResponse) -> Value {
    json!({
        "model_status": "nominal_unmeasured",
        "measured": false,
        "source": response.source.as_str(),
        "channel": response.label,
        "block_index": response.block_index,
        "sample_rate_hz": response.sample_rate_hz,
        "sample_rate_status": response.sample_rate_status,
        "gain_db": response.gain_db,
        "gain_included": response.gain_included,
        "gain_evidence": response.gain_evidence,
        "hpf_present": response.hpf_present,
        "lpf_present": response.lpf_present,
        "crossover_markers": [
            response.hpf_marker.map(|m| json!({"kind": m.kind, "freq_hz": m.freq_hz})),
            response.lpf_marker.map(|m| json!({"kind": m.kind, "freq_hz": m.freq_hz})),
        ],
        "nominal_crossover_order": zac009_analysis::NOMINAL_CROSSOVER_ORDER,
        "combined_status": response.combined_status,
        "excluded_components": response.excluded_components,
        "assumptions": response.assumptions,
        "polarity_inverted": response.polarity_inverted,
        "delay_seconds": response.delay_seconds,
        "points": response.frequencies_hz.len(),
        "frequencies_hz": response.frequencies_hz.iter().map(|f| json!(round4(*f))).collect::<Vec<_>>(),
        "traces": {
            "peq_db": trace_json(&response.peq_db),
            "hpf_db": trace_json(&response.hpf_db),
            "lpf_db": trace_json(&response.lpf_db),
            "combined_db": trace_json(&response.combined_db),
        },
    })
}

/// Nominal response JSON for a decoded block, or an explicit unavailable
/// object when the model rejects the values (the UI must show a cause).
#[must_use]
pub fn response_json_for_block(channel: ChannelId, block: &[u8]) -> Value {
    match response_for_block(channel, block, ResponseSource::Snapshot) {
        Ok(response) => response_json(&response),
        Err(error) => json!({
            "model_status": "unavailable",
            "measured": false,
            "source": "snapshot",
            "channel": channel.label(),
            "block_index": channel.block_index(),
            "error": error.to_string(),
            "excluded_components": ["peq_response: decode failed, excluded (no flat trace synthesised)"],
            "traces": { "peq_db": [], "hpf_db": [], "lpf_db": [], "combined_db": [] },
            "frequencies_hz": [],
        }),
    }
}
