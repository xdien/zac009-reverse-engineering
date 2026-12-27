# `zac009-cli` — headless `zac009` CLI (Phase 2, offline simulator mode)

Dependency-free Rust CLI (`std` + workspace crates only) exposing the ZAC-009
core/simulator workflows as one JSON document per command on stdout, with
stable exit codes for automation.

**Phase 2 safety scope:** only the in-memory simulator transport exists.
`--transport usb` is explicitly unsupported (exit 5) and performs **no**
OS/HID/USB/UART access, device enumeration, write, reset, save, mode selection
or probing. Hardware gates H1/H2 remain unauthorized; no hardware validation is
claimed. No third-party crates are used.

## Build and run

Supported toolchain: the workspace Rust toolchain (`rust-version = 1.85`,
workspace `Cargo.toml`; stable/host toolchain works). Linux is the tested
platform in this worktree; the code uses only portable `std` APIs and has no
native dependency.

```bash
cargo build -p zac009-cli --offline
cargo run -p zac009-cli --bin zac009 -- devices --pretty
# or run the built binary directly:
target/debug/zac009 devices
```

- **Linux/macOS:** the commands above apply directly; no device permissions or
  driver access are requested by simulator mode.
- **Windows:** use the same `cargo` commands from PowerShell/cmd. Atomic
  snapshot/log replacement falls back to remove-then-rename when the platform
  refuses to overwrite an existing target; snapshot scratch files are sibling
  `.<name>.tmp-<pid>` files.
- **Hardware caution (all platforms):** `--transport usb` always exits 5 in
  this phase; do not attempt to bypass it. H1/H2 hardware operations are
  unauthorized.

Tests (offline, no network/hardware):

```bash
cargo test -p zac009-cli --offline
```

## Global options

Options may appear before or after the command:

| Option | Meaning |
|---|---|
| `--transport simulator` | Default. Explicit in-memory simulator only. |
| `--transport usb` | Unsupported in this phase: exit 5, no OS/HID access. |
| `--pretty` | Pretty-print JSON. |
| `--json` | Accepted as a no-op (output is always one JSON document). |
| `--fixture-dir <dir>` | Load `<dir>/bank-03.bin` and `<dir>/bank-04.bin` as the tracked export-01 fixtures (hashes/sizes checked). Cannot combine with explicit bank paths. |
| `--fixture-bank03 <path>` | Explicit export-01 Bank03 fixture path. Only the given fixture is loaded. |
| `--fixture-bank04 <path>` | Explicit Bank04 fixture path; hash must match tracked export-01 or `preset-mode4` fixture. Only the given fixture is loaded. |
| `--log-output <path>` | For simulator-session commands (`devices`, `info`, `read-channel`, `snapshot`, `plan`, `apply`, `diagnostics`), write the deterministic simulator protocol log as JSONL (no timestamps). |

Default fixtures are `python-zac009/export-01/bank-03.bin` and
`python-zac009/export-01/bank-04.bin` resolved relative to the repository
worktree (outputs report manifest-relative paths/basenames, not absolute
paths). Explicit `--fixture-bank03`/`--fixture-bank04` never silently mix with
defaults: an omitted bank stays zero/unloaded and is noted in `fixture_note`.
Loading `preset-mode4/bank-04.bin` via `--fixture-bank04` labels the fixture
manifest mode `4` while runtime `mode` stays `null` (unknown).

Every JSON result (including errors) carries `"simulated": true` and
`"transport": "simulator"`; top-level device/preset `"mode"` is always `null`
with `"mode_status": "unknown"` because no verified mode mapping exists.
Simulator globals use `SimulatorDevice` defaults (`DEFAULT_GLOBALS` matching
the Python reference `MockDsp`), explicitly labeled as simulator defaults and
not a captured device read. ACK, RAM readback, DSP audio effect and EEPROM
persistence are distinct states: `dsp_effect_verified` and
`persisted_verified` are always `false`.

## Commands and examples

