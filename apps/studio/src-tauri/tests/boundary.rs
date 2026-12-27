//! Static security-boundary checks for the studio app sources/config.
//!
//! These tests intentionally scan committed source text and configuration to
//! catch accidental additions of hardware/HID/shell/fs/network surfaces or
//! panicking unwraps in production code.

use serde_json::Value;

const SRC_FILES: [(&str, &str); 8] = [
    ("src/lib.rs", include_str!("../src/lib.rs")),
    ("src/main.rs", include_str!("../src/main.rs")),
    ("src/commands.rs", include_str!("../src/commands.rs")),
    ("src/service.rs", include_str!("../src/service.rs")),
    ("src/mapping.rs", include_str!("../src/mapping.rs")),
    ("src/dto.rs", include_str!("../src/dto.rs")),
    ("src/error.rs", include_str!("../src/error.rs")),
    ("src/messages.rs", include_str!("../src/messages.rs")),
];

#[test]
fn rust_sources_have_no_unsafe_hardware_shell_or_panicking_calls() {
    const FORBIDDEN: [&str; 13] = [
        "unsafe {",
        "unsafe fn",
        "Command::new",
        "std::process::Command",
        "std::fs",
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
    assert_eq!(config["bundle"]["active"], Value::from(false));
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
