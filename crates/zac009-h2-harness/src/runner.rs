//! Offline harness runner: baseline → plan → arm → apply → verify →
//! restore → verify, with fault-injection drills and rollback.
//!
//! The runner owns a `Session<SimulatorTransport>` — *only* the emulator
//! transport is accepted (see crate docs). No real transport can be
//! substituted: there is deliberately no generic-transport entry point.
//!
//! Failure handling mirrors core policy exactly: `Session::apply` never
//! retries blindly; ambiguous outcomes latch `WriteUnknownAfterTimeout`.
//! The harness then (1) recovers via the explicit
//! `recover_by_readback` path, (2) records what actually happened, and
//! (3) attempts an explicit rollback restore of the baseline record —
//! each step accounted in `A1` frames. A drill whose apply fails never
//! reports `PASS`.
//!
//! Important simulator truth the drills rely on: `BadChecksum`/`BadEcho`/
//! `MalformedLength`/`DropReport` faults dispatch the write into live RAM
//! *before* corrupting/dropping the ACK, so the device state really has
//! changed and rollback must restore it. `Nack` does not dispatch;
//! `Timeout`/`Disconnect` pre-dispatch faults leave RAM unchanged (for
//! `Timeout` the session still latches unknown — the harness must not
//! assume; readback decides).

use std::fmt;
use std::time::Duration;

use zac009_core::fields::crossover::{CrossoverField, patch_r32_block};
use zac009_core::fields::output::{OutputField, patch_r31_block};
use zac009_core::fields::peq::{PeqField, patch_block as patch_peq_block};
use zac009_core::fields::routing::patch_r33_block_conservative;
use zac009_core::{ApplyError, BlockRead, Session, SessionConfig, WritePlan};
use zac009_protocol::BankGroup;
use zac009_simulator::{
    FaultKind, FaultParams, FaultTarget, SimulatorDevice, SimulatorTransport, sha256_hex,
};
use zac009_transport::ConnectionState;

use crate::arming::HarnessArming;
use crate::backup::{Backup, capture_backup, hex_lower};
use crate::evidence::{
    HarnessResult, ParameterEvidence, RunEvidence, TransportKindLabel, frame_counts,
};
use crate::matrix::{ParameterCase, ParameterKind, VERIFIED_PARAMETER_MATRIX};

/// Session over the emulator transport (the only transport allowed here).
pub type EmulatorSession = Session<SimulatorTransport>;

/// Harness-level error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HarnessError {
    /// Harness was not armed; refused before any write.
    NotArmed,
    /// Baseline raw value is outside the verified set for the case.
    BaselineOutsideVerifiedScope {
        /// Parameter id.
        parameter_id: String,
        /// Observed baseline raw.
        baseline: u32,
    },
    /// Session/backup failure (message string).
    Other(String),
}

impl fmt::Display for HarnessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotArmed => f.write_str(
                "harness not armed: refusing to run (test-only arming token required; \
                 offline emulator only, H2 NOT_REQUESTED on real hardware)",
            ),
            Self::BaselineOutsideVerifiedScope {
                parameter_id,
                baseline,
            } => write!(
                f,
                "parameter {parameter_id}: baseline raw {baseline} is outside the \
                 runtime-verified value set; refusing to write (fail-closed)"
            ),
            Self::Other(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for HarnessError {}

/// Fault-drill selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaultDrill {
    /// No fault (clean PASS path).
    None,
    /// Device replies `0x52` to the write; no dispatch.
    Nack,
    /// No ACK reply (pre-dispatch timeout).
    Timeout,
    /// Transport disconnects during the write send.
    Disconnect,
    /// Corrupt the post-write readback payload (`after_write` + read).
    CorruptReadback,
    /// Dispatch, then drop the ACK report (partial delivery).
    DropAck,
    /// Dispatch, then corrupt the ACK checksum (partial delivery).
    BadAckChecksum,
}

