//! The verified, reverse-engineered writable-parameter matrix.
//!
//! Every row is taken from actual `zac009-core` evidence
//! (`FIELD_EVIDENCE`, `validate_record_mutation`, typed field codecs) —
//! nothing is invented here. Only fields with `VERIFIED_RUNTIME` functional
//! evidence *and* a core mutation-policy gate are listed. Each row pins the
//! **runtime-tested scope** (channel/block/record + tested raw values): the
//! harness writes only inside that scope, with a deterministic alternate
//! chosen from the tested values. Broader candidate/software ranges are
//! recorded for documentation but are never written by the harness.
//!
//! Explicitly excluded (never written): limiter/r34..r36, r31 bytes 6..7,
//! crossover type/slope/filter codes, all globals (G0/G1/G2), routing mode,
//! PEQ pads, and any `Unknown`/`DecodeOnly`/`Unsupported` field. See
//! [`EXCLUDED_PARAMETERS`].

use zac009_core::ChannelId;
use zac009_core::evidence::EvidenceClass;

/// Kind of a verified parameter case (drives the core patcher used).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterKind {
    /// PEQ band field inside `r00..r30`.
    Peq,
    /// Output `r31` enable byte.
    OutputEnable,
    /// Output `r31` polarity byte.
    OutputPolarity,
    /// Output `r31` gain word.
    OutputGain,
    /// Output `r31` time-alignment word.
    OutputTimeAlignment,
    /// Crossover `r32` HPF frequency word.
    CrossoverHpfFreq,
    /// Crossover `r32` LPF frequency word.
    CrossoverLpfFreq,
    /// Routing `r33` lane byte.
    RoutingLane,
}

/// One verified-parameter verification case.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterCase {
    /// Stable parameter id (evidence key style), unique in the matrix.
    pub id: &'static str,
    /// Human-readable field label.
    pub field: &'static str,
    /// Kind (selects the core codec/patcher).
    pub kind: ParameterKind,
    /// Public channel (`H1`..=`H10`) of the runtime-tested scope.
    pub channel: &'static str,
    /// Internal Bank04 block index (`channel_number - 1`).
    pub block: u8,
    /// Bank04 record index (`r00..r33`).
    pub record: u8,
    /// Field offset within the record (bytes).
    pub field_offset_in_record: usize,
    /// Field size in bytes.
    pub field_size: usize,
    /// PEQ band index for [`ParameterKind::Peq`]; `None` otherwise.
    pub band_index: Option<u8>,
    /// Routing lane index for [`ParameterKind::RoutingLane`].
    pub lane_index: Option<u8>,
    /// Runtime-tested raw values forming BOTH the legal harness window and
    /// the source of the deterministic alternate. The harness refuses to
    /// run a case whose baseline raw value is outside this set.
    pub verified_raw_values: &'static [u32],
    /// Documentation-only broader candidate/software range (min, max).
    /// **Never** written by the harness beyond `verified_raw_values`.
    pub documented_candidate_range: Option<(u32, u32)>,
    /// Safe deterministic alternate derivation: pick the first verified
    /// value different from the baseline (see `runner`).
    pub alternate_rule: &'static str,
    /// Evidence class of the functional claim.
    pub evidence_class: EvidenceClass,
    /// Evidence basis (short; full text lives in `zac009-core` evidence).
    pub evidence_basis: &'static str,
    /// Expected decoded effect, as a stable short label.
    pub expected_readback: &'static str,
    /// Expected restore outcome.
    pub expected_restore: &'static str,
}

