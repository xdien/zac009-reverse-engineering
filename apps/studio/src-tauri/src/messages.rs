//! Operator-facing warnings, limitations and unsupported-capability strings.
//!
//! Kept central so every command reports the same read-only/simulator-only
//! safety wording.

/// Warnings attached to connection and diagnostics results.
#[must_use]
pub fn connection_warnings() -> Vec<String> {
    vec![
        "Simulated device data comes from compile-time embedded copies of the tracked export-01 fixtures (SHA-256 verified at load) plus simulator default globals; it is not a live device capture.".to_owned(),
        "This build exposes read-only simulator commands plus explicit simulator-only dry-run plan/apply/verify/restore commands; no hardware transport path exists.".to_owned(),
    ]
}

/// Standard limitations attached to every success response.
#[must_use]
pub fn standard_limitations() -> Vec<String> {
    vec![
        "Offline simulator only: no hardware, HID, USB, UART, network or device node was opened, enumerated or probed.".to_owned(),
        "Device/preset mode is unknown (mode: null); no mode mapping is invented.".to_owned(),
        "ACK, RAM readback, DSP audio effect and EEPROM persistence are distinct states; persistedVerified, dspEffectVerified and hardwareValidated are always false.".to_owned(),
        "Hardware gates H1/H2 remain unauthorized; no hardware validation is claimed.".to_owned(),
        "Writes are permitted only to the in-memory simulator through explicit confirmed plans; mutations are ephemeral and no hardware, reset, mode-change or EEPROM flush path exists.".to_owned(),
    ]
}

/// Unsupported/out-of-scope capabilities reported by diagnostics.
#[must_use]
pub fn diagnostics_unsupported() -> Vec<String> {
    vec![
        "USB/HID transport: not implemented in this scaffold; no OS HID or device-node access exists.".to_owned(),
        "Bluetooth/mobile transport: not implemented; no control protocol is assumed.".to_owned(),
        "Hardware writes/apply/restore/reset/mode-change/EEPROM flush: disabled; simulator-only writes require an explicit dry-run plan and matching confirmation.".to_owned(),
        "Limiter and unknown records r34..r36: opaque/read-only; LIMITER_SUPPORTED=false.".to_owned(),
        "r31 bytes 6..7: UNKNOWN; not EQ bypass/preset controls; preserved by RMW and never exposed as writable controls.".to_owned(),
        "r32 crossover type/slope/filter-code bytes: UNKNOWN or INFERRED; not exposed as writable controls; toggles unsupported.".to_owned(),
        "r33 routing lane side mapping (even/odd Left/Right): unverified hypothesis; only 0x00/0x64 are conservative verified values.".to_owned(),
        "PEQ numeric encodings are INFERRED; runtime PEQ scope is H3 block 2 r17 only; all 310 bands/channels are not independently verified.".to_owned(),
    ]
}

/// Unsupported/read-only notes attached to a decoded channel read.
#[must_use]
pub fn channel_unsupported() -> Vec<String> {
    vec![
        "r31 bytes 6..7 are UNKNOWN; not EQ bypass/preset controls and preserved by RMW.".to_owned(),
        "r34..r36 (including limiter-associated candidates) are opaque/unsupported and read-only; LIMITER_SUPPORTED=false.".to_owned(),
        "r32 type/slope/filter-code bytes are UNKNOWN or INFERRED and not exposed as writable controls.".to_owned(),
        "r33 even/odd lane side mapping is an unverified hypothesis; only 0x00/0x64 are conservative verified values.".to_owned(),
        "PEQ numeric encodings are INFERRED; runtime PEQ scope is H3 block 2 r17 only; all 310 bands/channels are not independently verified.".to_owned(),
    ]
}

/// Warnings attached to the overview response.
#[must_use]
pub fn overview_warnings() -> Vec<String> {
    let mut warnings = connection_warnings();
    warnings.push(
        "Overview values are decoded from tracked fixture bytes and simulator session defaults; they are not live device measurements, and VERIFIED_RUNTIME labels describe prior documented bench scope rather than a measurement taken by this app."
            .to_owned(),
    );
    warnings
}