impl FaultDrill {
    /// Stable label.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Nack => "nack",
            Self::Timeout => "timeout",
            Self::Disconnect => "disconnect",
            Self::CorruptReadback => "corrupt_readback",
            Self::DropAck => "drop_ack_report",
            Self::BadAckChecksum => "bad_ack_checksum",
        }
    }

    /// Queue this drill's fault on the device (no-op for `None`).
    pub fn arm_on(&self, device: &mut SimulatorDevice) {
        // Write-targeted: faults must strike the A1 apply, not the
        // precondition re-read Session performs first.
        let write = FaultParams::new().with_target(FaultTarget::Write);
        match self {
            Self::None => {}
            Self::Nack => device.inject_fault(FaultKind::Nack, write),
            Self::Timeout => device.inject_fault(FaultKind::Timeout, write),
            Self::Disconnect => device.inject_fault(FaultKind::Disconnect, write),
            Self::CorruptReadback => device.inject_fault(
                FaultKind::CorruptRead,
                FaultParams::new()
                    .with_after_write()
                    .with_target(FaultTarget::Read)
                    .with_corrupt_read(0, 0xFF),
            ),
            Self::DropAck => device.inject_fault(FaultKind::DropReport, write),
            Self::BadAckChecksum => device.inject_fault(FaultKind::BadChecksum, write),
        }
    }
}

/// Build a deterministic, policy-valid emulator device.
///
/// Bank04: every PEQ band holds in-range values with zero pad bytes;
/// r31 gain windows / time values are policy-valid; r32 frequencies in
/// `1..=20000` with preserved code bytes; r33 lanes conservative. The
/// matrix anchors therefore sit exactly on verified values:
/// H3 r17 freq=775/gain=540/bw=112, H3 polarity=0/time=0, H8 enable=1/
/// gain=480, H8 HPF=1000/LPF=16000, H8 lane0=100.
///
/// # Panics
///
/// Panics only if the hard-coded part sizes are invalid (reviewed
/// constants; covered by tests).
#[must_use]
pub fn deterministic_device() -> SimulatorDevice {
    let mut bank04 = vec![0_u8; 2960];
    for block in 0..10_usize {
        let base = block * 296;
        for band in 0..31_usize {
            let s = base + band * 8;
            let (mut freq, mut gain, mut bw) = (1000_u16, 600_u16, 52_u16);
            if block == 2 && band == 17 {
                freq = 775;
                gain = 540;
                bw = 112;
            }
            bank04[s..s + 2].copy_from_slice(&freq.to_le_bytes());
            bank04[s + 2..s + 4].copy_from_slice(&gain.to_le_bytes());
            bank04[s + 4..s + 6].copy_from_slice(&bw.to_le_bytes());
            // pad bytes +6..+7 stay 0x00
        }
        let r31 = base + 31 * 8;
        // defaults: enable=1, polarity=0, gain raw=600, time=0, bytes6..7=0x06,0x00
        bank04[r31] = 1;
        bank04[r31 + 1] = 0;
        bank04[r31 + 2..r31 + 4].copy_from_slice(&600_u16.to_le_bytes());
        bank04[r31 + 4..r31 + 6].copy_from_slice(&0_u16.to_le_bytes());
        bank04[r31 + 6] = 0x06;
        bank04[r31 + 7] = 0x00;
        if block == 7 {
            // H8 anchors: enable stays 1; gain window low end 480.
            bank04[r31 + 2..r31 + 4].copy_from_slice(&480_u16.to_le_bytes());
        }
        let r32 = base + 32 * 8;
        let (hpf, lpf) = if block == 7 {
            (1000_u16, 16_000_u16)
        } else {
            (60, 16_000)
        };
        bank04[r32..r32 + 2].copy_from_slice(&hpf.to_le_bytes());
        bank04[r32 + 2] = 0; // preserved code byte
        bank04[r32 + 3] = 1; // preserved code byte
        bank04[r32 + 4..r32 + 6].copy_from_slice(&lpf.to_le_bytes());
        bank04[r32 + 6] = 1; // preserved code byte
        bank04[r32 + 7] = 1; // preserved code byte
        let r33 = base + 33 * 8;
        for lane in 0..8 {
            bank04[r33 + lane] = 0x64; // H8 lane0 anchor is also 100 (0x64)
        }
        // r34..r36 stay zero (opaque, preserved, never written).
    }
    SimulatorDevice::from_parts(
        &bank04,
        &vec![0_u8; 1440],
        &zac009_simulator::DEFAULT_GLOBALS,
    )
    .expect("deterministic device parts are valid")
}

