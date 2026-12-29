//! Static security-boundary checks for the studio app sources/config.
//!
//! These tests intentionally scan committed source text and configuration to
//! catch accidental additions of hardware/HID/shell/fs/network surfaces or
//! panicking unwraps in production code.

use serde_json::Value;

/// The single audited exception to the no-process-spawn boundary:
/// `webkit_env.rs` may spawn only `std::env::current_exe()` (this binary
/// itself) to re-exec with the WebKit safe-environment toggles before
/// WebKitGTK starts (Wayland + NVIDIA AppImage crash workaround). Its own
/// test below pins the module to that narrow behaviour; every other source
/// file stays free of process spawning, filesystem and network tokens.
const SELF_REEXEC_FILE: (&str, &str) = ("src/webkit_env.rs", include_str!("../src/webkit_env.rs"));

const SRC_FILES: [(&str, &str); 16] = [
    ("src/lib.rs", include_str!("../src/lib.rs")),
    ("src/main.rs", include_str!("../src/main.rs")),
    ("src/commands.rs", include_str!("../src/commands.rs")),
    ("src/analysis.rs", include_str!("../src/analysis.rs")),
    (
        "src/measurements.rs",
        include_str!("../src/measurements.rs"),
    ),
    ("src/diagnostics.rs", include_str!("../src/diagnostics.rs")),
    ("src/service.rs", include_str!("../src/service.rs")),
    ("src/mapping.rs", include_str!("../src/mapping.rs")),
    ("src/dto.rs", include_str!("../src/dto.rs")),
    ("src/dto_ops.rs", include_str!("../src/dto_ops.rs")),
    ("src/error.rs", include_str!("../src/error.rs")),
    ("src/messages.rs", include_str!("../src/messages.rs")),
    ("src/snapshots.rs", include_str!("../src/snapshots.rs")),
    ("src/operations.rs", include_str!("../src/operations.rs")),
    ("src/presets.rs", include_str!("../src/presets.rs")),
    (
        "src/preset_store.rs",
        include_str!("../src/preset_store.rs"),
    ),
];

#[test]
fn rust_sources_have_no_unsafe_hardware_shell_or_panicking_calls() {
    const FORBIDDEN: [&str; 12] = [
        "unsafe {",
        "unsafe fn",
        "Command::new",
        "std::process::Command",
        "std::net",
        "TcpStream",
        "UdpSocket",
        "hidapi",
        "HidApi",
        "/dev/",
        "tauri_plugin",
        ".unwrap()",
    ];
    for (name, source) in SRC_FILES {
        for needle in FORBIDDEN {
            assert!(
                !source.contains(needle),
                "{name} contains forbidden token {needle:?}"
            );
        }
        assert!(
            !source.contains(".expect("),
            "{name} contains .expect( in production code"
        );
        if name != "src/preset_store.rs" {
            assert!(
                !source.contains("std::fs") && !source.contains("fs::"),
                "{name} touches the filesystem outside the isolated preset_store module"
            );
        }
    }
}

#[test]
fn webkit_self_reexec_module_stays_narrow_and_safe() {
    let (name, source) = SELF_REEXEC_FILE;
    // Required behaviour tokens: the gate inputs and the safe fallbacks.
    for required in [
        "ZAC_STUDIO_WEBKIT_SAFE_ENV_REEXEC",
        "WEBKIT_DISABLE_DMABUF_RENDERER",
        "WEBKIT_DISABLE_COMPOSITING_MODE",
        "/proc/driver/nvidia/version",
        "WAYLAND_DISPLAY",
        "XDG_SESSION_TYPE",
        "APPIMAGE",
        "APPDIR",
        "current_exe()",
        "std::process::Command::new",
    ] {
        assert!(
            source.contains(required),
            "{name} is missing required token {required:?}"
        );
    }
    // No unsafe, no env mutation (edition 2024 `set_var`/`remove_var` are
    // unsafe), no shell/network/hardware surface, no panicking calls.
    for forbidden in [
        "unsafe {",
        "unsafe fn",
        "set_var",
        "remove_var",
        "std::net",
        "TcpStream",
        "UdpSocket",
        "hidapi",
        "HidApi",
        "/dev/",
        "tauri_plugin",
        "sh\"",
        "-c\"",
        ".unwrap()",
        ".expect(",
    ] {
        assert!(
            !source.contains(forbidden),
            "{name} contains forbidden token {forbidden:?}"
        );
    }
    // The only process spawned is this binary itself: exactly one
    // construction site, fed by `current_exe()`, never a literal program
    // name from the environment or a shell.
    assert_eq!(
        source.matches("Command::new").count(),
        1,
        "{name} must construct exactly one child process (self re-exec)"
    );
    assert!(
        source.contains("Command::new(&exe)"),
        "{name} must spawn only the resolved current exe"
    );
}

