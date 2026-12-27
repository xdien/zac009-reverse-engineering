//! Offline typed evidence/policy validation for decoded snapshots.
//!
//! Validation performs no device I/O and no writes. Errors mark a snapshot
//! invalid (exit 1); warnings and informational notes are reported without
//! changing validity. Unknown/unsupported fields are never promoted to
//! controls and are reported as informational notes.

use zac009_core::fields::crossover::decode_r32;
use zac009_core::fields::globals::decode_globals;
use zac009_core::fields::output::decode_output;
use zac009_core::fields::peq::decode_band;
use zac009_core::fields::routing::decode_r33_block;
use zac009_core::safety::{CROSSOVER_FREQ_MAX_HZ, CROSSOVER_FREQ_MIN_HZ};
use zac009_core::{BlockSnapshot, DeviceSnapshot};
use zac009_protocol::{BankGroup, RECORD_INDEX_MAX};
use zac009_simulator::APP_VERSION_STR;

use crate::io::SnapshotKind;
use crate::json::{Json, arr, obj};

/// One validation finding.
#[derive(Debug, Clone)]
pub struct Issue {
    pub severity: &'static str,
    pub code: &'static str,
    pub block: Option<u8>,
    pub record: Option<u8>,
    pub offset: Option<usize>,
    pub field: Option<&'static str>,
    pub evidence_class: Option<&'static str>,
    pub message: String,
}

impl Issue {
    fn to_json(&self) -> Json {
        obj([
            ("severity", self.severity.into()),
            ("code", self.code.into()),
            ("block", self.block.into()),
            ("record", self.record.into()),
            ("offset", self.offset.map_or(Json::Null, Json::from)),
            ("field", self.field.into()),
            ("evidence_class", self.evidence_class.into()),
            ("message", self.message.as_str().into()),
        ])
    }
}

/// Validation summary plus ordered issue list.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub issues: Vec<Issue>,
    pub blocks_checked: usize,
    pub records_checked: usize,
    pub globals_checked: bool,
}

impl Report {
    /// Number of error-severity issues.
    #[must_use]
    pub fn errors(&self) -> usize {
        self.issues
            .iter()
            .filter(|issue| issue.severity == "error")
            .count()
    }

    /// Number of warning-severity issues.
    #[must_use]
    pub fn warnings(&self) -> usize {
        self.issues
            .iter()
            .filter(|issue| issue.severity == "warning")
            .count()
    }

    /// Number of informational issues.
    #[must_use]
    pub fn infos(&self) -> usize {
        self.issues
            .iter()
            .filter(|issue| issue.severity == "info")
            .count()
    }

    /// A snapshot is valid when no error-severity issues were found.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.errors() == 0
    }

    /// Render issues array.
    #[must_use]
    pub fn issues_json(&self) -> Json {
        arr(self.issues.iter().map(Issue::to_json).collect())
    }

    fn push(
        &mut self,
        severity: &'static str,
        code: &'static str,
        block: Option<u8>,
        record: Option<u8>,
        offset: Option<usize>,
        field: Option<&'static str>,
        evidence_class: Option<&'static str>,
        message: String,
    ) {
        self.issues.push(Issue {
            severity,
            code,
            block,
            record,
            offset,
            field,
            evidence_class,
            message,
        });
    }

    fn error(
        &mut self,
        code: &'static str,
        block: Option<u8>,
        record: Option<u8>,
        offset: Option<usize>,
        field: Option<&'static str>,
        evidence_class: Option<&'static str>,
        message: String,
    ) {
        self.push(
            "error",
            code,
            block,
            record,
            offset,
            field,
            evidence_class,
            message,
        );
    }

    fn warning(
        &mut self,
        code: &'static str,
        block: Option<u8>,
        record: Option<u8>,
        offset: Option<usize>,
        field: Option<&'static str>,
        evidence_class: Option<&'static str>,
        message: String,
    ) {
        self.push(
            "warning",
            code,
            block,
            record,
            offset,
            field,
            evidence_class,
            message,
        );
    }

    fn info(
        &mut self,
        code: &'static str,
        block: Option<u8>,
        record: Option<u8>,
        offset: Option<usize>,
        field: Option<&'static str>,
        evidence_class: Option<&'static str>,
        message: String,
    ) {
        self.push(
            "info",
            code,
            block,
            record,
            offset,
            field,
            evidence_class,
            message,
        );
    }
}