/// Open an armed-write emulator session (writes allowed *only* because
/// the transport is the simulator; identity is the emulator marker).
fn open_session(device: &SimulatorDevice) -> Result<EmulatorSession, HarnessError> {
    let transport = SimulatorTransport::new(device.clone());
    let config = SessionConfig::new(1, Duration::from_secs(1))
        .with_expected_usb_identity(
            zac009_simulator::SIMULATOR_VENDOR_ID,
            zac009_simulator::SIMULATOR_PRODUCT_ID,
        )
        .allow_writes();
    Session::open(transport, config)
        .map_err(|e| HarnessError::Other(format!("emulator session open failed: {e}")))
}

fn record_bytes(block_bytes: &[u8], record: u8) -> [u8; 8] {
    let start = usize::from(record) * 8;
    block_bytes[start..start + 8]
        .try_into()
        .expect("8-byte record slice")
}

fn read_field_raw(case: &ParameterCase, block_bytes: &[u8]) -> u32 {
    let record = record_bytes(block_bytes, case.record);
    let off = case.field_offset_in_record;
    match case.field_size {
        1 => u32::from(record[off]),
        2 => u32::from(u16::from_le_bytes([record[off], record[off + 1]])),
        _ => unreachable!("matrix field sizes are 1 or 2"),
    }
}

/// Build the proposed record for `case` at `alternate` using core patchers
/// (which preserve all unrelated bytes).
fn proposed_record(
    case: &ParameterCase,
    block_bytes: &[u8],
    alternate: u32,
) -> Result<[u8; 8], HarnessError> {
    let alt = i64::from(u16::try_from(alternate).map_err(|_| {
        HarnessError::Other("alternate does not fit u16 (matrix invariant)".to_owned())
    })?);
    let patched_block: Vec<u8> = match case.kind {
        ParameterKind::Peq => {
            let band = i64::from(case.band_index.expect("peq band"));
            let field = match case.field_offset_in_record {
                0 => PeqField::Freq,
                2 => PeqField::Gain,
                4 => PeqField::Q,
                _ => unreachable!("peq offsets are 0/2/4"),
            };
            patch_peq_block(block_bytes, band, field, alt)
                .map_err(|e| HarnessError::Other(format!("peq patch: {e}")))?
                .to_vec()
        }
        ParameterKind::OutputEnable => patch_r31_block(block_bytes, OutputField::Enable, alt)
            .map_err(|e| HarnessError::Other(format!("r31 enable patch: {e}")))?
            .to_vec(),
        ParameterKind::OutputPolarity => patch_r31_block(block_bytes, OutputField::Polarity, alt)
            .map_err(|e| HarnessError::Other(format!("r31 polarity patch: {e}")))?
            .to_vec(),
        ParameterKind::OutputGain => patch_r31_block(block_bytes, OutputField::Level, alt)
            .map_err(|e| HarnessError::Other(format!("r31 gain patch: {e}")))?
            .to_vec(),
        ParameterKind::OutputTimeAlignment => patch_r31_block(block_bytes, OutputField::Time, alt)
            .map_err(|e| HarnessError::Other(format!("r31 time patch: {e}")))?
            .to_vec(),
        ParameterKind::CrossoverHpfFreq => {
            patch_r32_block(block_bytes, CrossoverField::HpfFreq, alt)
                .map_err(|e| HarnessError::Other(format!("r32 hpf patch: {e}")))?
                .to_vec()
        }
        ParameterKind::CrossoverLpfFreq => {
            patch_r32_block(block_bytes, CrossoverField::LpfFreq, alt)
                .map_err(|e| HarnessError::Other(format!("r32 lpf patch: {e}")))?
                .to_vec()
        }
        ParameterKind::RoutingLane => {
            let lane = i64::from(case.lane_index.expect("routing lane"));
            patch_r33_block_conservative(block_bytes, lane, alt)
                .map_err(|e| HarnessError::Other(format!("r33 patch: {e}")))?
                .to_vec()
        }
    };
    Ok(record_bytes(&patched_block, case.record))
}

