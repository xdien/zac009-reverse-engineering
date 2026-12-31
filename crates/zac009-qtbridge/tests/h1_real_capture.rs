//! Offline tests for the formal H1 real-capture path: mock/recording
//! transports only — no `/dev/hidraw*`, no sysfs, no hardware.
//!
//! Covers: (a) complete 15-block export with deterministic
//! addresses/sizes/hashes and a zero-A1 audit, (b) an injected read
//! failure yielding explicit failed/not_attempted rows and partial
//! status, (c) the audit rejecting an attempted A1 frame fail-closed,
//! (d) no-device/multiple-device enumeration errors without opening
//! hidraw, and (e) the simulator H1 export remaining unchanged.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use zac009_protocol::{Frame, QUERY_KIND, WRITE_KIND};
use zac009_qtbridge::h1_audit::{AuditedTransport, OutboundAudit, classify_outgoing};
use zac009_qtbridge::h1_real::{enumerate_unique_with, run_capture_with};
use zac009_qtbridge::{BridgeState, connect_simulator_with, export01};
use zac009_simulator::{FaultKind, FaultParams, SimulatorDevice, SimulatorTransport, sha256_hex};
use zac009_transport::{DeviceIdentity, Transport, TransportError};
use zac009_usb::{ExpectedUsbConfig, HidBackend, HidDeviceInfo, HidError, HidIo, NoNativeBackend};

const BANK03_BYTES: &[u8] = include_bytes!("../src/export01-bank-03.bin");
const BANK04_BYTES: &[u8] = include_bytes!("../src/export01-bank-04.bin");

fn fixture_device() -> SimulatorDevice {
    SimulatorDevice::from_parts(
        BANK04_BYTES,
        BANK03_BYTES,
        &zac009_simulator::DEFAULT_GLOBALS,
    )
    .expect("embedded fixtures form a valid simulator device")
}

fn real_info() -> HidDeviceInfo {
    HidDeviceInfo::new(0x0483, 0x5750, 0, "/dev/hidraw3", 64)
}

/// Recording wrapper around the simulator transport (shared log so tests
/// can inspect what actually reached the "device").
#[derive(Clone)]
struct RecordingTransport {
    inner: Arc<Mutex<RecordingInner>>,
}

struct RecordingInner {
    transport: SimulatorTransport,
    sent: Vec<Vec<u8>>,
}

impl RecordingTransport {
    fn wrapping(device: SimulatorDevice) -> Self {
        Self {
            inner: Arc::new(Mutex::new(RecordingInner {
                transport: SimulatorTransport::new(device),
                sent: Vec::new(),
            })),
        }
    }

    fn sent(&self) -> Vec<Vec<u8>> {
        self.inner.lock().expect("lock").sent.clone()
    }
}

impl Transport for RecordingTransport {
    fn identity(&self) -> &DeviceIdentity {
        static IDENTITY: std::sync::OnceLock<DeviceIdentity> = std::sync::OnceLock::new();
        IDENTITY.get_or_init(|| DeviceIdentity {
            vendor_id: Some(zac009_simulator::SIMULATOR_VENDOR_ID),
            product_id: Some(zac009_simulator::SIMULATOR_PRODUCT_ID),
            serial: Some(zac009_simulator::SIMULATOR_SERIAL.to_owned()),
            firmware: Some(zac009_simulator::SIMULATOR_FIRMWARE.to_owned()),
        })
    }

    fn state(&self) -> zac009_transport::ConnectionState {
        self.inner.lock().expect("lock").transport.state()
    }

    fn send(&mut self, message: &[u8], timeout: Duration) -> Result<(), TransportError> {
        self.inner.lock().expect("lock").sent.push(message.to_vec());
        self.inner
            .lock()
            .expect("lock")
            .transport
            .send(message, timeout)
    }

    fn receive(&mut self, timeout: Duration) -> Result<Vec<u8>, TransportError> {
        self.inner.lock().expect("lock").transport.receive(timeout)
    }

    fn close(&mut self) -> Result<(), TransportError> {
        self.inner.lock().expect("lock").transport.close()
    }
}

/// Mock backend returning a fixed enumeration; `open` panics if called so
/// enumeration-only paths prove they never open a device.
struct MockBackend {
    devices: Vec<HidDeviceInfo>,
    open_calls: Arc<Mutex<u32>>,
}

impl HidBackend for MockBackend {
    type Io = MockIo;

    fn enumerate(&mut self) -> Result<Vec<HidDeviceInfo>, HidError> {
        Ok(self.devices.clone())
    }

