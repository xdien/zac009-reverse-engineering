//! Conservative mutation policy for Bank04 single-record writes.
//!
//! This module is pure: it validates a proposed 8-byte record mutation against
//! its predecessor and returns evidence/risk metadata. It never performs I/O.
//!
//! Policy gates (all enforced by [`validate_record_mutation`]):
//!
//! * Opaque/unknown records `r34`/`r35`/`r36` (`0x22..=0x24`, including the
//!   limiter candidate records) are rejected as read-only.
//! * `r31` bytes 6 and 7 are UNKNOWN and must be preserved byte-for-byte.
//! * Crossover `r32` type/slope/filter-code bytes 2, 3, 6 and 7 are UNKNOWN or
//!   unproven and must be preserved byte-for-byte. Only the HPF/LPF frequency
//!   words (bytes 0..1 and 4..5) may change, and only within the documented
//!   candidate frequency range `1..=20000 Hz`.
//! * Routing `r33` payloads must contain only the conservative observed lane
//!   values `{0x00, 0x64}`.
//! * PEQ `r00..r30` proposed words must satisfy the typed-codec policy:
//!   frequency bytes 0..1 in `20..=20000` Hz, gain bytes 2..3 in `0..=1200`,
//!   bandwidth bytes 4..5 in `0..=1000`; unknown pad bytes 6 and 7 must be
//!   preserved byte-for-byte.
//! * `r31` proposed fields must satisfy the verified/tested policy: enable
//!   byte 0 in `{0, 1}`, polarity byte 1 in `{0, 1}`, gain bytes 2..3 in
//!   `480..=600`, time bytes 4..5 in the H3-tested set `{0, 5, 10, 20}`;
//!   unknown bytes 6 and 7 must be preserved byte-for-byte. Broader
//!   experimental values are rejected (no silent override in Phase 1).
//!
//! Unrelated bytes of the record and block are preserved by the plan builder;
//! this validator only inspects the target record.

use std::fmt;
use std::ops::RangeInclusive;

use crate::evidence::{EvidenceClass, LIMITER_SUPPORTED, UNKNOWN_RECORD_IDS};
use crate::fields::output::{R31_GAIN_RAW_MAX, R31_GAIN_RAW_MIN};
use crate::fields::peq::{
    PEQ_BANDWIDTH_RAW_MAX, PEQ_BANDWIDTH_RAW_MIN, PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ,
    PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ, PEQ_GAIN_RAW_MAX, PEQ_GAIN_RAW_MIN,
};
use crate::fields::time_alignment::TIME_ALIGNMENT_VERIFIED_RAW_VALUES;

/// Highest protocol record index accepted for a write (`0x24` = r36).
pub const LAST_RECORD_INDEX: u8 = 0x24;
/// Last PEQ band record index (`r30`).
pub const LAST_PEQ_RECORD: u8 = 30;
/// Output record index (`r31`).
pub const R31_RECORD: u8 = 31;
/// Crossover record index (`r32`).
pub const R32_RECORD: u8 = 32;
/// Routing record index (`r33`).
pub const R33_RECORD: u8 = 33;
/// Byte size of one record.
pub const RECORD_SIZE: usize = 8;
/// Writable byte range inside an `r00..r30` PEQ record.
pub const PEQ_WRITABLE_BYTE_RANGE: RangeInclusive<usize> = 0..=5;
/// Writable byte range inside an `r31` output record (`r31[6..7]` preserved).
pub const R31_WRITABLE_BYTE_RANGE: RangeInclusive<usize> = 0..=5;
/// Conservative routing lane values observed at runtime.
pub const ROUTING_CONSERVATIVE_VALUES: [u8; 2] = [0x00, 0x64];
/// Minimum documented crossover frequency candidate in Hz.
pub const CROSSOVER_FREQ_MIN_HZ: u16 = 1;
/// Maximum documented crossover frequency candidate in Hz.
pub const CROSSOVER_FREQ_MAX_HZ: u16 = 20_000;

/// Limiter controls remain unsupported; r34/r35 are read-only candidates.
pub const LIMITER_CONTROLS_WRITABLE: bool = LIMITER_SUPPORTED;
/// Policy-allowed `r31` enable/polarity raw values.
const R31_BINARY_ALLOWED: [u32; 2] = [0, 1];