/// The verified parameter matrix (10 cases; all `VERIFIED_RUNTIME` scope).
pub const VERIFIED_PARAMETER_MATRIX: &[ParameterCase] = &[
    ParameterCase {
        id: "peq.freq.h3.r17",
        field: "eq.freq",
        kind: ParameterKind::Peq,
        channel: "H3",
        block: 2,
        record: 17,
        field_offset_in_record: 0,
        field_size: 2,
        band_index: Some(17),
        lane_index: None,
        verified_raw_values: &[775, 1250],
        documented_candidate_range: Some((20, 20_000)),
        alternate_rule: "other value of {775,1250} Hz (TEST-013)",
        evidence_class: EvidenceClass::VerifiedRuntime,
        evidence_basis: "TEST-013 H3 Bank04 block2 r17; freq 775<->1250 moved PEQ center",
        expected_readback: "decoded freq_raw == alternate; block diff confined to r17 bytes 0..2",
        expected_restore: "whole block byte/hash identical to baseline",
    },
    ParameterCase {
        id: "peq.gain.h3.r17",
        field: "eq.gain",
        kind: ParameterKind::Peq,
        channel: "H3",
        block: 2,
        record: 17,
        field_offset_in_record: 2,
        field_size: 2,
        band_index: Some(17),
        lane_index: None,
        verified_raw_values: &[540, 593],
        documented_candidate_range: Some((0, 1200)),
        alternate_rule: "other value of {540,593} raw (TEST-010/012/013)",
        evidence_class: EvidenceClass::VerifiedRuntime,
        evidence_basis: "TEST-010/012/013 H3 block2 r17; gain raw 593<->540",
        expected_readback: "decoded gain_raw == alternate; block diff confined to r17 bytes 2..4",
        expected_restore: "whole block byte/hash identical to baseline",
    },
    ParameterCase {
        id: "peq.bandwidth.h3.r17",
        field: "eq.bandwidth (eq.q)",
        kind: ParameterKind::Peq,
        channel: "H3",
        block: 2,
        record: 17,
        field_offset_in_record: 4,
        field_size: 2,
        band_index: Some(17),
        lane_index: None,
        verified_raw_values: &[112, 224],
        documented_candidate_range: Some((0, 1000)),
        alternate_rule: "other value of {112,224} raw (TEST-012)",
        evidence_class: EvidenceClass::VerifiedRuntime,
        evidence_basis: "TEST-012 H3 block2 r17; bandwidth raw 112<->224",
        expected_readback: "decoded bandwidth_raw == alternate; block diff confined to r17 bytes 4..6",
        expected_restore: "whole block byte/hash identical to baseline",
    },
    ParameterCase {
        id: "output.enable.h8",
        field: "output.enable",
        kind: ParameterKind::OutputEnable,
        channel: "H8",
        block: 7,
        record: 31,
        field_offset_in_record: 0,
        field_size: 1,
        band_index: None,
        lane_index: None,
        verified_raw_values: &[0, 1],
        documented_candidate_range: None,
        alternate_rule: "1 - baseline (TEST-008A M1/M2)",
        evidence_class: EvidenceClass::VerifiedRuntime,
        evidence_basis: "TEST-008A H8 r31+0 0x00<->0x01",
        expected_readback: "decoded enable raw == alternate (0/1 only)",
        expected_restore: "whole block byte/hash identical to baseline",
    },
    ParameterCase {
        id: "output.polarity.h3",
        field: "output.polarity",
        kind: ParameterKind::OutputPolarity,
        channel: "H3",
        block: 2,
        record: 31,
        field_offset_in_record: 1,
        field_size: 1,
        band_index: None,
        lane_index: None,
        verified_raw_values: &[0, 1],
        documented_candidate_range: None,
        alternate_rule: "1 - baseline (H3 A/B/A runtime validation)",
        evidence_class: EvidenceClass::VerifiedRuntime,
        evidence_basis: "H3 Bank04 block2 r31[1] 0<->1 write/readback verified",
        expected_readback: "decoded polarity raw == alternate (0/1 only)",
        expected_restore: "whole block byte/hash identical to baseline",
    },
    ParameterCase {
        id: "output.gain.h8",
        field: "output.gain",
        kind: ParameterKind::OutputGain,
        channel: "H8",
        block: 7,
        record: 31,
        field_offset_in_record: 2,
        field_size: 2,
        band_index: None,
        lane_index: None,
        verified_raw_values: &[480, 600],
        documented_candidate_range: Some((480, 600)),
        alternate_rule: "other endpoint of verified window {480,600} (TEST-006)",
        evidence_class: EvidenceClass::VerifiedRuntime,
        evidence_basis: "TEST-006 H8 r31+2..3 gain raw 480..600 window; endpoints 480/600",
        expected_readback: "decoded gain raw == alternate within 480..=600",
        expected_restore: "whole block byte/hash identical to baseline",
    },
    ParameterCase {
        id: "output.time_alignment.h3",
        field: "output.time_alignment",
        kind: ParameterKind::OutputTimeAlignment,
        channel: "H3",
        block: 2,
        record: 31,
        field_offset_in_record: 4,
        field_size: 2,
        band_index: None,
        lane_index: None,
        verified_raw_values: &[0, 5, 10, 20],
        documented_candidate_range: None,
        alternate_rule: "next value in {0,5,10,20} after baseline (first other, else wrap)",
        evidence_class: EvidenceClass::VerifiedRuntime,
        evidence_basis: "H3 Bank04 block2 r31[4:6] raw 0/5/10/20 byte-verified",
        expected_readback: "decoded time raw == alternate in {0,5,10,20}",
        expected_restore: "whole block byte/hash identical to baseline",
    },
    ParameterCase {
        id: "crossover.hpf_freq.h8",
        field: "crossover.hpf_freq",
        kind: ParameterKind::CrossoverHpfFreq,
        channel: "H8",
        block: 7,
        record: 32,
        field_offset_in_record: 0,
        field_size: 2,
        band_index: None,
        lane_index: None,
        verified_raw_values: &[60, 1000],
        documented_candidate_range: Some((1, 20_000)),
        alternate_rule: "other value of {60,1000} Hz (TEST-002/004)",
        evidence_class: EvidenceClass::VerifiedRuntime,
        evidence_basis: "TEST-002 H8 r32+0..1 HPF 60<->1000 Hz byte-exact",
        expected_readback: "decoded hpf_freq == alternate; code bytes 2,3,6,7 unchanged",
        expected_restore: "whole block byte/hash identical to baseline",
    },
    ParameterCase {
        id: "crossover.lpf_freq.h8",
        field: "crossover.lpf_freq",
        kind: ParameterKind::CrossoverLpfFreq,
        channel: "H8",
        block: 7,
        record: 32,
        field_offset_in_record: 4,
        field_size: 2,
        band_index: None,
        lane_index: None,
        verified_raw_values: &[100, 16_000],
        documented_candidate_range: Some((1, 20_000)),
        alternate_rule: "other value of {100,16000} Hz (TEST-001)",
        evidence_class: EvidenceClass::VerifiedRuntime,
        evidence_basis: "TEST-001 H8 r32+4..5 LPF 16000<->100 Hz",
        expected_readback: "decoded lpf_freq == alternate; code bytes 2,3,6,7 unchanged",
        expected_restore: "whole block byte/hash identical to baseline",
    },
    ParameterCase {
        id: "routing.lane0.h8",
        field: "routing.lanes (lane 0)",
        kind: ParameterKind::RoutingLane,
        channel: "H8",
        block: 7,
        record: 33,
        field_offset_in_record: 0,
        field_size: 1,
        band_index: None,
        lane_index: Some(0),
        verified_raw_values: &[0, 100],
        documented_candidate_range: None,
        alternate_rule: "100 - baseline (TEST-004/005: 0x00/0x64 only)",
        evidence_class: EvidenceClass::VerifiedRuntime,
        evidence_basis: "TEST-004/005 H8 r33 lane verified for 0x00/0x64 only",
        expected_readback: "decoded lane0 raw == alternate (0x00/0x64); other lanes unchanged",
        expected_restore: "whole block byte/hash identical to baseline",
    },
];

