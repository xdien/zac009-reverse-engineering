# ZAC-009 time-alignment SDK proposal (static, read-only default)

## Scope and validation boundary

This proposal is for future typed exposure of statically identified candidates
only. It is not runtime confirmation and must not be used to write EEPROM,
flash firmware, toggle GPIO, change presets, or send `A1`/panel commands. No
hardware validation has been executed; all hardware questions stay in
`PENDING ITEMS` and require operator approval.

## Read-only default

- Every unverified field defaults to **read-only** and carries explicit
  `confidence` (`VERIFIED_STATIC`, `HYPOTHESIS`, `UNKNOWN`) and `boundary`
  metadata.
- `ZacTimeAlignmentCandidate` should expose only metadata/evidence fields
  until a validated backend provides values:
  - `field`: e.g. `"bank04.r31+2..3"`, `"bank04.r31[4:6]"`, `"bank04.r32"` ...
  - `address`: `0x20000DA6 + block*0x128 + offset`
  - `block`, `offset`, `width`
  - `confidence`: `HYPOTHESIS` or `UNKNOWN` for all current candidates
  - `validation_boundary`: `"static_only; hardware NOT EXECUTED"`
  - `citations`: list of `B-*`/`A-*` ids from `time-alignment-citations.csv`
- No field may be named delay/time/compressor/gain in the API without a
  proven static or operator-validated mapping; use address-level names.
- PXE-DSP AV1.08 is absent and `PENDING/BLOCKED`; do not add PXE-backed SDK
  fields or wait on PXE to expose static candidates.
- Bank03 is not assumed to be Time Alignment; expose as `UNKNOWN` only.
- Any future write capability requires a separate approved task with audit
  logging, explicit operator confirmation, and validation evidence; not part
  of this static closure.
