# `zac009-simulator`

Pure-Rust, in-memory ZAC-009 stateful simulator and nominal PEQ response model,
ported from the Python reference `zac009_sdk/mock_dsp.py` and
`zac009_sdk/peq_response.py`.

- No hardware, HID, USB, UART, network or device-file access.
- No automatic EEPROM or filesystem persistence: live writes stay dirty until
  an explicit `SimulatorDevice::flush_eeprom()`; `reload_from_eeprom()` models
  a power cycle discarding unflushed live changes.
- Fault injection (`nack`, `timeout`, `disconnect`, `bad_checksum`, `bad_echo`,
  `malformed_length`, `corrupt_read`, `drop_report`) with `target`, `skip` and
  `after_write` parameters is applied at the Rust `Transport` frame/message
  boundary. Documented mapping is in `src/lib.rs`.
- Deterministic protocol logs (`SimulatorDevice::log`, `log_jsonl`,
  `export_log_jsonl`); wall-clock timestamps are intentionally omitted.
- `SimulatorTransport` implements `zac009_transport::Transport` with identity
  `0483:5750`, firmware `MLPH-EV1.03` and the distinct serial marker
  `ZAC009-SIMULATOR`.
- `peq_response` exposes the nominal RBJ peaking-biquad model with explicit
  `nominal-unmeasured` / `INFERRED_NOMINAL_MODEL` labels; it is not a measured
  or calibrated hardware response.

The simulator is a protocol/state model only: ACK, RAM readback, DSP audio
effect and EEPROM persistence are distinct states and are never conflated.