/// Scope text attached to a PEQ mutation assessment.
pub const PEQ_MUTATION_SCOPE: &str = "PEQ r00..r30 bytes 0..5 (frequency/gain/bandwidth); \
runtime-tested only on H3 Bank04 block 2 record r17; numerical encoding INFERRED; bytes 6..7 \
preserved; DSP effect and EEPROM persistence unverified";
/// Scope text attached to an r31 mutation assessment.
pub const R31_MUTATION_SCOPE: &str = "r31 bytes 0..5 (enable/polarity/level/time) only; runtime \
evidence is channel and value scoped (enable H8, polarity/time H3 block 2, gain H8 window); \
r31 bytes 6..7 are UNKNOWN and preserved; other values/channels UNVERIFIED";
/// Scope text attached to an r32 mutation assessment.
pub const R32_MUTATION_SCOPE: &str = "r32 frequency words only (HPF bytes 0..1, LPF bytes 4..5); \
type/slope/filter-code bytes 2,3,6,7 preserved; runtime-tested frequencies only (HPF 60/1000 Hz, \
LPF 16000/100 Hz); filter family/slope UNKNOWN";
/// Scope text attached to an r33 mutation assessment.
pub const R33_MUTATION_SCOPE: &str = "r33 lanes restricted to conservative observed values \
{0x00,0x64}; even/odd lane side semantics remain an INFERRED hypothesis; runtime-verified on H8 \
only";

/// Risk classification carried by every non-refused write plan.
///
/// All mutations remain experimental/unverified with respect to DSP audio
/// effect and EEPROM persistence until owner-authorized hardware validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteRisk {
    /// Experimental hardware RAM write pending operator approval; DSP effect
    /// and persistence are not verified.
    ExperimentalUnverified,
}

impl WriteRisk {
    /// Stable label.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExperimentalUnverified => "experimental-unverified",
        }
    }
}

impl fmt::Display for WriteRisk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Evidence/scope/risk metadata attached to a validated mutation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MutationAssessment {
    /// Conservative evidence class for the changed field family.
    pub evidence_class: EvidenceClass,
    /// Narrow tested scope and preservation notes.
    pub evidence_scope: &'static str,
    /// Risk classification of the write.
    pub risk: WriteRisk,
}

/// Why a mutation policy gate refused a proposed record update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MutationError {
    /// Record index exceeds the protocol maximum `0x24`.
    InvalidRecord {
        /// Rejected record index.
        record: u8,
    },
    /// Record is opaque/unknown or limiter-associated and therefore read-only.
    UnsupportedRecord {
        /// Rejected record index (`r34`/`r35`/`r36`).
        record: u8,
    },
    /// A byte with UNKNOWN semantics (pad or reserved byte) would change.
    UnsupportedByteMutation {
        /// Target record index.
        record: u8,
        /// Byte offset `0..=7` inside the record.
        offset: usize,
        /// Predecessor byte.
        predecessor: u8,
        /// Proposed byte.
        proposed: u8,
    },
    /// A crossover type or slope/filter-code byte would change.
    CrossoverFilterOrTypeMutation {
        /// Byte offset `2`, `3`, `6` or `7` inside `r32`.
        offset: usize,
        /// Predecessor byte.
        predecessor: u8,
        /// Proposed byte.
        proposed: u8,
    },
    /// A changed crossover frequency word lies outside the candidate range.
    CrossoverFrequencyOutOfRange {
        /// Field label (`hpf_freq` or `lpf_freq`).
        field: &'static str,
        /// Proposed frequency in Hz.
        value: u16,
    },
    /// An `r33` lane byte is outside the conservative `{0x00, 0x64}` set.
    NonConservativeRoutingLane {
        /// Lane index `0..=7`.
        lane: usize,
        /// Proposed lane value.
        value: u8,
    },
    /// A proposed numeric field word lies outside the policy range.
    NumericValueOutOfRange {
        /// Target record index.
        record: u8,
        /// Field label (for example `eq.freq`, `eq.gain`, `output.gain`).
        field: &'static str,
        /// Rejected proposed value.
        value: u32,
        /// Inclusive lower bound.
        min: u32,
        /// Inclusive upper bound.
        max: u32,
    },
    /// A proposed discrete field value is not in the policy-allowed set.
    DiscreteValueNotAllowed {
        /// Target record index.
        record: u8,
        /// Field label (for example `output.enable`).
        field: &'static str,
        /// Rejected proposed value.
        value: u32,
        /// Allowed policy values.
        allowed: &'static [u32],
    },
}