/// Validate a decoded device or block snapshot offline.
#[must_use]
pub fn validate_snapshot(snapshot: &SnapshotKind) -> Report {
    let mut report = Report::default();
    match snapshot {
        SnapshotKind::Device(device) => validate_device(device, &mut report),
        SnapshotKind::Block(block) => validate_block(block, &mut report),
    }
    report
}

fn validate_metadata(firmware_version: &str, mode: Option<u8>, report: &mut Report) {
    if firmware_version != APP_VERSION_STR {
        report.error(
            "unsupported_firmware_version",
            None,
            None,
            None,
            Some("firmware_version"),
            None,
            format!(
                "snapshot firmware version {firmware_version:?} differs from verified {APP_VERSION_STR:?}"
            ),
        );
    }
    if mode.is_some() {
        report.info(
            "mode_metadata_present",
            None,
            None,
            None,
            Some("mode"),
            None,
            format!("snapshot carries mode metadata {mode:?}; session captures leave mode unknown (null)"),
        );
    }
}

fn validate_device(snapshot: &DeviceSnapshot, report: &mut Report) {
    validate_metadata(snapshot.firmware_version(), snapshot.mode(), report);
    if let Some(globals) = snapshot.globals() {
        validate_globals(globals, report);
    }
    for block in snapshot.blocks() {
        validate_block(block, report);
    }
}

fn validate_block(block: &BlockSnapshot, report: &mut Report) {
    validate_metadata(block.firmware_version(), block.mode(), report);
    match block.group() {
        BankGroup::Bank3 => {
            report.blocks_checked += 1;
            report.records_checked += block.bytes().len() / 8;
            report.info(
                "diagnostic_bank3_read_only",
                Some(block.block()),
                None,
                Some(0),
                Some("bank3"),
                Some("UNKNOWN"),
                "diagnostic Bank03 is read-only; MCU semantics UNKNOWN and no typed controls are decoded"
                    .to_owned(),
            );
        }
        BankGroup::Bank4 => {
            report.blocks_checked += 1;
            validate_bank4_block(block, report);
        }
    }
}