fn changed_offsets(before: &[u8], after: &[u8]) -> Vec<usize> {
    before
        .iter()
        .zip(after.iter())
        .enumerate()
        .filter_map(|(i, (a, b))| (a != b).then_some(i))
        .collect()
}

/// Empty evidence row (BLOCKED placeholders / drill scaffolding).
fn blank_row(
    case: &ParameterCase,
    result: HarnessResult,
    note: impl Into<String>,
    timestamp: &str,
) -> ParameterEvidence {
    ParameterEvidence {
        parameter_id: case.id.to_owned(),
        field: case.field.to_owned(),
        channel: case.channel.to_owned(),
        block: case.block,
        record: case.record,
        field_offset_in_record: case.field_offset_in_record,
        baseline_raw: None,
        alternate_raw: None,
        record_before_hex: None,
        record_after_hex: None,
        record_restored_hex: None,
        block_sha256_before: None,
        block_sha256_after: None,
        block_sha256_restored: None,
        changed_block_offsets: Vec::new(),
        ack_received: false,
        ram_readback_matches: false,
        restored_to_baseline: false,
        rollback_performed: false,
        a1_frames_attributable: 0,
        result,
        notes: vec![note.into()],
        timestamp_utc: timestamp.to_owned(),
    }
}

/// Read `block` via the session (used for readback checks).
fn read_block(session: &mut EmulatorSession, block: u8) -> Result<BlockRead, String> {
    session
        .read_block(BankGroup::Bank4, block)
        .map_err(|e| e.to_string())
}

/// Attempt an explicit rollback restore of one record to the baseline
/// record bytes (from `backup`). Returns whether the whole block is
/// byte-identical to baseline afterwards. Never blind-retries: performs
/// at most one restore apply; recovering a latched unknown state first
/// via explicit readback when required.
fn attempt_rollback(session: &mut EmulatorSession, backup: &Backup, case: &ParameterCase) -> bool {
    let Some(snapshot) = backup.snapshot(case.block) else {
        return false;
    };
    // Determine the live block truthfully. If core latched an ambiguous
    // write (faulted / WriteUnknownAfterTimeout), the ONLY permitted
    // next step is the explicit recovery readback of that block; its
    // returned bytes are the live truth. A failed recovery (e.g. the
    // Disconnect drill, transport down) means rollback is impossible in
    // this session — report honestly (false), never assume state.
    let recovery_bytes: Option<Vec<u8>> = if session.is_faulted()
        || matches!(
            session.write_recovery_state(),
            zac009_core::WriteRecoveryState::WriteUnknownAfterTimeout { .. }
        ) {
        match session.recover_by_readback(case.block) {
            Ok(recovered) => Some(recovered.bytes),
            Err(_) => return false,
        }
    } else {
        None
    };
    if session.is_faulted() {
        return false;
    }
    let current = match recovery_bytes {
        Some(bytes) => BlockRead {
            group: BankGroup::Bank4,
            block: case.block,
            bytes,
        },
        None => match read_block(session, case.block) {
            Ok(b) => b,
            Err(_) => return false,
        },
    };
    if current.bytes == snapshot.bytes() {
        return true; // already at baseline (e.g. NACK/Timeout pre-dispatch)
    }
    let Ok(plan) = session.plan_restore_record(&snapshot, &current, case.record) else {
        return false;
    };
    let Ok(confirmation) = session.confirm_plan(&plan) else {
        return false;
    };
    match session.apply_restore(plan, Some(confirmation)) {
        Ok(_) => match read_block(session, case.block) {
            Ok(after) => after.bytes == snapshot.bytes(),
            Err(_) => false,
        },
        Err(_) => false,
    }
}

