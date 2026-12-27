//! Routing matrix r33 (Bank04 offset `0x108`): 8 lane bytes per output block.
//!
//! Observed values are `0x00` (off) and `0x64` (100%, on). Only those two
//! values were runtime write/readback verified on H8 (TEST-004/TEST-005).
//! The even-lane/odd-lane Left/Right parity mapping is an unverified
//! hypothesis and is exposed only with `_hypothesis` naming; no physical
//! connector claim is made.

use crate::error::CoreError;
use crate::evidence::{FieldEvidence, evidence_of};
use crate::util::{require_int_range, require_u16};

/// Byte offset of record `r33` within a Bank04 block.
pub const R33_OFFSET: usize = 264;
/// Bank04 record index for routing.
pub const R33_RECORD: u8 = 33;
/// Bank04 block size in bytes.
pub const BLOCK_SIZE: usize = 296;
/// Number of routing lanes per output.
pub const LANES: usize = 8;

/// Lane-off value (`0x00`).
pub const WEIGHT_OFF: u8 = 0x00;
/// Lane-on observed value (`0x64` = 100).
pub const WEIGHT_FULL: u8 = 0x64;
/// Conservative verified lane values.
pub const VERIFIED_LANE_VALUES: [u8; 2] = [WEIGHT_OFF, WEIGHT_FULL];

/// Hypothesis text (never a verified side claim).
pub const HYPOTHESIS: &str = "lane bytes observed 0x00/0x64; 0x64=100% weight candidate; \
Left=even lanes 0,2,4,6 / Right=odd lanes 1,3,5,7 is an unverified hypothesis";

/// Even-lane Left hypothesis (unverified).
pub const LEFT_LANES_HYPOTHESIS: [usize; 4] = [0, 2, 4, 6];
/// Odd-lane Right hypothesis (unverified).
pub const RIGHT_LANES_HYPOTHESIS: [usize; 4] = [1, 3, 5, 7];

/// Parity-based lane side hypothesis (never a verified fact).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneSideHypothesis {
    /// Even lane under the unverified hypothesis.
    LeftHypothesis,
    /// Odd lane under the unverified hypothesis.
    RightHypothesis,
}

impl LaneSideHypothesis {
    /// Stable label.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LeftHypothesis => "left-hypothesis",
            Self::RightHypothesis => "right-hypothesis",
        }
    }
}

/// Return the unverified parity hypothesis label for one lane.
pub fn lane_side_hypothesis(lane: i64) -> Result<LaneSideHypothesis, CoreError> {
    let lane = require_int_range("lane index", lane, 0, (LANES - 1) as i64)?;
    if lane % 2 == 0 {
        Ok(LaneSideHypothesis::LeftHypothesis)
    } else {
        Ok(LaneSideHypothesis::RightHypothesis)
    }
}

/// Decoded routing lane byte.
#[derive(Debug, Clone, PartialEq)]
pub struct RoutingLane {
    /// Lane index `0..=7`.
    pub index: usize,
    /// Raw byte preserved by RMW.
    pub raw: u8,
    /// `raw` as percent candidate when `raw <= 100`; `None` outside.
    pub physical_percent_candidate: Option<f64>,
    /// True when `raw <= 100` (parameter-map candidate range).
    pub in_candidate_range: bool,
    /// True only for conservative verified values `0x00`/`0x64`.
    pub in_conservative_verified_values: bool,
    /// Parity side hypothesis (unverified).
    pub side_hypothesis: LaneSideHypothesis,
    /// Functional evidence (`routing.lanes`, H8 TEST-004/TEST-005).
    pub evidence: &'static FieldEvidence,
    /// Semantics evidence (`routing.lane_semantics`, INFERRED hypothesis).
    pub semantics_evidence: &'static FieldEvidence,
}

/// Decoded 8-lane routing row.
#[derive(Debug, Clone, PartialEq)]
pub struct RoutingRow {
    /// Optional output/block index (`0..=9`) supplied by the caller.
    pub output: Option<u8>,
    /// Exact 8-byte r33 record.
    pub record: [u8; 8],
    /// All eight decoded lanes.
    pub lanes: [RoutingLane; LANES],
    /// Lane indices with raw `0x64`.
    pub active_lanes: Vec<usize>,
    /// Lane indices with raw `0x00`.
    pub off_lanes: Vec<usize>,
    /// Lanes whose raw value is outside `{0x00, 0x64}`.
    pub outside_verified_values: Vec<(usize, u8)>,
}