fn validate_bank4_block(block: &BlockSnapshot, report: &mut Report) {
    let bytes = block.bytes();
    let block_index = block.block();
    if bytes.len() != 296 {
        report.error(
            "invalid_block_size",
            Some(block_index),
            None,
            None,
            None,
            None,
            format!("Bank04 block must be 296 bytes, got {}", bytes.len()),
        );
        return;
    }
    // 37 records r00..r36 are checked for geometry; every record counts.
    report.records_checked += usize::from(RECORD_INDEX_MAX) + 1;

    for band in 0..31_u8 {
        let offset = usize::from(band) * 8;
        let record_bytes = &bytes[offset..offset + 8];
        let record: [u8; 8] = match record_bytes.try_into() {
            Ok(record) => record,
            Err(_) => continue,
        };
        match decode_band(&record, Some(band)) {
            Ok(decoded) => {
                if !decoded.freq.in_static_candidate_range {
                    report.error(
                        "eq_freq_out_of_range",
                        Some(block_index),
                        Some(band),
                        Some(offset),
                        Some("eq.freq"),
                        Some("INFERRED"),
                        format!(
                            "PEQ r{band} frequency raw {} Hz is outside documented candidate range 20..=20000",
                            decoded.freq.raw
                        ),
                    );
                }
                if !decoded.gain.in_software_range {
                    report.error(
                        "eq_gain_out_of_range",
                        Some(block_index),
                        Some(band),
                        Some(offset + 2),
                        Some("eq.gain"),
                        Some("INFERRED"),
                        format!(
                            "PEQ r{band} gain raw {} is outside software range 0..=1200",
                            decoded.gain.raw
                        ),
                    );
                }
                if !decoded.bandwidth.in_software_range {
                    report.error(
                        "eq_bandwidth_out_of_range",
                        Some(block_index),
                        Some(band),
                        Some(offset + 4),
                        Some("eq.bandwidth"),
                        Some("INFERRED"),
                        format!(
                            "PEQ r{band} bandwidth raw {} is outside software range 0..=1000",
                            decoded.bandwidth.raw
                        ),
                    );
                }
                if decoded.pad != [0, 0] {
                    report.info(
                        "eq_unknown_pad_nonzero",
                        Some(block_index),
                        Some(band),
                        Some(offset + 6),
                        Some("eq.unknown_pad"),
                        Some("UNKNOWN"),
                        format!(
                            "PEQ r{band} unknown pad bytes {} are preserved byte-for-byte by RMW",
                            crate::io::hex_encode(&decoded.pad)
                        ),
                    );
                }
            }
            Err(error) => report.error(
                "decode_error",
                Some(block_index),
                Some(band),
                Some(offset),
                None,
                None,
                format!("PEQ r{band} decode failed: {error}"),
            ),
        }
    }

    // r31 output.
    let r31_offset = 248;
    match decode_output(bytes) {
        Ok(output) => {
            if output.enable.enabled.is_none() {
                report.error(
                    "output_enable_unknown_value",
                    Some(block_index),
                    Some(31),
                    Some(r31_offset),
                    Some("output.enable"),
                    Some("VERIFIED_RUNTIME"),
                    format!(
                        "r31 enable raw 0x{:02X} is outside verified/decodable values 0x00/0x01",
                        output.enable.raw
                    ),
                );
            }
            if output.polarity.inverted.is_none() {
                report.error(
                    "output_polarity_unknown_value",
                    Some(block_index),
                    Some(31),
                    Some(r31_offset + 1),
                    Some("output.polarity"),
                    Some("VERIFIED_RUNTIME"),
                    format!(
                        "r31 polarity raw 0x{:02X} is outside verified/decodable values 0x00/0x01",
                        output.polarity.raw
                    ),
                );
            }
            if !output.gain.in_verified_window {
                report.error(
                    "output_gain_out_of_policy_window",
                    Some(block_index),
                    Some(31),
                    Some(r31_offset + 2),
                    Some("output.gain"),
                    Some("VERIFIED_RUNTIME"),
                    format!(
                        "r31 gain raw {} is outside conservative policy window 480..=600",
                        output.gain.raw
                    ),
                );
            }
            if !output.time.runtime_verified_value {
                report.error(
                    "output_time_alignment_unverified_value",
                    Some(block_index),
                    Some(31),
                    Some(r31_offset + 4),
                    Some("output.time_alignment"),
                    Some("VERIFIED_RUNTIME"),
                    format!(
                        "r31 time raw {} is outside H3-tested conservative values {{0,5,10,20}}",
                        output.time.raw
                    ),
                );
            }
            report.info(
                "output_unknown_bytes",
                Some(block_index),
                Some(31),
                Some(r31_offset + 6),
                Some("r31.eq_on"),
                Some("UNKNOWN"),
                format!(
                    "r31 bytes 6..7 ({:02X}{:02X}) are UNKNOWN and preserved by RMW; not EQ bypass/preset controls",
                    output.eq_on_raw, output.eq_preset_raw
                ),
            );
        }
        Err(error) => report.error(
            "decode_error",
            Some(block_index),
            Some(31),
            Some(r31_offset),
            None,
            None,
            format!("r31 decode failed: {error}"),
        ),
    }

    // r32 crossover.
    let r32_offset = 256;
    match decode_r32(bytes) {
        Ok(crossover) => {
            let hpf = u32::from(crossover.hpf_freq.hz);
            if !(u32::from(CROSSOVER_FREQ_MIN_HZ)..=u32::from(CROSSOVER_FREQ_MAX_HZ)).contains(&hpf)
            {
                report.error(
                    "crossover_hpf_freq_out_of_range",
                    Some(block_index),
                    Some(32),
                    Some(r32_offset),
                    Some("crossover.hpf_freq"),
                    Some("VERIFIED_RUNTIME"),
                    format!(
                        "r32 HPF frequency {hpf} Hz is outside candidate range {CROSSOVER_FREQ_MIN_HZ}..={CROSSOVER_FREQ_MAX_HZ}"
                    ),
                );
            }
            let lpf = u32::from(crossover.lpf_freq.hz);
            if !(u32::from(CROSSOVER_FREQ_MIN_HZ)..=u32::from(CROSSOVER_FREQ_MAX_HZ)).contains(&lpf)
            {
                report.error(
                    "crossover_lpf_freq_out_of_range",
                    Some(block_index),
                    Some(32),
                    Some(r32_offset + 4),
                    Some("crossover.lpf_freq"),
                    Some("VERIFIED_RUNTIME"),
                    format!(
                        "r32 LPF frequency {lpf} Hz is outside candidate range {CROSSOVER_FREQ_MIN_HZ}..={CROSSOVER_FREQ_MAX_HZ}"
                    ),
                );
            }
            report.info(
                "crossover_unproven_codes",
                Some(block_index),
                Some(32),
                Some(r32_offset + 2),
                Some("crossover.codes"),
                Some("UNKNOWN"),
                format!(
                    "r32 type/slope/filter-code bytes (hpf_type=0x{:02X}, hpf_slope=0x{:02X}, lpf_type=0x{:02X}, lpf_slope=0x{:02X}) are UNKNOWN/INFERRED and preserved by RMW",
                    crossover.hpf_type.raw,
                    crossover.hpf_slope.raw,
                    crossover.lpf_type.raw,
                    crossover.lpf_slope.raw
                ),
            );
        }
        Err(error) => report.error(
            "decode_error",
            Some(block_index),
            Some(32),
            Some(r32_offset),
            None,
            None,
            format!("r32 decode failed: {error}"),
        ),
    }

    // r33 routing.
    let r33_offset = 264;
    match decode_r33_block(bytes, Some(block_index)) {
        Ok(routing) => {
            for (lane, raw) in &routing.outside_verified_values {
                report.error(
                    "routing_nonconservative_lane",
                    Some(block_index),
                    Some(33),
                    Some(r33_offset + *lane),
                    Some("routing.lanes"),
                    Some("VERIFIED_RUNTIME"),
                    format!(
                        "r33 lane {lane} raw 0x{raw:02X} is outside conservative values {{0x00,0x64}}"
                    ),
                );
            }
        }
        Err(error) => report.error(
            "decode_error",
            Some(block_index),
            Some(33),
            Some(r33_offset),
            None,
            None,
            format!("r33 decode failed: {error}"),
        ),
    }

    // Unknown/unsupported records r34..r36 are reported as read-only notes.
    for record in [34_u8, 35, 36] {
        let offset = usize::from(record) * 8;
        let raw = &bytes[offset..offset + 8];
        let field = match record {
            34 => "r34",
            35 => "r35",
            _ => "r36",
        };
        report.info(
            "unknown_record_read_only",
            Some(block_index),
            Some(record),
            Some(offset),
            Some(field),
            Some("UNKNOWN"),
            format!(
                "r{record} ({}) is opaque/unsupported or limiter-associated and read-only; preserved byte-for-byte",
                crate::io::hex_encode(raw)
            ),
        );
    }
}