    fn open(
        &mut self,
        info: &HidDeviceInfo,
        _config: &ExpectedUsbConfig,
    ) -> Result<Self::Io, HidError> {
        *self.open_calls.lock().expect("lock") += 1;
        Ok(MockIo { info: info.clone() })
    }
}

struct MockIo {
    info: HidDeviceInfo,
}

impl HidIo for MockIo {
    fn info(&self) -> &HidDeviceInfo {
        &self.info
    }

    fn state(&self) -> zac009_transport::ConnectionState {
        zac009_transport::ConnectionState::Ready
    }

    fn write_report(&mut self, _report: &[u8], _timeout: Duration) -> Result<(), HidError> {
        Ok(())
    }

    fn read_report(&mut self, _t: Duration) -> Result<Vec<u8>, HidError> {
        Err(HidError::Unsupported("mock io: no reports".to_owned()))
    }

    fn close(&mut self) -> Result<(), HidError> {
        Ok(())
    }
}

fn run_with_device(
    device: SimulatorDevice,
    audit: OutboundAudit,
) -> (zac009_qtbridge::h1_real::CaptureOutcome, RecordingTransport) {
    let mut slot: Option<RecordingTransport> = None;
    let outcome = run_capture_with(
        &real_info(),
        |_info| {
            let recorder = RecordingTransport::wrapping(device);
            slot = Some(recorder.clone());
            Ok(recorder)
        },
        audit,
    )
    .expect("capture runs");
    (outcome, slot.expect("factory ran"))
}

#[test]
fn complete_15_block_export_deterministic_with_zero_a1_audit() {
    let audit = OutboundAudit::new();
    let (outcome, recorder) = run_with_device(fixture_device(), audit.clone());

    assert!(outcome.passed(), "audit passed: {}", outcome.audit);
    assert_eq!(outcome.frames_write_a1, 0);
    assert_eq!(outcome.reports_refused, 0);
    // Session open (version) + bridge re-read (version) + version inside
    // the export sweep = at least 3 query frames; exactly 3 version
    // frames + 15 block frames when the sweep stops nowhere.
    assert_eq!(outcome.frames_query_a2, 18, "audit: {}", outcome.audit);

    let export = &outcome.export;
    assert_eq!(export["schema"], "zac009-h1-export-v1");
    assert_eq!(export["export_schema_version"], 1);
    assert_eq!(export["kind"], "read_only_h1_export");
    assert_eq!(export["status"], "complete");
    assert_eq!(export["complete"], true);
    assert_eq!(export["mode"], "real");
    assert_eq!(export["simulated"], false);
    assert_eq!(export["firmware"], "MLPH-EV1.03");
    assert_eq!(export["firmware_version_ascii"], "MLPH-EV1.03");
    assert_eq!(export["slot"], 0);
    assert_eq!(export["read_only"], true);
    assert_eq!(export["write_policy"], "read_only");
    assert_eq!(export["blocks_total"], 15);
    assert_eq!(export["blocks_ok"], 15);
    assert_eq!(export["evidence"]["ack_verified"], false);
    assert_eq!(export["evidence"]["ram_readback_verified"], true);
    assert_eq!(export["evidence"]["dsp_effect_verified"], false);
    assert_eq!(export["evidence"]["persisted_verified"], false);

    let blocks = export["blocks"].as_array().expect("blocks");
    assert_eq!(blocks.len(), 15);
    let specs = export01::verified_export_blocks();
    for (row, spec) in blocks.iter().zip(specs.iter()) {
        assert_eq!(row["status"], "ok");
        assert_eq!(row["bank"], spec.group.wire_byte());
        assert_eq!(row["index"], spec.index);
        assert_eq!(row["expected_size"], spec.size);
        assert_eq!(row["actual_size"], spec.size);
        assert_eq!(row["live_ram_address"], spec.live_ram_address);
        let hex = row["hex"].as_str().expect("hex present");
        assert_eq!(hex.len(), spec.size * 2);
        let decoded: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex byte"))
            .collect();
        assert_eq!(decoded.len(), spec.size);
        assert_eq!(row["sha256"].as_str(), Some(sha256_hex(&decoded).as_str()));
    }
    // Independently known anchors (export-01 manifest).
    assert_eq!(blocks[0]["live_ram_address"], 0x2000_0806);
    assert_eq!(blocks[5]["live_ram_address"], 0x2000_0DA6);
    assert_eq!(blocks[14]["live_ram_address"], 0x2000_180E);
    // Group-04 rows carry channel labels H1..H10.
    for (i, row) in blocks[5..].iter().enumerate() {
        assert_eq!(row["channel"], format!("H{}", i + 1));
    }
    assert_eq!(export["channels"].as_array().expect("channels").len(), 10);

    // The audit document proves zero A1 and matches the recording.
    assert_eq!(outcome.audit["schema"], "zac009-h1-outbound-audit-v1");
    assert_eq!(outcome.audit["zero_a1_asserted"], true);
    assert_eq!(outcome.audit["audit_passed"], true);
    assert_eq!(audit.to_json("real", "t", None)["zero_a1_asserted"], true);
    for report in recorder.sent() {
        assert_eq!(
            classify_outgoing(&report),
            zac009_qtbridge::h1_audit::FrameKindClass::Query,
            "only A2 reached the device"
        );
    }
}