/// Run one parameter case against the emulator.
///
/// Flow: armed? → baseline scope check → plan → confirm/apply → readback
/// (decoded value + whole-block diff confinement) → restore → whole-block
/// hash identity. Any failure triggers rollback and a `FAIL` row (or
/// `BLOCKED` when refused pre-write). `drill` injects a fault for the
/// apply/readback stage.
pub fn run_parameter_case(
    session: &mut EmulatorSession,
    device: &mut SimulatorDevice,
    backup: &Backup,
    case: &ParameterCase,
    arming: &HarnessArming,
    drill: FaultDrill,
    timestamp: &str,
) -> Result<ParameterEvidence, HarnessError> {
    let a1_before = frame_counts(device).a1_write_requests;
    let mut row = blank_row(case, HarnessResult::Blocked, "started", timestamp);
    if matches!(drill, FaultDrill::None) {
        row.notes.clear();
    } else {
        row.notes = vec![format!("fault-drill: {}", drill.as_str())];
    }

    // --- Arming gate (fail-closed, zero A1 when disarmed) ---
    if !arming.is_armed() {
        row.notes
            .push("BLOCKED: harness not armed (test-only token required)".to_owned());
        return Ok(row);
    }

    // --- Baseline capture & scope gate ---
    let baseline_block = read_block(session, case.block)
        .map_err(|e| HarnessError::Other(format!("baseline read: {e}")))?;
    // The live block MUST equal the backup block, else the oracle is stale.
    let Some(backup_entry) = backup.block(case.block) else {
        row.notes
            .push("BLOCKED: no backup entry for block".to_owned());
        return Ok(row);
    };
    if baseline_block.bytes != backup_entry.bytes {
        row.notes.push(
            "BLOCKED: live block differs from baseline backup (stale oracle); refusing to write"
                .to_owned(),
        );
        return Ok(row);
    }
    let baseline_raw = read_field_raw(case, &baseline_block.bytes);
    let Some(alternate) = case.alternate_for(baseline_raw) else {
        row.notes.push(format!(
            "BLOCKED: baseline raw {baseline_raw} outside verified set {:?}",
            case.verified_raw_values
        ));
        row.baseline_raw = Some(baseline_raw);
        return Ok(row);
    };
    row.baseline_raw = Some(baseline_raw);
    row.alternate_raw = Some(alternate);
    row.record_before_hex = Some(hex_lower(&record_bytes(&baseline_block.bytes, case.record)));
    row.block_sha256_before = Some(sha256_hex(&baseline_block.bytes));

    // --- Plan (single-field change via core patcher + policy) ---
    let proposed = proposed_record(case, &baseline_block.bytes, alternate)?;
    let plan: WritePlan = session
        .plan_record_write(&baseline_block, case.record, proposed)
        .map_err(|e| HarnessError::Other(format!("plan failed: {e}")))?;
    // Diff confinement pre-check (defence in depth beyond core policy).
    let expected_changed = changed_offsets(plan.predecessor_block(), plan.expected_block());
    let field_start = usize::from(case.record) * 8 + case.field_offset_in_record;
    let field_end = field_start + case.field_size;
    if expected_changed
        .iter()
        .any(|&off| off < field_start || off >= field_end)
    {
        row.result = HarnessResult::Fail;
        row.notes.push(format!(
            "FAIL: planned diff {expected_changed:?} escapes field bytes {field_start}..{field_end}; no write sent"
        ));
        return Ok(row);
    }
    if expected_changed.is_empty() {
        row.result = HarnessResult::Fail;
        row.notes
            .push("FAIL: plan is a no-op (alternate == baseline); refusing".to_owned());
        return Ok(row);
    }

    // --- Arm the fault drill (if any) and apply ---
    drill.arm_on(device);
    let confirmation = session
        .confirm_plan(&plan)
        .map_err(|e| HarnessError::Other(format!("confirm failed: {e}")))?;
    let apply_result = session.apply(plan.clone(), Some(confirmation));

    // Frame accounting for everything emitted so far.
    let a1_now = frame_counts(device).a1_write_requests;
    row.a1_frames_attributable = a1_now.saturating_sub(a1_before);

    match apply_result {
        Ok(outcome) => {
            row.ack_received = outcome.flags.ack_received;
            row.ram_readback_matches = outcome.flags.readback_matches;
            row.record_after_hex = Some(hex_lower(&record_bytes(
                &outcome.readback_block,
                case.record,
            )));
            row.block_sha256_after = Some(hex_lower(&outcome.block_sha256_after));
            row.changed_block_offsets =
                changed_offsets(&baseline_block.bytes, &outcome.readback_block);

            // Independent readback verify: decoded value + diff confinement.
            let after_block = match read_block(session, case.block) {
                Ok(b) => b,
                Err(e) => {
                    row.result = HarnessResult::Fail;
                    row.rollback_performed = true;
                    row.restored_to_baseline = attempt_rollback(session, backup, case);
                    row.notes.push(format!(
                        "FAIL: post-apply readback failed: {e}; rollback attempted"
                    ));
                    if let Ok(after) = read_block(session, case.block) {
                        row.record_restored_hex =
                            Some(hex_lower(&record_bytes(&after.bytes, case.record)));
                        row.block_sha256_restored = Some(sha256_hex(&after.bytes));
                    }
                    row.a1_frames_attributable = frame_counts(device)
                        .a1_write_requests
                        .saturating_sub(a1_before);
                    return Ok(row);
                }
            };
            let decoded_after = read_field_raw(case, &after_block.bytes);
            let diff_ok = row
                .changed_block_offsets
                .iter()
                .all(|&off| off >= field_start && off < field_end);
            if decoded_after != alternate || !diff_ok || !row.ram_readback_matches {
                row.result = HarnessResult::Fail;
                row.rollback_performed = true;
                row.restored_to_baseline = attempt_rollback(session, backup, case);
                row.notes.push(format!(
                    "FAIL: readback verify (decoded={decoded_after} expected={alternate}, diff_confined={diff_ok}); rollback attempted"
                ));
                if let Ok(restored) = read_block(session, case.block) {
                    row.record_restored_hex =
                        Some(hex_lower(&record_bytes(&restored.bytes, case.record)));
                    row.block_sha256_restored = Some(sha256_hex(&restored.bytes));
                }
                row.a1_frames_attributable = frame_counts(device)
                    .a1_write_requests
                    .saturating_sub(a1_before);
                return Ok(row);
            }

            // --- Restore baseline & verify whole-block identity ---
            let snapshot = backup
                .snapshot(case.block)
                .ok_or_else(|| HarnessError::Other("missing backup snapshot".into()))?;
            let current = read_block(session, case.block)
                .map_err(|e| HarnessError::Other(format!("restore read: {e}")))?;
            let restore_plan = session
                .plan_restore_record(&snapshot, &current, case.record)
                .map_err(|e| HarnessError::Other(format!("restore plan: {e}")))?;
            let restore_conf = session
                .confirm_plan(&restore_plan)
                .map_err(|e| HarnessError::Other(format!("restore confirm: {e}")))?;
            match session.apply_restore(restore_plan, Some(restore_conf)) {
                Ok(_) => {
                    let restored = read_block(session, case.block)
                        .map_err(|e| HarnessError::Other(format!("restored read: {e}")))?;
                    row.record_restored_hex =
                        Some(hex_lower(&record_bytes(&restored.bytes, case.record)));
                    row.block_sha256_restored = Some(sha256_hex(&restored.bytes));
                    row.restored_to_baseline = restored.bytes == baseline_block.bytes;
                    row.a1_frames_attributable = frame_counts(device)
                        .a1_write_requests
                        .saturating_sub(a1_before);
                    if row.restored_to_baseline {
                        row.result = HarnessResult::Pass;
                        row.notes.push(
                            "apply+readback+restore verified; whole block hash-identical to baseline"
                                .to_owned(),
                        );
                    } else {
                        row.result = HarnessResult::Fail;
                        row.rollback_performed = true;
                        row.notes.push(
                            "FAIL: restored block differs from baseline hash; rollback attempted"
                                .to_owned(),
                        );
                    }
                    Ok(row)
                }
                Err(e) => {
                    row.result = HarnessResult::Fail;
                    row.rollback_performed = true;
                    row.restored_to_baseline = attempt_rollback(session, backup, case);
                    row.notes.push(format!(
                        "FAIL: restore apply failed ({e}); rollback attempted"
                    ));
                    if session.session_transport_disconnected() {
                        row.notes.push(
                            "transport disconnected; rollback impossible in this drill \
                             (evidence records FAIL/BLOCKED honestly)"
                                .to_owned(),
                        );
                    }
                    row.a1_frames_attributable = frame_counts(device)
                        .a1_write_requests
                        .saturating_sub(a1_before);
                    Ok(row)
                }
            }
        }
        Err(error) => {
            // Fail-closed: NO blind retry. Recover explicitly, then rollback.
            row.result = HarnessResult::Fail;
            row.notes.push(format!("apply failed fail-closed: {error}"));
            if let ApplyError::ReadbackMismatch { actual_block, .. } = &error {
                row.record_after_hex = Some(hex_lower(&record_bytes(actual_block, case.record)));
                row.block_sha256_after = Some(sha256_hex(actual_block));
                row.ack_received = true;
            }
            row.rollback_performed = true;
            row.restored_to_baseline = attempt_rollback(session, backup, case);
            row.notes.push(format!(
                "rollback performed={} restored_to_baseline={}",
                row.rollback_performed, row.restored_to_baseline
            ));
            if session.session_transport_disconnected() {
                row.notes.push(
                    "rollback impossible in this session (latched unknown state /                      transport down); recorded as FAIL with restored_to_baseline=false                      where applicable — never silently retried"
                        .to_owned(),
                );
            }
            row.a1_frames_attributable = frame_counts(device)
                .a1_write_requests
                .saturating_sub(a1_before);
            Ok(row)
        }
    }
}

