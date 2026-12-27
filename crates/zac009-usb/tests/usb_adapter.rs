use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use common::{MOCK_PATH, MockBackend, MockShared, report, valid_device};

type ErrorCheck = fn(&HidError) -> bool;
use zac009_transport::{ConnectionState, DeviceIdentity, Transport, TransportError};
use zac009_usb::{
    ExpectedUsbConfig, HidBackend, HidDeviceInfo, HidError, HidTransport, IS_SIMULATED,
    NATIVE_BACKEND_NOTE, NoNativeBackend, ReportIdMode, TRANSPORT_KIND, TransportKind,
    UnsupportedBackend, enumerate_matching,
};

mod common;

fn open_valid() -> (HidTransport<MockBackend>, Rc<RefCell<MockShared>>) {
    let device = valid_device();
    let (backend, shared) = MockBackend::new(vec![device.clone()]);
    let transport = HidTransport::open(backend, device, ExpectedUsbConfig::default())
        .expect("mock open succeeds");
    (transport, shared)
}

#[test]
fn defaults_report_id_and_config_validation() {
    let config = ExpectedUsbConfig::default();
    assert_eq!(config, ExpectedUsbConfig::new());
    assert_eq!(config.vendor_id, 0x0483);
    assert_eq!(config.product_id, 0x5750);
    assert_eq!(config.interface_number, Some(0));
    assert_eq!(config.report_size, 64);
    assert_eq!(config.report_id, ReportIdMode::None);
    assert_eq!(ReportIdMode::default(), ReportIdMode::None);
    assert!(config.report_id.is_none());
    assert_eq!(config.report_id.id(), None);
    assert!(config.report_id.label().contains("unverified"));
    assert!(config.validate().is_ok());

    let explicit = config.clone().with_report_id(0x05);
    assert_eq!(explicit.report_id, ReportIdMode::Explicit(0x05));
    assert_eq!(explicit.report_id.id(), Some(0x05));
    assert!(explicit.report_id.label().contains("H1"));
    assert!(explicit.validate().is_ok());
    assert!(config.clone().without_report_id().report_id.is_none());
    assert_eq!(
        config.clone().without_interface_filter().interface_number,
        None
    );

    assert!(matches!(
        config.clone().with_report_id(0).validate(),
        Err(HidError::InvalidConfiguration(message)) if message.contains("report ID 0")
    ));
    assert!(matches!(
        config.clone().with_report_size(65).validate(),
        Err(HidError::InvalidConfiguration(message)) if message.contains("64")
    ));
}

#[test]
fn structured_error_mapping_to_transport_error() {
    assert_eq!(
        HidError::Timeout.to_transport_error(),
        TransportError::Timeout
    );
    assert_eq!(
        HidError::Disconnected.to_transport_error(),
        TransportError::Disconnected
    );
    assert_eq!(
        HidError::Closed.to_transport_error(),
        TransportError::Disconnected
    );
    assert_eq!(
        HidError::Unsupported("note".to_owned()).to_transport_error(),
        TransportError::Unsupported("note".to_owned())
    );
    assert_eq!(
        HidError::Protocol("bad frame".to_owned()).to_transport_error(),
        TransportError::Protocol("bad frame".to_owned())
    );
    assert_eq!(
        HidError::ReportSize {
            expected: 64,
            actual: 63,
        }
        .to_transport_error(),
        TransportError::Protocol("expected one 64-byte HID report, got 63 bytes".to_owned())
    );
    assert!(matches!(
        HidError::UnexpectedVendorId {
            expected: 0x0483,
            actual: 0x1234,
        }
        .to_transport_error(),
        TransportError::Protocol(message) if message.contains("0x1234")
    ));
    assert!(matches!(
        HidError::AccessDenied {
            path: "opaque".to_owned(),
        }
        .to_transport_error(),
        TransportError::Io(message) if message.contains("access denied")
    ));
}