fn validate_globals(globals: &[u8; 24], report: &mut Report) {
    report.globals_checked = true;
    match decode_globals(globals) {
        Ok(decoded) => {
            let raw = decoded.g1.level.raw;
            if raw > 66 {
                report.error(
                    "globals_master_volume_out_of_range",
                    None,
                    None,
                    Some(8),
                    Some("master_volume"),
                    Some("VERIFIED_RUNTIME"),
                    format!("G1 master volume raw {raw} exceeds codec range 0..=66"),
                );
            } else if !decoded.g1.level.in_runtime_verified_window {
                report.warning(
                    "globals_master_volume_outside_runtime_window",
                    None,
                    None,
                    Some(8),
                    Some("master_volume"),
                    Some("VERIFIED_RUNTIME"),
                    format!(
                        "G1 master volume raw {raw} is outside TEST-009 runtime window 48..=66"
                    ),
                );
            }
            report.info(
                "globals_unknown_semantics",
                None,
                None,
                Some(0),
                Some("globals"),
                Some("UNKNOWN"),
                "G0[0] source/mode label, G0/G1 unknown bytes and the opaque G2 block remain UNKNOWN; preserved by RMW"
                    .to_owned(),
            );
        }
        Err(error) => report.error(
            "decode_error",
            None,
            None,
            Some(0),
            Some("globals"),
            None,
            format!("globals decode failed: {error}"),
        ),
    }
}