/// Limitations attached to the overview response.
#[must_use]
pub fn overview_limitations() -> Vec<String> {
    let mut limitations = standard_limitations();
    limitations.push(
        "Fixture manifest export mode 2 is capture metadata, not a device/preset mode; device mode remains unknown (mode: null)."
            .to_owned(),
    );
    limitations.push(
        "Overview shows concise per-channel summaries: PEQ numeric encodings are INFERRED, PEQ pad bytes and r31 bytes 6..7 and r34..r36 are UNKNOWN, and only H3 block 2 r17 is within the PEQ runtime-verified scope."
            .to_owned(),
    );
    limitations
}

/// Unsupported/read-only notes reported by the overview endpoint.
#[must_use]
pub fn overview_unsupported() -> Vec<String> {
    let mut unsupported = channel_unsupported();
    unsupported.push(
        "Overview is read-only summary data; no apply, restore, reset, mode-change, save or persistence action exists."
            .to_owned(),
    );
    unsupported
}

/// Limitations attached to snapshot capture and snapshot-bearing responses.
#[must_use]
pub fn snapshot_limitations() -> Vec<String> {
    let mut limitations = standard_limitations();
    limitations.push(
        "Snapshot bytes reflect current in-memory simulator live state (Bank03 diagnostic, Bank04 live, simulator globals); mutations are ephemeral and are not EEPROM persistence."
            .to_owned(),
    );
    limitations
}

/// Warnings attached to plan responses.
#[must_use]
pub fn plan_warnings() -> Vec<String> {
    vec![
        "Dry-run plan only: no A1 write frame is sent and no simulator state is modified while planning.".to_owned(),
        "Plan is bound to the current simulator session and state digest; it expires and is single-use after execution.".to_owned(),
        "Unknown/padding bytes outside the listed record diffs are preserved byte-for-byte; mutation policy evidence/risk is shown per record.".to_owned(),
    ]
}

/// Limitations attached to plan responses.
#[must_use]
pub fn plan_limitations() -> Vec<String> {
    let mut limitations = standard_limitations();
    limitations.push(
        "Plan covers only narrow typed PEQ band / routing lane / crossover frequency / time-alignment changes on one explicitly requested channel (or explicit restore diffs); arbitrary byte, record or address edits are rejected."
            .to_owned(),
    );
    limitations
}

/// Warnings attached to execution responses (`plan_kind` is `apply`/`restore`).
#[must_use]
pub fn execute_warnings(plan_kind: &str) -> Vec<String> {
    let kind = if plan_kind == "restore" {
        "restore"
    } else {
        "apply"
    };
    vec![
        format!(
            "Simulator {kind} mutates only in-memory live RAM; EEPROM persistence and DSP audio effect are not verified."
        ),
        "A backup snapshot was captured before the first write attempt; restoring it is a separate explicit operation.".to_owned(),
        "No blind retry or automatic rollback is performed after a fault; inspect truthful per-record ACK/readback/state accounting.".to_owned(),
    ]
}

/// Limitations attached to execution responses.
#[must_use]
pub fn execute_limitations() -> Vec<String> {
    let mut limitations = standard_limitations();
    limitations.push(
        "Execution is simulator-only and single-flight: on any fault it stops, reports partial/unknown state and leaves the backup snapshot for explicit restore."
            .to_owned(),
    );
    limitations
}

/// Warnings attached to verify responses.
#[must_use]
pub fn verify_warnings() -> Vec<String> {
    vec![
        "Verification performs read-only simulator readback only; it sends zero A1 write frames and mutates nothing.".to_owned(),
        "Readback matching simulator RAM is not EEPROM persistence, DSP audio effect or hardware validation.".to_owned(),
    ]
}

/// Limitations attached to verify responses.
#[must_use]
pub fn verify_limitations() -> Vec<String> {
    let mut limitations = standard_limitations();
    limitations.push(
        "Verification compares fresh simulator Bank04 bytes against the intended plan target or snapshot; it does not inspect EEPROM or audio output."
            .to_owned(),
    );
    limitations
}