#[test]
fn enumeration_filters_and_never_opens_or_writes() {
    let mut vendor_mismatch = valid_device();
    vendor_mismatch.vendor_id = 0x1234;
    let mut product_mismatch = valid_device();
    product_mismatch.product_id = 0x9999;
    let mut interface_one = valid_device();
    interface_one.interface_number = 1;
    let mut interface_unknown = valid_device();
    interface_unknown.interface_number = -1;
    let mut size_mismatch = valid_device();
    size_mismatch.report_size = 65;
    let valid = valid_device();

    let devices = vec![
        vendor_mismatch,
        product_mismatch,
        interface_one,
        interface_unknown,
        size_mismatch,
        valid.clone(),
    ];
    let config = ExpectedUsbConfig::default();
    let (mut backend, shared) = MockBackend::new(devices);

    let matched = enumerate_matching(&mut backend, &config).expect("enumeration succeeds");
    assert_eq!(matched, vec![valid.clone()]);
    {
        let shared = shared.borrow();
        assert_eq!(shared.enumerate_calls, 1);
        assert_eq!(shared.open_calls, 0);
        assert_eq!(shared.read_calls, 0);
        assert_eq!(shared.close_calls, 0);
        assert_eq!(shared.writes.len(), 0);
    }

    let matched_again =
        HidTransport::<MockBackend>::enumerate_matching(&mut backend, &config).expect("second");
    assert_eq!(matched_again, vec![valid]);
    assert_eq!(shared.borrow().enumerate_calls, 2);

    let invalid = config.with_report_size(63);
    assert!(matches!(
        enumerate_matching(&mut backend, &invalid),
        Err(HidError::InvalidConfiguration(_))
    ));
    assert_eq!(shared.borrow().enumerate_calls, 2);
}

#[test]
fn unopened_construction_performs_zero_io() {
    let (backend, shared) = MockBackend::new(vec![valid_device()]);
    let mut transport = HidTransport::unopened(backend, ExpectedUsbConfig::default());
    {
        let shared = shared.borrow();
        assert_eq!(shared.enumerate_calls, 0);
        assert_eq!(shared.open_calls, 0);
        assert_eq!(shared.read_calls, 0);
        assert_eq!(shared.close_calls, 0);
        assert_eq!(shared.writes.len(), 0);
    }
    assert_eq!(transport.state(), ConnectionState::Disconnected);
    assert_eq!(transport.identity(), &DeviceIdentity::unknown());
    assert_eq!(transport.device_info(), None);
    assert!(!transport.is_closed());
    assert!(!transport.is_write_faulted());
    let simulated = transport.is_simulated();
    assert!(!simulated);
    assert_eq!(IS_SIMULATED, simulated);
    assert_eq!(transport.transport_kind(), TransportKind::UsbHid);
    assert_eq!(transport.transport_kind(), TRANSPORT_KIND);
    assert_eq!(transport.transport_kind().label(), "usb-hid");
    assert!(!transport.transport_kind().is_simulated());

    assert_eq!(
        transport.send(&report(0), Duration::from_millis(10)),
        Err(TransportError::Disconnected)
    );
    assert_eq!(
        transport.receive(Duration::from_millis(10)),
        Err(TransportError::Disconnected)
    );
    assert!(transport.close().is_ok());
    assert!(transport.is_closed());
    {
        let shared = shared.borrow();
        assert_eq!(shared.open_calls, 0);
        assert_eq!(shared.read_calls, 0);
        assert_eq!(shared.close_calls, 0);
        assert_eq!(shared.writes.len(), 0);
    }
}