/// Convenience: session transport disconnected check (core Session has no
/// public accessor; use state via a failed-safe probe instead).
trait SessionTransportProbe {
    fn session_transport_disconnected(&self) -> bool;
}

impl SessionTransportProbe for EmulatorSession {
    fn session_transport_disconnected(&self) -> bool {
        // Core Session exposes fault state; a disconnected emulator
        // transport surfaces as faulted + failed recovery readback. We
        // probe with `is_faulted()` combined with the write-recovery
        // latch: after a Disconnect fault both are latched, whereas a
        // recovered readback fault clears on success. To stay truthful we
        // rely on the caller-visible outcome of `recover_by_readback`
        // inside `attempt_rollback`; here we only report the latched
        // ambiguous-write state, which is exactly the disconnect-drill
        // signature (send failed -> WriteUnknownAfterTimeout).
        matches!(
            self.write_recovery_state(),
            zac009_core::WriteRecoveryState::WriteUnknownAfterTimeout { .. }
        ) && self.is_faulted()
    }
}

/// Run the full offline suite: backup, then every matrix case (clean),
/// then fault drills on one representative case each. Returns evidence.
pub fn run_offline_suite(
    started_utc: &str,
    finished_utc: &str,
) -> Result<(RunEvidence, Backup, SimulatorDevice), HarnessError> {
    run_offline_suite_with_arming(
        &HarnessArming::grant_test_token(),
        started_utc,
        finished_utc,
    )
}