```bash
# 1. Logical simulator device identity (no hardware enumeration)
target/debug/zac009 devices

# 2. Read-only version-only session info + fixture/global provenance
target/debug/zac009 info

# 3. Read and decode one Bank04 output block (H1..H10)
target/debug/zac009 read-channel H3

# 4. Read-only snapshot capture (all 10 Bank04 blocks + globals)
target/debug/zac009 snapshot --output out/device.zacdev
# subset of blocks, or a single ZACBLK01 block snapshot:
target/debug/zac009 snapshot --output out/subset.zacdev --blocks 0,2,7
target/debug/zac009 snapshot --output out/block2.zacblk --block 2

# 5. Offline diff of ZACDEV01/ZACBLK01 files (exit 0 equal, 1 different)
target/debug/zac009 diff out/a.zacdev out/b.zacdev

# 6. Offline typed conservative validation (exit 0 valid, 1 invalid)
target/debug/zac009 validate-preset out/device.zacdev

# 7. Dry-run write plan (zero A1 frames)
target/debug/zac009 plan --block 2 --record 17 \
  --set-record e8034e0270000000
# explicit restore plan from a ZACBLK01 block snapshot:
target/debug/zac009 plan --restore-snapshot out/block2.zacblk \
  --block 2 --record 17

# 8. Apply: same selection + required --confirm <plan_id>
target/debug/zac009 apply --block 2 --record 17 \
  --set-record e8034e0270000000 --confirm <64-hex-plan-id>
target/debug/zac009 apply --restore-snapshot out/block2.zacblk \
  --block 2 --record 17 --confirm <64-hex-plan-id>

# 9. In-process explicit simulator scenarios
target/debug/zac009 simulator --scenario roundtrip
target/debug/zac009 simulator --scenario faults

# 10. Diagnostics / state / fixture hashes / optional protocol log
target/debug/zac009 diagnostics --log-output out/diag.jsonl
```

### Output/behaviour notes

- **All outputs** are a single JSON document on stdout (compact by default,
  `--pretty` optional). Errors are:
  `{"ok":false,"simulated":true,"transport":"simulator","error":{"code":...,
  "message":...,"exit_code":...}}` with a nonzero exit code.
- **`devices` / `info` / `diagnostics`** show simulator identity
  `0483:5750`, firmware `MLPH-EV1.03`, serial `ZAC009-SIMULATOR`, state
  `ready`, `mode: null`, fixture SHA-256/provenance and default-globals
  provenance. `info` opens a read-only session that performs only the version
  read (`A2/09/04`); no block/global write occurs.
- **`read-channel`** decodes and returns raw record hex plus typed values for
  r31 output (enable/polarity/gain/time alignment), PEQ r00..r30, r32
  crossover frequencies/codes, r33 routing lanes and raw read-only r34..r36,
  with per-field evidence classes, encoding classes, UNKNOWN/unsupported notes
  and field-evidence metadata. Invalid channel arguments exit 2.
- **`snapshot`** writes `ZACDEV01` (`DeviceSnapshot::encode`) or `ZACBLK01`
  (`BlockSnapshot::encode`) via a sibling temporary file and rename; missing
  parent directories are created. JSON includes `path`, file `sha256`, `size`,
  `blocks`, nested metadata, `mode: null`, `simulated: true`.
- **`diff`** compares decoded snapshots offline: byte and record differences
  (`block`, `record`, offsets, old/new hex), block-set differences, globals,
  and metadata differences. Exit 0 means equal; 1 means differences; malformed
  or wrong-type/missing snapshot files exit 3.
- **`validate-preset`** performs typed conservative validation across Bank04
  records/globals with no device I/O: PEQ candidate/software bounds, r31
  enable/polarity/gain/time policy windows, r32 frequency bounds, r33
  conservative lane values `{0x00,0x64}`, and informational notes for
  UNKNOWN/unsupported fields (r31 bytes 6..7, r32 type/slope codes, PEQ pad
  bytes, r34..r36/limiter, globals unknown semantics). Error issues make the
  snapshot invalid (exit 1); warnings/info do not. Output lists `issues` with
  severity/code/block/record/offset/field/evidence/message.
- **`plan`** opens a write-capable session only to read the current block and
  build a dry-run `WritePlan`. It sends **zero A1 frames** (reported as
  `a1_frames: 0`, also visible in `--log-output`). Output includes plan ID hex,
  kind (`record-update`/`restore`), block/record, predecessor/proposed record
  hex, byte diff, assessment (`evidence_class`, `evidence_scope`, `risk`),
  expected readback SHA-256, confirmation binding/hint and
  `writes_performed: false`. Policy refusals exit 4 with a structured error.