#[test]
fn wrong_identity_interface_or_report_size_rejected_before_open() {
    let config = ExpectedUsbConfig::default();
    let cases: Vec<(HidDeviceInfo, ErrorCheck)> = vec![
        (
            HidDeviceInfo::new(0x1234, 0x5750, 0, MOCK_PATH, 64),
            |error| matches!(error, HidError::UnexpectedVendorId { .. }),
        ),
        (
            HidDeviceInfo::new(0x0483, 0x9999, 0, MOCK_PATH, 64),
            |error| matches!(error, HidError::UnexpectedProductId { .. }),
        ),
        (
            HidDeviceInfo::new(0x0483, 0x5750, 1, MOCK_PATH, 64),
            |error| {
                matches!(
                    error,
                    HidError::UnexpectedInterface {
                        expected: 0,
                        actual: 1
                    }
                )
            },
        ),
        (
            HidDeviceInfo::new(0x0483, 0x5750, -1, MOCK_PATH, 64),
            |error| {
                matches!(
                    error,
                    HidError::UnexpectedInterface {
                        expected: 0,
                        actual: -1
                    }
                )
            },
        ),
        (
            HidDeviceInfo::new(0x0483, 0x5750, 0, MOCK_PATH, 65),
            |error| {
                matches!(
                    error,
                    HidError::UnexpectedReportSize {
                        expected: 64,
                        actual: 65
                    }
                )
            },
        ),
    ];
    for (info, check) in cases {
        let (backend, shared) = MockBackend::new(vec![info.clone()]);
        let error = HidTransport::open(backend, info, config.clone()).expect_err("rejected");
        assert!(check(&error), "unexpected error: {error:?}");
        let shared = shared.borrow();
        assert_eq!(shared.open_calls, 0);
        assert_eq!(shared.enumerate_calls, 0);
        assert_eq!(shared.read_calls, 0);
        assert_eq!(shared.close_calls, 0);
        assert_eq!(shared.writes.len(), 0);
    }

    let (backend, shared) = MockBackend::new(vec![valid_device()]);
    let error = HidTransport::open(backend, valid_device(), config.clone().with_report_size(32))
        .expect_err("invalid config rejected");
    assert!(matches!(error, HidError::InvalidConfiguration(_)));
    assert_eq!(shared.borrow().open_calls, 0);

    let (backend, shared) = MockBackend::new(vec![valid_device()]);
    let error = HidTransport::open(backend, valid_device(), config.clone().with_report_id(0))
        .expect_err("explicit report ID 0 rejected");
    assert!(matches!(error, HidError::InvalidConfiguration(_)));
    assert_eq!(shared.borrow().open_calls, 0);

    let (backend, shared) = MockBackend::new(vec![valid_device()]);
    let error = HidTransport::unopened(backend, config)
        .open_selected(&HidDeviceInfo::new(0x0483, 0x5750, 0, MOCK_PATH, 63))
        .expect_err("wrong report size rejected");
    assert!(matches!(
        error,
        HidError::UnexpectedReportSize {
            expected: 64,
            actual: 63
        }
    ));
    assert_eq!(shared.borrow().open_calls, 0);
}

#[test]
fn open_propagates_structured_errors_without_writes() {
    let (mut backend, shared) = MockBackend::new(vec![valid_device()]);
    shared.borrow_mut().enumerate_error = Some(HidError::EnumerateFailed("bus unavailable".into()));
    let error = enumerate_matching(&mut backend, &ExpectedUsbConfig::default())
        .expect_err("enumerate error propagated");
    assert_eq!(error, HidError::EnumerateFailed("bus unavailable".into()));
    assert_eq!(shared.borrow().enumerate_calls, 1);
    assert_eq!(shared.borrow().open_calls, 0);

    let (backend, shared) = MockBackend::new(vec![valid_device()]);
    shared.borrow_mut().open_error = Some(HidError::AccessDenied {
        path: MOCK_PATH.into(),
    });
    let error = HidTransport::open(backend, valid_device(), ExpectedUsbConfig::default())
        .expect_err("open error propagated");
    assert!(matches!(&error, HidError::AccessDenied { path } if path == MOCK_PATH));
    assert!(error.to_string().contains("phase-2-usb-adapter.md"));
    let shared = shared.borrow();
    assert_eq!(shared.open_calls, 1);
    assert_eq!(shared.read_calls, 0);
    assert_eq!(shared.close_calls, 0);
    assert_eq!(shared.writes.len(), 0);
}

#[test]
fn open_rejects_io_whose_reported_identity_differs() {
    let (backend, shared) = MockBackend::new(vec![valid_device()]);
    let mut wrong = valid_device();
    wrong.product_id = 0x9999;
    shared.borrow_mut().io_info_override = Some(wrong);
    let error = HidTransport::open(backend, valid_device(), ExpectedUsbConfig::default())
        .expect_err("io identity mismatch rejected");
    assert_eq!(
        error,
        HidError::UnexpectedProductId {
            expected: 0x5750,
            actual: 0x9999,
        }
    );
    let shared = shared.borrow();
    assert_eq!(shared.open_calls, 1);
    assert_eq!(shared.close_calls, 1);
    assert_eq!(shared.read_calls, 0);
    assert_eq!(shared.writes.len(), 0);
}