/// Parameters/records deliberately excluded from H2 write validation.
pub const EXCLUDED_PARAMETERS: &[(&str, &str)] = &[
    (
        "limiter / r34..r36",
        "UNKNOWN/opaque at the MCU; no consumer/clamp/scale; core rejects r34..r36 writes; \
         LIMITER_SUPPORTED=false — never exposed as writable controls",
    ),
    (
        "r31[6] (eq_on) / r31[7] (eq_preset)",
        "UNKNOWN for ZAC (TEST-011: no observable effect); preserved byte-for-byte by RMW",
    ),
    (
        "crossover type/slope/filter codes (r32 bytes 2,3,6,7)",
        "DCP680 candidates only / UNKNOWN on ZAC; preserved byte-for-byte; family/order UNKNOWN",
    ),
    (
        "globals G0/G1/G2 (incl. master_volume, source/mode, G1 gate)",
        "no core global device-write path (GLOBAL_DEVICE_WRITES_SUPPORTED=false); \
         G0 mode/source UNKNOWN; G1 gate must never be written; read-only in Q1 — excluded from H2 harness",
    ),
    (
        "PEQ unknown pad bytes (r00..r30 +6..+7) and untested bands/channels",
        "UNKNOWN preserved bytes; runtime verification exists only for H3 block2 r17",
    ),
    (
        "output.time_alignment.max_delay / persistence",
        "UNKNOWN; u16 transport range is not a verified safe window; EEPROM persistence unverified",
    ),
];