- **`apply`** requires explicit `--confirm <plan_id>` (no default/auto
  confirmation). It re-reads the current fixture state in a fresh simulator
  session, deterministically recomputes the plan ID and refuses mismatched or
  missing confirmation with exit 4 and zero A1 frames. Because each CLI
  process opens exactly one simulator session as its first session, identical
  fixture state + selection produces the same session ID and therefore the same
  plan ID across `plan` then `apply` invocations; confirmation binding still
  checks session/plan/predecessor bytes and any fixture/selection change makes
  the ID differ (refused). On match it confirms and applies (or
  `apply_restore` for `--restore-snapshot`), reporting `ack_received`,
  `readback_matches`, `dsp_effect_verified: false`,
  `persisted_verified: false`, ACK fields, readback SHAs/record hex,
  `writes_performed: true`, A1/A2 frame counts and simulated dirty/EEPROM state
  (writes mutate live RAM only; no automatic EEPROM flush).
- **`simulator --scenario roundtrip`** runs read → snapshot → conservative PEQ
  plan → confirm → apply → explicit readback → explicit restore plan/apply →
  verify in-process against fixture state, returning a step trace.
  **`--scenario faults`** exercises corrupted ACK (`bad_checksum` →
  `AckRejected`), missed ACK after mutation (`drop_report` →
  `WriteUnknownAfterTimeout`), and pre-dispatch timeout (`timeout` →
  `WriteUnknownAfterTimeout`, no mutation), each followed by explicit
  `recover_by_readback(block)` recovery, session-health checks and restore to
  the original snapshot. No blind retry or rollback is performed.
- **`diagnostics`** reports simulator/transport identity/state, fixture
  hashes/metadata, session write policy, supported/unsupported summary,
  dirty-mask/EEPROM/pending state, protocol log counts and an explicit
  `no_hardware_probe: true` / `hardware_access: false` note. Optional
  `--log-output` writes deterministic JSONL.

## Exit codes

| Code | Meaning |
|---|---|
| `0` | Success; `diff` equal; `validate-preset` valid. |
| `1` | Negative result: `diff` found differences; `validate-preset` invalid. |
| `2` | Usage/argument error (unknown command/option, missing argument, invalid channel/block/record/hex/blocks/scenario, conflicting options, offline command with `--log-output`). |
| `3` | Protocol/transport/session/I/O/snapshot decode/encode/type-mismatch error (including fixture size/SHA-256 mismatches and failed output writes). |
| `4` | Safety/policy/confirmation/stale-plan/readback refusal (`plan`/`apply` policy errors, missing/mismatched confirmation, unsupported mutation, no-change, snapshot mismatch, apply readback/ACK/timeout failures). |
| `5` | Unsupported transport/feature: `--transport usb` in this phase (no OS/HID access attempted). |

## Fixture and simulator limitations

- Only tracked fixtures in `fixtures/manifest.json` are accepted; bytes are
  SHA-256 and length verified by `zac009-simulator` and mismatches are
  rejected (never silently substituted).
- Fixture manifest `mode` labels (2 or 4) are provenance only; runtime device
  mode is always unknown (`null`).
- Bank03 is diagnostic-only; its MCU semantics are UNKNOWN and it is never
  writable.
- Bank04 layout: 10 blocks (`0..=9`), 37 records (`r0..r36`), 8 bytes each.
  Writable conservative policy: PEQ `r0..r30` bytes 0..5, output `r31` bytes
  0..5, crossover `r32` frequency words only, routing `r33` lanes
  `{0x00,0x64}`; unknown records `r34..r36` (including limiter candidates),
  unknown pad bytes, r32 type/slope bytes and limiter controls are read-only.
- PEQ/gain/bandwidth/time numerical encodings are INFERRED and runtime-tested
  only in narrow scopes (for example H3 block 2 r17 PEQ, H3 time values
  `0/5/10/20`, H8 gain window `480..=600`). Simulator PEQ response modeling is
  nominal-unmeasured, not measured audio.
- The simulator performs no real EEPROM persistence, hardware probing, DSP
  effect verification or physical I/O; ACK and RAM readback are never promoted
  to DSP effect or EEPROM persistence proof. Hardware gates H1/H2 remain
  unauthorized.