impl fmt::Display for MutationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRecord { record } => {
                write!(f, "record 0x{record:02X} is outside 0x00..=0x24")
            }
            Self::UnsupportedRecord { record } => write!(
                f,
                "record r{record} (0x{record:02X}) is opaque/unsupported or limiter-associated and read-only"
            ),
            Self::UnsupportedByteMutation {
                record,
                offset,
                predecessor,
                proposed,
            } => write!(
                f,
                "record r{record} byte {offset} has UNKNOWN/read-only semantics \
                 (0x{predecessor:02X} -> 0x{proposed:02X})"
            ),
            Self::CrossoverFilterOrTypeMutation {
                offset,
                predecessor,
                proposed,
            } => write!(
                f,
                "crossover type/slope/filter-code byte r32[{offset}] is unproven and read-only \
                 (0x{predecessor:02X} -> 0x{proposed:02X})"
            ),
            Self::CrossoverFrequencyOutOfRange { field, value } => write!(
                f,
                "crossover {field} value {value} Hz is outside {CROSSOVER_FREQ_MIN_HZ}..={CROSSOVER_FREQ_MAX_HZ}"
            ),
            Self::NonConservativeRoutingLane { lane, value } => write!(
                f,
                "routing lane {lane} value 0x{value:02X} is outside conservative values {{0x00,0x64}}"
            ),
            Self::NumericValueOutOfRange {
                record,
                field,
                value,
                min,
                max,
            } => write!(
                f,
                "record r{record} field {field} value {value} is outside policy range {min}..={max}"
            ),
            Self::DiscreteValueNotAllowed {
                record,
                field,
                value,
                allowed,
            } => write!(
                f,
                "record r{record} field {field} value {value} is not in allowed set {allowed:?}"
            ),
        }
    }
}

impl std::error::Error for MutationError {}

const PEQ_ASSESSMENT: MutationAssessment = MutationAssessment {
    evidence_class: EvidenceClass::Inferred,
    evidence_scope: PEQ_MUTATION_SCOPE,
    risk: WriteRisk::ExperimentalUnverified,
};

const R31_ASSESSMENT: MutationAssessment = MutationAssessment {
    evidence_class: EvidenceClass::VerifiedRuntime,
    evidence_scope: R31_MUTATION_SCOPE,
    risk: WriteRisk::ExperimentalUnverified,
};

const R32_ASSESSMENT: MutationAssessment = MutationAssessment {
    evidence_class: EvidenceClass::VerifiedRuntime,
    evidence_scope: R32_MUTATION_SCOPE,
    risk: WriteRisk::ExperimentalUnverified,
};

const R33_ASSESSMENT: MutationAssessment = MutationAssessment {
    evidence_class: EvidenceClass::VerifiedRuntime,
    evidence_scope: R33_MUTATION_SCOPE,
    risk: WriteRisk::ExperimentalUnverified,
};

/// Whether a record index is a known, policy-supported writable record.
#[must_use]
pub const fn record_is_supported_for_write(record: u8) -> bool {
    record <= LAST_PEQ_RECORD || matches!(record, R31_RECORD | R32_RECORD | R33_RECORD)
}