impl ParameterCase {
    /// Public channel id (`H1`..=`H10`) for this case.
    ///
    /// # Panics
    ///
    /// Panics only if a matrix literal channel label is malformed (a
    /// compile-time-reviewable table; covered by unit tests).
    #[must_use]
    pub fn channel_id(&self) -> ChannelId {
        ChannelId::parse(self.channel).expect("matrix channel labels are H1..H10")
    }

    /// Deterministic alternate: first verified value different from
    /// `baseline`; `None` when the baseline is outside the verified set
    /// (the harness then refuses to run the case — fail-closed).
    #[must_use]
    pub fn alternate_for(&self, baseline: u32) -> Option<u32> {
        if !self.verified_raw_values.contains(&baseline) {
            return None;
        }
        self.verified_raw_values
            .iter()
            .copied()
            .find(|&value| value != baseline)
    }

    /// Whether `raw` is a runtime-tested value for this case.
    #[must_use]
    pub fn is_verified_value(&self, raw: u32) -> bool {
        self.verified_raw_values.contains(&raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zac009_core::safety::record_is_supported_for_write;

    #[test]
    fn matrix_ids_unique_and_scopes_consistent() {
        let mut ids: Vec<&str> = VERIFIED_PARAMETER_MATRIX.iter().map(|c| c.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), VERIFIED_PARAMETER_MATRIX.len());
        for case in VERIFIED_PARAMETER_MATRIX {
            // Channel label <-> block index must agree (Hn -> block n-1).
            assert_eq!(case.channel_id().block_index(), case.block, "{}", case.id);
            assert_eq!(case.channel_id().label(), case.channel);
            // Record must be a core-supported writable record.
            assert!(
                record_is_supported_for_write(case.record),
                "{} record {}",
                case.id,
                case.record
            );
            // Alternate always exists for every verified value.
            for &value in case.verified_raw_values {
                let alt = case.alternate_for(value).expect("alternate exists");
                assert_ne!(alt, value);
                assert!(case.is_verified_value(alt));
            }
            assert_eq!(case.alternate_for(u32::MAX), None);
        }
    }

    #[test]
    fn excluded_list_covers_limiter_globals_and_unknown_bytes() {
        let joined = EXCLUDED_PARAMETERS
            .iter()
            .map(|(name, _)| *name)
            .collect::<Vec<_>>()
            .join(" | ");
        assert!(joined.contains("limiter"), "{joined}");
        assert!(joined.contains("globals"), "{joined}");
        assert!(joined.contains("r31[6]"), "{joined}");
        // No excluded name collides with a matrix id.
        for case in VERIFIED_PARAMETER_MATRIX {
            assert!(
                !EXCLUDED_PARAMETERS
                    .iter()
                    .any(|(name, _)| name.contains(case.id)),
                "{}",
                case.id
            );
        }
    }
}