#[test]
fn injected_read_failure_yields_explicit_partial_rows() {
    // Fail the 8th read-targeted frame (skip counts prior matching reads):
    // version reads are reads too, so skip=7 fails the second block read
    // of the sweep deterministically regardless: open(1) + re-read(2) +
    // sweep version(3) + block0(4) + block1(5)... we instead arm a fault
    // that skips exactly the version reads by counting reads: choose
    // skip=6 so the fault lands on the 7th read = group03 block index 3.
    let mut device = fixture_device();
    device.inject_fault(FaultKind::Nack, FaultParams::default().with_skip(6));
    let audit = OutboundAudit::new();
    let (outcome, _recorder) = run_with_device(device, audit);

    let export = &outcome.export;
    assert_eq!(export["complete"], false);
    assert_ne!(export["status"], "complete");
    let blocks = export["blocks"].as_array().expect("blocks");
    assert_eq!(blocks.len(), 15);
    let ok = blocks.iter().filter(|b| b["status"] == "ok").count();
    let failed = blocks.iter().filter(|b| b["status"] == "failed").count();
    let not_attempted = blocks
        .iter()
        .filter(|b| b["status"] == "not_attempted")
        .count();
    assert_eq!(ok + failed + not_attempted, 15);
    assert_eq!(failed, 1, "exactly one failed row: {blocks:?}");
    assert!(ok >= 1, "sweep read some blocks before failing");
    assert!(
        not_attempted >= 1,
        "remaining blocks explicit not_attempted"
    );
    // Ordering invariant: ok*, failed, not_attempted*.
    let mut phase = 0_u8;
    for row in blocks {
        match row["status"].as_str().expect("status") {
            "ok" => assert_eq!(phase, 0, "ok after failure"),
            "failed" => {
                assert!(phase < 2);
                phase = 1;
                assert!(row["hex"].is_null(), "failed row has no hex");
                assert!(row["sha256"].is_null(), "failed row has no sha");
                assert!(row["error"].as_str().is_some_and(|s| !s.is_empty()));
            }
            "not_attempted" => {
                phase = 2;
                assert!(row["hex"].is_null());
                assert!(row["sha256"].is_null());
            }
            other => panic!("unexpected status {other}"),
        }
    }
    assert_eq!(
        export["status"],
        if ok == 0 { "invalid" } else { "partial" }
    );
    // Audit itself is clean: the failure was a device-side NACK, and no
    // non-A2 frame was ever attempted.
    assert_eq!(outcome.frames_write_a1, 0);
    assert_eq!(outcome.reports_refused, 0);
    assert!(outcome.passed());
}

#[test]
fn audit_rejects_attempted_a1_frame_before_forwarding() {
    // Build a real A1 frame through the protocol crate and push it
    // through the audited wrapper over a recording transport.
    let recorder = RecordingTransport::wrapping(fixture_device());
    let probe = recorder.clone();
    let audit = OutboundAudit::new();
    let mut audited = AuditedTransport::with_audit(recorder, audit.clone());

    let write_frame = Frame {
        kind: WRITE_KIND,
        address: 1,
        slot: 0,
        group: zac009_protocol::BANK4_GROUP,
        index: 0,
        selector: 0x21,
        echo: [0, 0],
        payload: vec![0u8; 8],
    };
    let reports = write_frame.encode_reports().expect("encodes");
    let result = audited.send(&reports[0], Duration::from_secs(1));
    assert!(result.is_err(), "A1 frame refused: {result:?}");
    let err = result.expect_err("refused");
    assert!(
        err.to_string().contains("A1") || err.to_string().contains("audit"),
        "error names the refusal: {err}"
    );
    assert!(
        probe.sent().is_empty(),
        "refused frame never reached the inner transport"
    );

    let doc = audit.to_json("real", "test", Some("MLPH-EV1.03"));
    assert_eq!(doc["counts"]["frames_write_a1"], 1);
    assert_eq!(doc["counts"]["reports_refused"], 1);
    assert_eq!(doc["zero_a1_asserted"], false);
    assert_eq!(doc["audit_passed"], false);
    assert!(!audit.zero_non_query());
}