#[test]
fn open_matching_requires_exactly_one_device() {
    let mut other_vid = valid_device();
    other_vid.vendor_id = 0x2222;
    let (backend, shared) = MockBackend::new(vec![other_vid.clone()]);
    let error =
        HidTransport::open_matching(backend, ExpectedUsbConfig::default()).expect_err("no match");
    assert_eq!(error, HidError::NoMatchingDevice);
    assert_eq!(shared.borrow().enumerate_calls, 1);
    assert_eq!(shared.borrow().open_calls, 0);
    assert_eq!(shared.borrow().writes.len(), 0);

    let mut second = valid_device();
    second.path = "mock-hid://zac009/1".into();
    let (backend, shared) = MockBackend::new(vec![valid_device(), second]);
    let error = HidTransport::open_matching(backend, ExpectedUsbConfig::default())
        .expect_err("multiple matches");
    assert_eq!(error, HidError::MultipleMatchingDevices { count: 2 });
    assert_eq!(shared.borrow().enumerate_calls, 1);
    assert_eq!(shared.borrow().open_calls, 0);
    assert_eq!(shared.borrow().writes.len(), 0);

    let (backend, shared) = MockBackend::new(vec![valid_device(), other_vid]);
    let config = ExpectedUsbConfig::default();
    let transport = HidTransport::open_matching(backend, config.clone()).expect("unique match");
    assert_eq!(transport.state(), ConnectionState::Ready);
    assert_eq!(transport.identity().vendor_id, Some(0x0483));
    assert_eq!(transport.identity().product_id, Some(0x5750));
    assert_eq!(
        transport.identity().serial.as_deref(),
        Some("MOCK-SERIAL-0001")
    );
    assert_eq!(transport.identity().firmware, None);
    let shared = shared.borrow();
    assert_eq!(shared.enumerate_calls, 1);
    assert_eq!(shared.open_calls, 1);
    assert_eq!(shared.last_opened_info.as_ref(), Some(&valid_device()));
    assert_eq!(shared.last_opened_config.as_ref(), Some(&config));
    assert_eq!(shared.read_calls, 0);
    assert_eq!(shared.close_calls, 0);
    assert_eq!(shared.writes.len(), 0);
}

#[test]
fn open_selected_maps_identity_and_firmware() {
    let (backend, shared) = MockBackend::new(vec![valid_device()]);
    let mut transport = HidTransport::unopened(backend, ExpectedUsbConfig::default());
    transport
        .open_selected(&valid_device())
        .expect("open selected");

    assert_eq!(transport.state(), ConnectionState::Ready);
    assert_eq!(transport.device_info(), Some(&valid_device()));
    assert_eq!(
        transport.identity(),
        &DeviceIdentity {
            vendor_id: Some(0x0483),
            product_id: Some(0x5750),
            serial: Some("MOCK-SERIAL-0001".to_owned()),
            firmware: None,
        }
    );
    assert!(!transport.is_simulated());
    {
        let shared = shared.borrow();
        assert_eq!(shared.enumerate_calls, 0);
        assert_eq!(shared.open_calls, 1);
        assert_eq!(shared.read_calls, 0);
        assert_eq!(shared.close_calls, 0);
        assert_eq!(shared.writes.len(), 0);
    }

    transport.record_firmware_version("MLPH-EV1.03");
    assert_eq!(
        transport.identity().firmware.as_deref(),
        Some("MLPH-EV1.03")
    );

    let error = transport
        .open_selected(&valid_device())
        .expect_err("second open rejected");
    assert!(matches!(error, HidError::InvalidConfiguration(_)));
    assert_eq!(shared.borrow().open_calls, 1);
}

#[test]
fn identity_mapping_without_serial_or_usage_page() {
    let device = HidDeviceInfo::new(0x0483, 0x5750, 0, MOCK_PATH, 64);
    let (backend, _shared) = MockBackend::new(vec![device.clone()]);
    let transport = HidTransport::open(backend, device.clone(), ExpectedUsbConfig::default())
        .expect("open without optional metadata");
    assert_eq!(
        transport.identity(),
        &DeviceIdentity {
            vendor_id: Some(0x0483),
            product_id: Some(0x5750),
            serial: None,
            firmware: None,
        }
    );
    assert_eq!(transport.device_info(), Some(&device));
    assert_eq!(transport.device_info().expect("info").usage_page, None);
}

