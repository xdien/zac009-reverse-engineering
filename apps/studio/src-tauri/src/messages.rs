//! Operator-facing warnings, limitations and unsupported-capability strings.
//!
//! Kept central so every command reports the same read-only/simulator-only
//! safety wording.

/// Warnings attached to connection and diagnostics results.
#[must_use]
pub fn connection_warnings() -> Vec<String> {
    vec![
        "Simulated device data comes from tracked export-01 fixtures plus simulator default globals; it is not a live device capture.".to_owned(),
        "This build exposes only read-only simulator commands; no hardware transport path exists.".to_owned(),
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
        "Studio backend is read-only in this scaffold: no apply, restore, reset, mode-change, save or persistence command is exposed.".to_owned(),
    ]
}

/// Unsupported/out-of-scope capabilities reported by diagnostics.
#[must_use]
pub fn diagnostics_unsupported() -> Vec<String> {
    vec![
        "USB/HID transport: not implemented in this scaffold; no OS HID or device-node access exists.".to_owned(),
        "Bluetooth/mobile transport: not implemented; no control protocol is assumed.".to_owned(),
        "Writes, apply, restore, reset, mode-change, save and persistence: disabled; the session uses the ReadOnly write policy.".to_owned(),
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