fn make_lane(
    raw: u8,
    index: usize,
    lane_evidence: &'static FieldEvidence,
    semantics_evidence: &'static FieldEvidence,
) -> RoutingLane {
    let in_candidate = raw <= 100;
    let side_hypothesis = if index % 2 == 0 {
        LaneSideHypothesis::LeftHypothesis
    } else {
        LaneSideHypothesis::RightHypothesis
    };
    RoutingLane {
        index,
        raw,
        physical_percent_candidate: if in_candidate {
            Some(f64::from(raw))
        } else {
            None
        },
        in_candidate_range: in_candidate,
        in_conservative_verified_values: matches!(raw, WEIGHT_OFF | WEIGHT_FULL),
        side_hypothesis,
        evidence: lane_evidence,
        semantics_evidence,
    }
}

/// Decode one lane byte from an 8-byte r33 record.
pub fn decode_lane(record8: &[u8], lane: i64) -> Result<RoutingLane, CoreError> {
    let record: [u8; 8] = record8.try_into().map_err(|_| CoreError::InvalidLength {
        expected: "8-byte r33 record",
        actual: record8.len(),
    })?;
    let lane = require_int_range("lane index", lane, 0, (LANES - 1) as i64)?;
    let lane =
        usize::try_from(lane).map_err(|_| CoreError::InvalidArgument("lane index".to_owned()))?;
    let lane_evidence = evidence_of("routing.lanes")?;
    let semantics_evidence = evidence_of("routing.lane_semantics")?;
    Ok(make_lane(
        record[lane],
        lane,
        lane_evidence,
        semantics_evidence,
    ))
}

/// Decode an 8-byte r33 routing record.
pub fn decode_r33(record: &[u8], output: Option<u8>) -> Result<RoutingRow, CoreError> {
    let record: [u8; 8] = record.try_into().map_err(|_| CoreError::InvalidLength {
        expected: "8-byte r33 record",
        actual: record.len(),
    })?;
    if let Some(index) = output {
        require_int_range("output", i64::from(index), 0, 9)?;
    }
    let lane_evidence = evidence_of("routing.lanes")?;
    let semantics_evidence = evidence_of("routing.lane_semantics")?;
    let lanes = std::array::from_fn(|index| {
        make_lane(record[index], index, lane_evidence, semantics_evidence)
    });
    let active_lanes = (0..LANES)
        .filter(|index| lanes[*index].raw == WEIGHT_FULL)
        .collect();
    let off_lanes = (0..LANES)
        .filter(|index| lanes[*index].raw == WEIGHT_OFF)
        .collect();
    let outside_verified_values = (0..LANES)
        .filter(|index| !lanes[*index].in_conservative_verified_values)
        .map(|index| (index, lanes[index].raw))
        .collect();
    Ok(RoutingRow {
        output,
        record,
        lanes,
        active_lanes,
        off_lanes,
        outside_verified_values,
    })
}

/// Extract the r33 record from a 296-byte Bank04 block.
pub fn extract_r33(block: &[u8]) -> Result<[u8; 8], CoreError> {
    let block: [u8; BLOCK_SIZE] = block.try_into().map_err(|_| CoreError::InvalidLength {
        expected: "296-byte Bank04 block",
        actual: block.len(),
    })?;
    let mut record = [0_u8; 8];
    record.copy_from_slice(&block[R33_OFFSET..R33_OFFSET + 8]);
    Ok(record)
}

/// Decode r33 from a 296-byte Bank04 block.
pub fn decode_r33_block(block: &[u8], output: Option<u8>) -> Result<RoutingRow, CoreError> {
    let record = extract_r33(block)?;
    decode_r33(&record, output)
}

/// Pure encoder: patch one lane in an 8-byte r33 record preserving the other
/// seven bytes. Validates the parameter-map range `0..=100`.
pub fn patch_r33(old_record: &[u8], lane: i64, value: i64) -> Result<[u8; 8], CoreError> {
    let record: [u8; 8] = old_record
        .try_into()
        .map_err(|_| CoreError::InvalidLength {
            expected: "8-byte r33 record",
            actual: old_record.len(),
        })?;
    let lane = require_int_range("lane index", lane, 0, (LANES - 1) as i64)?;
    let lane =
        usize::try_from(lane).map_err(|_| CoreError::InvalidArgument("lane index".to_owned()))?;
    let value = require_int_range("r33.lane", value, 0, 100)?;
    let value =
        u8::try_from(value).map_err(|_| CoreError::InvalidArgument("r33.lane".to_owned()))?;
    let mut out = record;
    out[lane] = value;
    Ok(out)
}