#[test]
fn send_writes_exactly_one_64_byte_report_once() {
    let (mut transport, shared) = open_valid();
    let payload = report(0x11);
    let timeout = Duration::from_millis(250);
    transport.send(&payload, timeout).expect("send");

    {
        let shared = shared.borrow();
        assert_eq!(shared.writes, vec![payload.clone()]);
        assert_eq!(shared.write_timeouts, vec![timeout]);
        assert_eq!(shared.read_calls, 0);
        assert_eq!(shared.close_calls, 0);
    }
    assert_eq!(transport.state(), ConnectionState::Ready);

    for length in [0_usize, 1, 63, 65, 128] {
        let bad = vec![0_u8; length];
        let error = transport
            .send(&bad, Duration::from_millis(5))
            .expect_err("wrong report size rejected");
        assert!(
            matches!(error, TransportError::Protocol(ref message) if message.contains("64-byte")),
            "unexpected error for length {length}: {error:?}"
        );
    }
    assert_eq!(shared.borrow().writes.len(), 1);

    let second = report(0x55);
    transport
        .send(&second, Duration::from_millis(10))
        .expect("send");
    assert_eq!(shared.borrow().writes, vec![payload, second]);
}

#[test]
fn send_timeout_is_not_retried_and_latches_write_fault() {
    let (mut transport, shared) = open_valid();
    shared
        .borrow_mut()
        .write_results
        .push_back(Err(HidError::Timeout));
    let error = transport
        .send(&report(0x01), Duration::from_millis(20))
        .expect_err("timeout");
    assert_eq!(error, TransportError::Timeout);
    assert_eq!(shared.borrow().writes.len(), 1);
    assert_eq!(
        shared.borrow().write_timeouts,
        vec![Duration::from_millis(20)]
    );
    assert!(transport.is_write_faulted());
    assert_eq!(transport.state(), ConnectionState::Disconnected);

    let error = transport
        .send(&report(0x02), Duration::from_millis(20))
        .expect_err("latched after timeout");
    assert!(
        matches!(error, TransportError::Io(ref message) if message.contains("close and reopen")),
        "unexpected second-send error: {error:?}"
    );
    assert_eq!(shared.borrow().writes.len(), 1);
    let error = transport
        .receive(Duration::from_millis(20))
        .expect_err("receive rejected after write fault");
    assert!(matches!(error, TransportError::Io(_)));
    assert_eq!(shared.borrow().read_calls, 0);

    transport.close().expect("close after fault");
    assert!(transport.is_closed());
    assert_eq!(shared.borrow().close_calls, 1);
    assert_eq!(transport.state(), ConnectionState::Disconnected);
}

#[test]
fn send_io_error_latches_write_fault() {
    let (mut transport, shared) = open_valid();
    shared
        .borrow_mut()
        .write_results
        .push_back(Err(HidError::Io("usb stall".into())));
    let error = transport
        .send(&report(0x03), Duration::from_millis(15))
        .expect_err("io error");
    assert!(matches!(error, TransportError::Io(ref message) if message.contains("usb stall")));
    assert!(transport.is_write_faulted());
    assert_eq!(shared.borrow().writes.len(), 1);

    let error = transport
        .send(&report(0x04), Duration::from_millis(15))
        .expect_err("latched");
    assert!(matches!(error, TransportError::Io(_)));
    assert_eq!(shared.borrow().writes.len(), 1);
}

#[test]
fn send_disconnect_and_closed_map_and_latch() {
    for backend_error in [HidError::Disconnected, HidError::Closed] {
        let (mut transport, shared) = open_valid();
        shared
            .borrow_mut()
            .write_results
            .push_back(Err(backend_error));
        let error = transport
            .send(&report(0x07), Duration::from_millis(10))
            .expect_err("disconnect");
        assert_eq!(error, TransportError::Disconnected);
        assert_eq!(shared.borrow().writes.len(), 1);
        assert_eq!(transport.state(), ConnectionState::Disconnected);

        let error = transport
            .send(&report(0x08), Duration::from_millis(10))
            .expect_err("rejected after disconnect");
        assert_eq!(error, TransportError::Disconnected);
        assert_eq!(shared.borrow().writes.len(), 1);
        transport.close().expect("close");
        assert_eq!(shared.borrow().close_calls, 1);
    }
}