/// Validate a proposed single-record mutation against the conservative policy.
///
/// `predecessor` and `proposed` are the exact 8-byte records; unrelated block
/// bytes are outside this check and are copied from the predecessor by the
/// write-plan builder.
///
/// # Errors
///
/// Returns a structured [`MutationError`] when the record or any byte change
/// falls outside the supported mutation policy. Unknown/unsupported records,
/// unknown bytes, unproven crossover type/slope bytes and non-conservative
/// routing lanes are never accepted.
pub fn validate_record_mutation(
    record: u8,
    predecessor: &[u8; RECORD_SIZE],
    proposed: &[u8; RECORD_SIZE],
) -> Result<MutationAssessment, MutationError> {
    if record > LAST_RECORD_INDEX {
        return Err(MutationError::InvalidRecord { record });
    }
    if UNKNOWN_RECORD_IDS.contains(&record) {
        return Err(MutationError::UnsupportedRecord { record });
    }

    let changed_offsets: Vec<usize> = (0..RECORD_SIZE)
        .filter(|offset| predecessor[*offset] != proposed[*offset])
        .collect();

    match record {
        0..=LAST_PEQ_RECORD => {
            for &offset in &changed_offsets {
                if offset >= 6 {
                    return Err(MutationError::UnsupportedByteMutation {
                        record,
                        offset,
                        predecessor: predecessor[offset],
                        proposed: proposed[offset],
                    });
                }
            }
            let freq = u32::from(u16::from_le_bytes([proposed[0], proposed[1]]));
            if !(PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ..=PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ)
                .contains(&freq)
            {
                return Err(MutationError::NumericValueOutOfRange {
                    record,
                    field: "eq.freq",
                    value: freq,
                    min: PEQ_FREQ_STATIC_CANDIDATE_MIN_HZ,
                    max: PEQ_FREQ_STATIC_CANDIDATE_MAX_HZ,
                });
            }
            let gain = u32::from(u16::from_le_bytes([proposed[2], proposed[3]]));
            if !(PEQ_GAIN_RAW_MIN..=PEQ_GAIN_RAW_MAX).contains(&gain) {
                return Err(MutationError::NumericValueOutOfRange {
                    record,
                    field: "eq.gain",
                    value: gain,
                    min: PEQ_GAIN_RAW_MIN,
                    max: PEQ_GAIN_RAW_MAX,
                });
            }
            let bandwidth = u32::from(u16::from_le_bytes([proposed[4], proposed[5]]));
            if !(PEQ_BANDWIDTH_RAW_MIN..=PEQ_BANDWIDTH_RAW_MAX).contains(&bandwidth) {
                return Err(MutationError::NumericValueOutOfRange {
                    record,
                    field: "eq.q",
                    value: bandwidth,
                    min: PEQ_BANDWIDTH_RAW_MIN,
                    max: PEQ_BANDWIDTH_RAW_MAX,
                });
            }
            Ok(PEQ_ASSESSMENT)
        }
        R31_RECORD => {
            for &offset in &changed_offsets {
                if offset >= 6 {
                    return Err(MutationError::UnsupportedByteMutation {
                        record,
                        offset,
                        predecessor: predecessor[offset],
                        proposed: proposed[offset],
                    });
                }
            }
            let enable = u32::from(proposed[0]);
            if !R31_BINARY_ALLOWED.contains(&enable) {
                return Err(MutationError::DiscreteValueNotAllowed {
                    record,
                    field: "output.enable",
                    value: enable,
                    allowed: &R31_BINARY_ALLOWED,
                });
            }
            let polarity = u32::from(proposed[1]);
            if !R31_BINARY_ALLOWED.contains(&polarity) {
                return Err(MutationError::DiscreteValueNotAllowed {
                    record,
                    field: "output.polarity",
                    value: polarity,
                    allowed: &R31_BINARY_ALLOWED,
                });
            }
            let gain = u32::from(u16::from_le_bytes([proposed[2], proposed[3]]));
            let gain_min = u32::from(R31_GAIN_RAW_MIN);
            let gain_max = u32::from(R31_GAIN_RAW_MAX);
            if !(gain_min..=gain_max).contains(&gain) {
                return Err(MutationError::NumericValueOutOfRange {
                    record,
                    field: "output.gain",
                    value: gain,
                    min: gain_min,
                    max: gain_max,
                });
            }
            let time = u32::from(u16::from_le_bytes([proposed[4], proposed[5]]));
            if !TIME_ALIGNMENT_VERIFIED_RAW_VALUES.contains(&time) {
                return Err(MutationError::DiscreteValueNotAllowed {
                    record,
                    field: "output.time_alignment",
                    value: time,
                    allowed: &TIME_ALIGNMENT_VERIFIED_RAW_VALUES,
                });
            }
            Ok(R31_ASSESSMENT)
        }
        R32_RECORD => {
            for &offset in &changed_offsets {
                if matches!(offset, 2 | 3 | 6 | 7) {
                    return Err(MutationError::CrossoverFilterOrTypeMutation {
                        offset,
                        predecessor: predecessor[offset],
                        proposed: proposed[offset],
                    });
                }
            }
            if changed_offsets.iter().any(|offset| *offset < 2) {
                let hpf = u16::from_le_bytes([proposed[0], proposed[1]]);
                if !(CROSSOVER_FREQ_MIN_HZ..=CROSSOVER_FREQ_MAX_HZ).contains(&hpf) {
                    return Err(MutationError::CrossoverFrequencyOutOfRange {
                        field: "hpf_freq",
                        value: hpf,
                    });
                }
            }
            if changed_offsets.iter().any(|offset| matches!(offset, 4 | 5)) {
                let lpf = u16::from_le_bytes([proposed[4], proposed[5]]);
                if !(CROSSOVER_FREQ_MIN_HZ..=CROSSOVER_FREQ_MAX_HZ).contains(&lpf) {
                    return Err(MutationError::CrossoverFrequencyOutOfRange {
                        field: "lpf_freq",
                        value: lpf,
                    });
                }
            }
            Ok(R32_ASSESSMENT)
        }
        R33_RECORD => {
            for (lane, &value) in proposed.iter().enumerate() {
                if !ROUTING_CONSERVATIVE_VALUES.contains(&value) {
                    return Err(MutationError::NonConservativeRoutingLane { lane, value });
                }
            }
            Ok(R33_ASSESSMENT)
        }
        _ => Err(MutationError::UnsupportedRecord { record }),
    }
}