#[test]
fn registered_commands_stay_narrow_and_simulator_only() {
    let lib = include_str!("../src/lib.rs");
    for command in [
        "studio_connection",
        "studio_diagnostics",
        "studio_diagnostics_trace",
        "studio_diagnostics_export",
        "studio_read_channel",
        "studio_overview",
        "studio_snapshot_capture",
        "studio_presets_list",
        "studio_preset_save",
        "studio_preset_get",
        "studio_preset_delete",
        "studio_preset_load_snapshot",
        "studio_compare",
        "studio_plan_apply",
        "studio_execute_plan",
        "studio_verify_state",
        "studio_plan_restore",
        "studio_execute_restore",
        "studio_measurement_import_csv",
        "studio_measurement_import_wav",
        "studio_measurement_list",
        "studio_measurement_preview",
        "studio_measurement_delete",
        "studio_auto_eq_propose",
        "studio_auto_ta_manual",
        "studio_auto_ta_acoustic",
        "studio_lifecycle_invalidate",
    ] {
        assert!(
            lib.contains(command),
            "missing registered command {command}"
        );
    }
    for forbidden in [
        "tauri_plugin",
        "plugin:",
        "Command::new",
        "std::fs",
        "std::net",
        "hidapi",
        "fs:",
        "http:",
    ] {
        assert!(
            !lib.contains(forbidden),
            "lib.rs unexpectedly contains forbidden token {forbidden:?}"
        );
    }
}

#[test]
fn cargo_manifest_has_no_plugins_usb_or_network_dependencies() {
    let manifest = include_str!("../Cargo.toml");
    assert!(manifest.contains("publish = false"));
    assert!(manifest.contains("unsafe_code = \"forbid\""));
    assert!(manifest.contains("tauri = { version = \"=2.13.0\""));
    assert!(manifest.contains("tauri-build = { version = \"=2.8.1\""));
    for forbidden in [
        "tauri-plugin",
        "hidapi",
        "zac009-usb",
        "reqwest",
        "ureq",
        "tokio",
        "rusb",
        "nusb",
        "serialport",
    ] {
        assert!(
            !manifest.contains(forbidden),
            "Cargo.toml contains forbidden dependency token {forbidden:?}"
        );
    }
    let lock = include_str!("../Cargo.lock");
    for forbidden in [
        "name = \"tauri-plugin",
        "name = \"hidapi",
        "name = \"zac009-usb",
    ] {
        assert!(
            !lock.contains(forbidden),
            "Cargo.lock contains forbidden package token {forbidden:?}"
        );
    }
}

#[test]
fn tauri_config_and_capabilities_stay_minimal() {
    let config: Value =
        serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri.conf.json parses");
    assert_eq!(config["productName"], Value::from("ZAC Studio"));
    assert_eq!(config["identifier"], Value::from("com.zac009.studio"));
    assert_eq!(config["bundle"]["active"], Value::from(true));
    assert_eq!(
        config["bundle"]["targets"],
        Value::from(vec![Value::from("deb")])
    );
    let windows = config["app"]["windows"].as_array().expect("windows array");
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0]["label"], Value::from("main"));
    assert_eq!(windows[0]["title"], Value::from("ZAC Studio"));
    let csp = config["app"]["security"]["csp"]
        .as_str()
        .expect("explicit CSP string");
    assert!(csp.contains("default-src 'self'"));
    assert!(csp.contains("script-src 'self'"));
    let config_text = include_str!("../tauri.conf.json");
    for forbidden in ["shell", "allowlist", "tauri-plugin", "plugin"] {
        assert!(
            !config_text.contains(forbidden),
            "tauri.conf.json unexpectedly mentions {forbidden:?}"
        );
    }

    let capability: Value = serde_json::from_str(include_str!("../capabilities/default.json"))
        .expect("capabilities/default.json parses");
    let permissions = capability["permissions"]
        .as_array()
        .expect("permissions array");
    assert_eq!(permissions.len(), 1);
    assert_eq!(permissions[0], Value::from("core:default"));
    let windows = capability["windows"]
        .as_array()
        .expect("capability windows");
    assert_eq!(windows, &vec![Value::from("main")]);
    let capability_text = include_str!("../capabilities/default.json");
    for forbidden in [
        "shell:",
        "fs:",
        "http:",
        "process:",
        "allow-execute",
        "allow-open",
        "allow-read",
        "allow-write",
        "\"shell\"",
        "\"fs\"",
    ] {
        assert!(
            !capability_text.contains(forbidden),
            "capability grants forbidden permission token {forbidden:?}"
        );
    }
}

#[test]
fn package_lock_is_committed_and_pinned() {
    let lock = include_str!("../../package-lock.json");
    let parsed: Value = serde_json::from_str(lock).expect("package-lock.json parses");
    assert_eq!(parsed["lockfileVersion"], Value::from(3));
    let root = &parsed["packages"][""];
    assert_eq!(root["dependencies"]["react"], Value::from("19.3.1"));
    assert_eq!(root["dependencies"]["react-dom"], Value::from("19.3.1"));
    assert_eq!(
        root["dependencies"]["@tauri-apps/api"],
        Value::from("2.13.0")
    );
    assert_eq!(root["devDependencies"]["vitest"], Value::from("5.1.2"));
    assert_eq!(root["devDependencies"]["vite"], Value::from("7.3.8"));
    assert_eq!(
        root["devDependencies"]["@tauri-apps/cli"],
        Value::from("2.13.1")
    );
}

#[test]
fn embedded_fixture_copies_match_tracked_export_01_originals() {
    let app_bank03 = include_bytes!("../fixtures/bank-03.bin");
    let original_bank03 = include_bytes!("../../../../python-zac009/export-01/bank-03.bin");
    let app_bank04 = include_bytes!("../fixtures/bank-04.bin");
    let original_bank04 = include_bytes!("../../../../python-zac009/export-01/bank-04.bin");
    assert_eq!(
        app_bank03, original_bank03,
        "embedded Bank03 copy drifted from python-zac009/export-01 original"
    );
    assert_eq!(
        app_bank04, original_bank04,
        "embedded Bank04 copy drifted from python-zac009/export-01 original"
    );
}
