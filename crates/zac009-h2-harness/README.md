# zac009-h2-harness — OFFLINE ONLY

Pre-authorization harness for future H2 hardware-write validation.
**H2 is `NOT_REQUESTED`; nothing here touches real hardware.**

* The only transport accepted is `zac009_simulator::SimulatorTransport`
  (parameterised over it in Rust — a `zac009-usb` / hidraw transport
  cannot type-check here).
* No dependency on `zac009-usb`; does not open `/dev/hidraw*`.
* Every run requires an explicit, single-run, test-only arming token
  (`--arm OFFLINE-EMULATOR-H2-VALIDATION` in the binary, or
  `HarnessArming::grant_test_token()` in Rust tests). No arming ⇒
  `BLOCKED`, zero `A1` frames.
* The shipped Qt bridge guard `E_H2_NOT_REQUESTED` is untouched and is
  asserted by this crate's tests.

Run the offline suite:

```bash
cargo run -p zac009-h2-harness -- --out /tmp/h2-evidence.json
cargo test -p zac009-h2-harness
```

See `docs/architecture/q2-h2-write-validation-plan.md` for the runbook
and the per-parameter matrix.