/// Warnings attached to local preset library responses.
#[must_use]
pub fn preset_library_warnings() -> Vec<String> {
    vec![
        "Local preset library operation only: saving/loading/deleting/comparing presets does not write to the simulator or device.".to_owned(),
        "Preset records are immutable and versioned; each save creates a new file under the app-data presets directory and never overwrites an existing record.".to_owned(),
    ]
}

/// Limitations attached to local preset library responses.
#[must_use]
pub fn preset_library_limitations() -> Vec<String> {
    let mut limitations = standard_limitations();
    limitations.push(
        "Presets store simulator snapshot raw blocks plus decoded typed summaries in local app-data JSON files; they are not cloud-synced, not device EEPROM, and carry mode unknown."
            .to_owned(),
    );
    limitations
}

/// Warnings attached to compare responses.
#[must_use]
pub fn compare_warnings() -> Vec<String> {
    vec![
        "Compare is read-only: it captures current state through the read-only simulator session and performs zero writes.".to_owned(),
        "Unknown/opaque records and padding bytes are reported raw with UNKNOWN evidence and are never presented as writable controls.".to_owned(),
    ]
}

/// Limitations attached to compare responses.
#[must_use]
pub fn compare_limitations() -> Vec<String> {
    let mut limitations = standard_limitations();
    limitations.push(
        "Decoded field diffs use core codecs; numerical encodings remain INFERRED and unknown/padding bytes are reported verbatim without semantic claims."
            .to_owned(),
    );
    limitations
}

/// Warnings attached to diagnostics trace responses.
#[must_use]
pub fn diagnostics_trace_warnings() -> Vec<String> {
    vec![
        "Diagnostic trace is read-only: reading simulator log entries and operation history sends zero A1 frames and performs zero simulator mutations.".to_owned(),
        "Raw log entries and operation history are bounded to the most recent 200 entries; notes and summaries are sanitized and truncated.".to_owned(),
    ]
}

/// Limitations attached to diagnostics trace responses.
#[must_use]
pub fn diagnostics_trace_limitations() -> Vec<String> {
    let mut limitations = standard_limitations();
    limitations.push(
        "Trace covers only this in-memory simulator session's bounded protocol log and operation history; it is not hardware, EEPROM or audio validation.".to_owned(),
    );
    limitations
}

/// Warnings attached to diagnostics export responses.
#[must_use]
pub fn diagnostics_export_warnings() -> Vec<String> {
    vec![
        "Sanitized diagnostic bundle is generated in memory as a JSON string; no file was written to disk and no host path, username, credential or secret is included.".to_owned(),
        "Export is read-only: zero A1 frames are sent and no simulator state is mutated while exporting.".to_owned(),
        "Raw log entries and operation history inside the bundle are bounded to the most recent 200 entries; notes and summaries are sanitized and truncated.".to_owned(),
    ]
}

/// Limitations attached to diagnostics export responses.
#[must_use]
pub fn diagnostics_export_limitations() -> Vec<String> {
    let mut limitations = standard_limitations();
    limitations.push(
        "Exported bundle reflects only this simulator session's bounded log, history and summaries; it is not hardware, EEPROM or audio validation and must be reviewed for sensitive test data before sharing.".to_owned(),
    );
    limitations
}

/// Warnings attached to preset snapshot load responses.
#[must_use]
pub fn preset_load_snapshot_warnings() -> Vec<String> {
    vec![
        "Snapshot was loaded from a local preset file into this session's in-memory snapshot registry; zero A1 frames were sent and no simulator or device state was modified.".to_owned(),
        "The loaded snapshot is usable only by the existing dry-run restore plan (studio_plan_restore) followed by separate explicit restore confirmation; nothing is planned, applied or restored automatically.".to_owned(),
    ]
}

/// Limitations attached to preset snapshot load responses.
#[must_use]
pub fn preset_load_snapshot_limitations() -> Vec<String> {
    let mut limitations = standard_limitations();
    limitations.push(
        "Loaded snapshot comes from a local immutable preset JSON file (raw blocks re-verified by SHA-256) rather than a live device capture; identity/firmware metadata may mismatch the current simulator and makes restore plans unapproved."
            .to_owned(),
    );
    limitations
}