/// Validate that all eight lane bytes are conservative verified values
/// `0x00`/`0x64` (never rewrites or clamps unknown values).
pub fn validate_r33_payload_conservative(record: &[u8]) -> Result<(), CoreError> {
    let record: [u8; 8] = record.try_into().map_err(|_| CoreError::InvalidLength {
        expected: "8-byte r33 record",
        actual: record.len(),
    })?;
    for (lane, raw) in record.iter().enumerate() {
        if !VERIFIED_LANE_VALUES.contains(raw) {
            return Err(CoreError::PolicyViolation(format!(
                "r33 lane {lane} raw 0x{raw:02X} is outside conservative verified values \
                 0x00/0x64"
            )));
        }
    }
    Ok(())
}

/// Conservative RMW patch: patch one lane only if the value is `0x00`/`0x64`
/// and the resulting full record contains only conservative values.
pub fn patch_r33_conservative(
    old_record: &[u8],
    lane: i64,
    value: i64,
) -> Result<[u8; 8], CoreError> {
    let value = require_int_range("r33.lane", value, 0, 100)?;
    let value_u8 =
        u8::try_from(value).map_err(|_| CoreError::InvalidArgument("r33.lane".to_owned()))?;
    if !VERIFIED_LANE_VALUES.contains(&value_u8) {
        return Err(CoreError::PolicyViolation(format!(
            "r33 lane value {value_u8} is not in conservative verified values 0x00/0x64"
        )));
    }
    let patched = patch_r33(old_record, lane, value)?;
    validate_r33_payload_conservative(&patched)?;
    Ok(patched)
}

/// Patch one lane inside a 296-byte Bank04 block, preserving all bytes outside
/// r33 and the other seven lane bytes.
pub fn patch_r33_block(block: &[u8], lane: i64, value: i64) -> Result<[u8; BLOCK_SIZE], CoreError> {
    let mut out: [u8; BLOCK_SIZE] = block.try_into().map_err(|_| CoreError::InvalidLength {
        expected: "296-byte Bank04 block",
        actual: block.len(),
    })?;
    let old_record = &out[R33_OFFSET..R33_OFFSET + 8];
    let new_record = patch_r33(old_record, lane, value)?;
    out[R33_OFFSET..R33_OFFSET + 8].copy_from_slice(&new_record);
    Ok(out)
}

/// Conservative block patch; see [`patch_r33_conservative`].
pub fn patch_r33_block_conservative(
    block: &[u8],
    lane: i64,
    value: i64,
) -> Result<[u8; BLOCK_SIZE], CoreError> {
    let mut out: [u8; BLOCK_SIZE] = block.try_into().map_err(|_| CoreError::InvalidLength {
        expected: "296-byte Bank04 block",
        actual: block.len(),
    })?;
    let old_record = &out[R33_OFFSET..R33_OFFSET + 8];
    let new_record = patch_r33_conservative(old_record, lane, value)?;
    out[R33_OFFSET..R33_OFFSET + 8].copy_from_slice(&new_record);
    Ok(out)
}

/// Candidate 8-byte pattern for `left`/`right`/`none` under the unverified
/// even/odd lane hypothesis. Never a claim about physical routing.
pub fn route_pattern_hypothesis(mode: &str) -> Result<[u8; 8], CoreError> {
    match mode {
        "left" => Ok(std::array::from_fn(|index| {
            if LEFT_LANES_HYPOTHESIS.contains(&index) {
                WEIGHT_FULL
            } else {
                WEIGHT_OFF
            }
        })),
        "right" => Ok(std::array::from_fn(|index| {
            if RIGHT_LANES_HYPOTHESIS.contains(&index) {
                WEIGHT_FULL
            } else {
                WEIGHT_OFF
            }
        })),
        "none" => Ok([WEIGHT_OFF; LANES]),
        other => Err(CoreError::InvalidArgument(format!(
            "route mode must be 'left', 'right' or 'none', got {other}"
        ))),
    }
}

/// Validate a single lane raw value against the conservative policy helper.
pub fn validate_lane_conservative(raw: i64) -> Result<u8, CoreError> {
    let raw = require_u16("r33.lane", raw)?;
    let byte = u8::try_from(raw).map_err(|_| CoreError::InvalidArgument("r33.lane".to_owned()))?;
    if VERIFIED_LANE_VALUES.contains(&byte) {
        Ok(byte)
    } else {
        Err(CoreError::PolicyViolation(format!(
            "r33 lane raw {byte} is not in conservative verified values 0x00/0x64"
        )))
    }
}