#[test]
fn receive_returns_report_and_maps_timeout_without_retry() {
    let (mut transport, shared) = open_valid();
    let expected = report(0x22);
    {
        let mut shared = shared.borrow_mut();
        shared.read_results.push_back(Ok(expected.clone()));
        shared.read_results.push_back(Err(HidError::Timeout));
        shared.read_results.push_back(Ok(report(0x33)));
    }

    let received = transport
        .receive(Duration::from_millis(100))
        .expect("report");
    assert_eq!(received, expected);
    assert_eq!(shared.borrow().read_calls, 1);
    assert_eq!(
        shared.borrow().read_timeouts,
        vec![Duration::from_millis(100)]
    );

    let error = transport
        .receive(Duration::from_millis(150))
        .expect_err("timeout");
    assert_eq!(error, TransportError::Timeout);
    assert_eq!(shared.borrow().read_calls, 2);
    assert_eq!(transport.state(), ConnectionState::Ready);

    // A single timeout is reported once per call; nothing was retried inside
    // the adapter. The session layer latches its own fault state.
    let received = transport
        .receive(Duration::from_millis(5))
        .expect("next report");
    assert_eq!(received, report(0x33));
    assert_eq!(shared.borrow().read_calls, 3);
    assert_eq!(shared.borrow().writes.len(), 0);
}

#[test]
fn receive_maps_structured_disconnect_closed_report_size_and_protocol_errors() {
    // Backend disconnects.
    let (mut transport, shared) = open_valid();
    shared
        .borrow_mut()
        .read_results
        .push_back(Err(HidError::Disconnected));
    assert_eq!(
        transport.receive(Duration::from_millis(10)),
        Err(TransportError::Disconnected)
    );
    assert_eq!(transport.state(), ConnectionState::Disconnected);
    assert_eq!(
        transport.receive(Duration::from_millis(10)),
        Err(TransportError::Disconnected)
    );
    assert_eq!(shared.borrow().read_calls, 1);

    // Backend reports closed handle -> translates to Disconnected.
    let (mut transport, shared) = open_valid();
    shared
        .borrow_mut()
        .read_results
        .push_back(Err(HidError::Closed));
    assert_eq!(
        transport.receive(Duration::from_millis(10)),
        Err(TransportError::Disconnected)
    );
    assert_eq!(shared.borrow().read_calls, 1);
    assert_eq!(transport.state(), ConnectionState::Disconnected);

    // Backend reports wrong report size.
    let (mut transport, shared) = open_valid();
    shared
        .borrow_mut()
        .read_results
        .push_back(Err(HidError::ReportSize {
            expected: 64,
            actual: 63,
        }));
    let error = transport
        .receive(Duration::from_millis(10))
        .expect_err("size");
    assert!(
        matches!(error, TransportError::Protocol(ref message) if message.contains("64") && message.contains("63")),
        "unexpected size error: {error:?}"
    );
    assert_eq!(shared.borrow().read_calls, 1);

    // Backend returns a vector of the wrong length despite Ok.
    for length in [0_usize, 63, 65] {
        let (mut transport, shared) = open_valid();
        shared
            .borrow_mut()
            .read_results
            .push_back(Ok(vec![0_u8; length]));
        let error = transport
            .receive(Duration::from_millis(10))
            .expect_err("size");
        assert!(
            matches!(error, TransportError::Protocol(ref message) if message.contains("64-byte") && message.contains(&length.to_string())),
            "unexpected error for length {length}: {error:?}"
        );
        assert_eq!(shared.borrow().read_calls, 1);
    }

    // Backend protocol error.
    let (mut transport, shared) = open_valid();
    shared
        .borrow_mut()
        .read_results
        .push_back(Err(HidError::Protocol("bad framing".into())));
    let error = transport
        .receive(Duration::from_millis(10))
        .expect_err("protocol");
    assert!(matches!(error, TransportError::Protocol(ref message) if message == "bad framing"));
    assert_eq!(shared.borrow().read_calls, 1);

    // Backend I/O error.
    let (mut transport, shared) = open_valid();
    shared
        .borrow_mut()
        .read_results
        .push_back(Err(HidError::Io("usb stall".into())));
    let error = transport
        .receive(Duration::from_millis(10))
        .expect_err("io");
    assert!(matches!(error, TransportError::Io(ref message) if message.contains("usb stall")));
    assert_eq!(shared.borrow().read_calls, 1);
}