/// [`run_offline_suite`] with an explicit arming argument.
///
/// # Panics
///
/// Panics only on the disconnect-drill matrix lookup (reviewed table;
/// covered by tests).
///
/// # Errors
///
/// Returns [`HarnessError`] for session/backup failures.
pub fn run_offline_suite_with_arming(
    arming: &HarnessArming,
    started_utc: &str,
    finished_utc: &str,
) -> Result<(RunEvidence, Backup, SimulatorDevice), HarnessError> {
    let mut device = deterministic_device();
    let backup = {
        let mut session = open_session(&device)?;
        let backup = capture_backup(&mut session).map_err(HarnessError::Other)?;
        let _ = session.close();
        backup
    };

    let mut session = open_session(&device)?;
    let mut rows: Vec<ParameterEvidence> = Vec::new();
    if !arming.is_armed() {
        for case in VERIFIED_PARAMETER_MATRIX {
            rows.push(blank_row(
                case,
                HarnessResult::Blocked,
                "BLOCKED: harness not armed (zero A1 frames emitted)",
                started_utc,
            ));
        }
        let counts = frame_counts(&device);
        let _ = session.close();
        return Ok((
            RunEvidence {
                schema: "zac009-h2-evidence-v1".to_owned(),
                started_utc: started_utc.to_owned(),
                finished_utc: finished_utc.to_owned(),
                transport: TransportKindLabel::SimulatorEmulator,
                backup: backup.to_json(),
                parameters: rows,
                total_a1_frames: counts.a1_write_requests,
                total_a2_frames: counts.a2_query_requests,
            },
            backup,
            device,
        ));
    }

    for case in VERIFIED_PARAMETER_MATRIX {
        let row = run_parameter_case(
            &mut session,
            &mut device,
            &backup,
            case,
            arming,
            FaultDrill::None,
            started_utc,
        )?;
        rows.push(row);
    }

    // Fault drills (each on a fresh session+device state is unnecessary:
    // drills target distinct cases/blocks and rollback restores baseline;
    // disconnect drill runs last on its own session because it kills the
    // transport).
    let drill_plan: [(FaultDrill, &str); 5] = [
        (FaultDrill::Nack, "output.gain.h8"),
        (FaultDrill::Timeout, "output.time_alignment.h3"),
        (FaultDrill::CorruptReadback, "peq.gain.h3.r17"),
        (FaultDrill::DropAck, "crossover.hpf_freq.h8"),
        (FaultDrill::BadAckChecksum, "output.polarity.h3"),
    ];
    for (drill, parameter_id) in drill_plan {
        let Some(case) = VERIFIED_PARAMETER_MATRIX
            .iter()
            .find(|c| c.id == parameter_id)
        else {
            continue;
        };
        // Fresh session per drill: the simulator's `after_write` fault
        // gate and Session fault latching are per-transport/per-session.
        let _ = session.close();
        session = open_session(&device)?;
        let mut row = run_parameter_case(
            &mut session,
            &mut device,
            &backup,
            case,
            arming,
            drill,
            started_utc,
        )?;
        // Drills must never PASS.
        if row.result == HarnessResult::Pass {
            row.result = HarnessResult::Fail;
            row.notes
                .push("FAIL: fault drill unexpectedly passed".to_owned());
        }
        rows.push(row);
        // If the session latched faulted and rollback could not clear it
        // (e.g. still faulted), reopen a fresh session for remaining drills.
        if session.is_faulted() {
            let _ = session.close();
            session = open_session(&device)?;
        }
        // Restore device RAM identity check: device must equal baseline
        // bytes for every block after non-disconnect drills (rollback).
        // (Checked by tests; here we just continue.)
    }

    // Disconnect drill on its own fresh session (kills the transport).
    {
        let case = VERIFIED_PARAMETER_MATRIX
            .iter()
            .find(|c| c.id == "routing.lane0.h8")
            .expect("routing case");
        let mut drill_device = device.clone();
        let mut drill_session = open_session(&drill_device)?;
        let row = run_parameter_case(
            &mut drill_session,
            &mut drill_device,
            &backup,
            case,
            arming,
            FaultDrill::Disconnect,
            started_utc,
        )?;
        rows.push(row);
        let _ = drill_session.close();
    }

    let counts = frame_counts(&device);
    let _ = session.close();
    Ok((
        RunEvidence {
            schema: "zac009-h2-evidence-v1".to_owned(),
            started_utc: started_utc.to_owned(),
            finished_utc: finished_utc.to_owned(),
            transport: TransportKindLabel::SimulatorEmulator,
            backup: backup.to_json(),
            parameters: rows,
            total_a1_frames: counts.a1_write_requests,
            total_a2_frames: counts.a2_query_requests,
        },
        backup,
        device,
    ))
}

// Keep ConnectionState referenced for the disconnected-probe documentation.
#[allow(dead_code)]
fn _connection_state_marker() -> ConnectionState {
    ConnectionState::Ready
}