#[test]
fn audit_allows_a2_and_records_frame_counts() {
    let recorder = RecordingTransport::wrapping(fixture_device());
    let audit = OutboundAudit::new();
    let mut audited = AuditedTransport::with_audit(recorder, audit.clone());
    let query = Frame {
        kind: QUERY_KIND,
        address: 1,
        slot: 0,
        group: 9,
        index: 4,
        selector: 0,
        echo: [0, 0],
        payload: Vec::new(),
    };
    let reports = query.encode_reports().expect("encodes");
    audited
        .send(&reports[0], Duration::from_secs(1))
        .expect("A2 forwarded");
    let doc = audit.to_json("real", "test", None);
    assert_eq!(doc["counts"]["frames_query_a2"], 1);
    assert_eq!(doc["counts"]["frames_write_a1"], 0);
    assert_eq!(doc["audit_passed"], true);
}

#[test]
fn no_device_and_multiple_devices_fail_without_opening() {
    let config = ExpectedUsbConfig::default();

    // No matching device (empty enumeration).
    let open_calls = Arc::new(Mutex::new(0_u32));
    let mut empty = MockBackend {
        devices: Vec::new(),
        open_calls: Arc::clone(&open_calls),
    };
    let err = enumerate_unique_with(&mut empty, &config).expect_err("no device");
    assert!(matches!(err, HidError::NoMatchingDevice), "{err:?}");
    assert_eq!(*open_calls.lock().expect("lock"), 0, "nothing opened");

    // Wrong VID/PID only: filtered out, still no device.
    let mut wrong = MockBackend {
        devices: vec![HidDeviceInfo::new(0x1234, 0x5678, 0, "/dev/hidraw0", 64)],
        open_calls: Arc::clone(&open_calls),
    };
    let err = enumerate_unique_with(&mut wrong, &config).expect_err("wrong identity filtered");
    assert!(matches!(err, HidError::NoMatchingDevice), "{err:?}");
    assert_eq!(*open_calls.lock().expect("lock"), 0);

    // Two matching devices: ambiguous, never auto-chosen, never opened.
    let mut two = MockBackend {
        devices: vec![
            real_info(),
            HidDeviceInfo::new(0x0483, 0x5750, 0, "/dev/hidraw4", 64),
        ],
        open_calls: Arc::clone(&open_calls),
    };
    let err = enumerate_unique_with(&mut two, &config).expect_err("ambiguous");
    assert!(
        matches!(err, HidError::MultipleMatchingDevices { count: 2 }),
        "{err:?}"
    );
    assert_eq!(*open_calls.lock().expect("lock"), 0, "nothing opened");

    // Exactly one matching device: selected, still not opened by enumeration.
    let mut one = MockBackend {
        devices: vec![real_info()],
        open_calls: Arc::clone(&open_calls),
    };
    let info = enumerate_unique_with(&mut one, &config).expect("unique device");
    assert_eq!(info.path, "/dev/hidraw3");
    assert_eq!(
        *open_calls.lock().expect("lock"),
        0,
        "enumeration never opens"
    );

    // The offline placeholder backend fails closed with Unsupported.
    let mut stub = NoNativeBackend::new();
    let err = enumerate_unique_with(&mut stub, &config).expect_err("stub unsupported");
    assert!(matches!(err, HidError::Unsupported(_)), "{err:?}");
}

#[test]
fn simulator_h1_export_unchanged_by_real_capture_path() {
    let mut state = BridgeState::new();
    let snapshot = connect_simulator_with(&mut state, SimulatorTransport::new);
    assert_eq!(snapshot["connection"]["state"], "ready");
    let document = state.export_h1_json();
    assert_eq!(document["schema"], "zac009-h1-export-v1");
    assert_eq!(document["mode"], "simulator");
    assert_eq!(document["simulated"], true);
    assert_eq!(document["status"], "complete");
    assert_eq!(document["complete"], true);
    assert_eq!(document["blocks_total"], 15);
    assert_eq!(document["blocks_ok"], 15);
    // Deterministic against the tracked fixtures: same hashes every run.
    let again_state = BridgeState::new();
    let mut again = again_state;
    connect_simulator_with(&mut again, SimulatorTransport::new);
    let again_doc = again.export_h1_json();
    let hashes = |d: &Value| -> Vec<Value> {
        d["blocks"]
            .as_array()
            .expect("blocks")
            .iter()
            .map(|b| b["sha256"].clone())
            .collect()
    };
    assert_eq!(hashes(&document), hashes(&again_doc));
}