#[test]
fn close_releases_once_is_idempotent_and_blocks_io() {
    let (mut transport, shared) = open_valid();
    transport
        .send(&report(0x01), Duration::from_millis(5))
        .expect("send");
    transport.close().expect("close");
    assert!(transport.is_closed());
    assert_eq!(transport.state(), ConnectionState::Disconnected);
    assert_eq!(transport.device_info(), None);
    assert_eq!(shared.borrow().close_calls, 1);

    let writes = shared.borrow().writes.len();
    assert_eq!(
        transport.send(&report(0x02), Duration::from_millis(5)),
        Err(TransportError::Disconnected)
    );
    assert_eq!(
        transport.receive(Duration::from_millis(5)),
        Err(TransportError::Disconnected)
    );
    assert_eq!(shared.borrow().writes.len(), writes);
    assert_eq!(shared.borrow().read_calls, 0);

    transport.close().expect("second close is a no-op");
    assert_eq!(shared.borrow().close_calls, 1);

    let error = transport
        .open_selected(&valid_device())
        .expect_err("closed adapter cannot reopen");
    assert_eq!(error, HidError::Closed);
    assert_eq!(shared.borrow().open_calls, 1);

    // Close error is still propagated, but the transport remains closed and
    // the handle is attempted only once.
    let (mut transport, shared) = open_valid();
    shared.borrow_mut().close_error = Some(HidError::Io("release failed".into()));
    let error = transport.close().expect_err("close error");
    assert!(matches!(error, TransportError::Io(ref message) if message.contains("release failed")));
    assert!(transport.is_closed());
    assert_eq!(transport.state(), ConnectionState::Disconnected);
    assert_eq!(shared.borrow().close_calls, 1);
    assert!(transport.close().is_ok());
    assert_eq!(shared.borrow().close_calls, 1);
}

#[test]
fn no_native_backend_returns_structured_unsupported() {
    let mut backend = NoNativeBackend::new();
    let error = enumerate_matching(&mut backend, &ExpectedUsbConfig::default())
        .expect_err("offline backend unsupported");
    assert!(matches!(error, HidError::Unsupported(ref message) if message.contains("hidapi")));
    assert!(matches!(&error, HidError::Unsupported(message) if message.contains("H1")));
    assert!(error.to_string().contains("phase-2-usb-adapter.md"));
    assert!(NATIVE_BACKEND_NOTE.contains("hidapi"));
    assert_eq!(NoNativeBackend::note(), NATIVE_BACKEND_NOTE);

    let error = backend
        .open(&valid_device(), &ExpectedUsbConfig::default())
        .expect_err("open unsupported");
    assert!(matches!(error, HidError::Unsupported(_)));

    let alias: UnsupportedBackend = NoNativeBackend::new();
    let error = HidTransport::open(alias, valid_device(), ExpectedUsbConfig::default())
        .expect_err("transport open propagates unsupported");
    assert!(matches!(error, HidError::Unsupported(_)));
}

#[cfg(feature = "hidapi")]
#[test]
fn feature_gated_hidapi_placeholder_stays_unsupported() {
    use zac009_usb::HidBackend;
    use zac009_usb::hidapi_placeholder::HidApiBackend;

    let mut backend = HidApiBackend::new();
    let error = backend
        .enumerate()
        .expect_err("placeholder never enumerates");
    assert!(
        matches!(error, HidError::Unsupported(ref message) if message.contains("hidapi placeholder"))
    );
    let error = backend
        .open(&valid_device(), &ExpectedUsbConfig::default())
        .expect_err("placeholder never opens");
    assert!(matches!(error, HidError::Unsupported(_)));
    assert!(HidApiBackend::note().contains("phase-2-usb-adapter.md"));
}
