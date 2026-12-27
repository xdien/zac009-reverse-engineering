# ZAC-009 Python SDK Migration Inventory (Phase 0 Audit)

Audit date: 2026-12-27 (UTC)

Worktree branch: `feat/zac-studio-p0-audit` (base commit `d61eac2`)

Scope: read-only inventory of the existing Python reference SDK for migration
planning. No hardware, HID/USB/UART, firmware write, network, package
publication, source/doc/test edit, or commit of `.scratch/` was performed.
The existing Python SDK is the reference implementation and remains unchanged.

> **Integration resolution (lead, 2026-12-27):** the audit worktree initially
> lacked four gitignored runtime export fixtures and therefore could not
> reproduce the 308-test baseline. The lead added narrow `.gitignore`
> exceptions and tracked `python-zac009/export-01/{bank-03.bin,bank-04.bin,
> all-banks.bin}` plus `preset-mode4/bank-04.bin`; their hashes/sizes were
> verified and added to `fixtures/manifest.json`. The audit results below
> describe the initial worktree state (including its 8 skips / missing-fixture
> failures); after tracking, the clean-worktree baseline is 308 OK with
> `skipped=7` (one previously skipped inspector fixture now runs). No Python
> source/tests changed.

## 0. Verified facts and corrections to the brief

- **Firmware identity confirmed:** `verified-run/input/flash_64k.bin` is 65,536
  bytes with SHA-256
  `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386`,
  matching `verified-run/inventory.json`, `python-zac009/export.py`, and
  `python-zac009/EVIDENCE.md`. Firmware version string: `MLPH-EV1.03`.
- **Factual conflict — four assets listed in the brief are absent from this
  worktree:** `python-zac009/export-01/bank-03.bin`,
  `python-zac009/export-01/bank-04.bin`,
  `python-zac009/export-01/all-banks.bin`, and
  `preset-mode4/bank-04.bin` do not exist here. These paths are ignored by
  `.gitignore` (`export-*/`, `preset-mode*/`) and are therefore not carried
  into a fresh worktree. Their sizes and SHA-256 values are documented in
  existing reports (and recorded as `missing_in_worktree` with documented
  expected values in `fixtures/manifest.json`), but they were **not** hashed
  or verified from files here. Existing `verified-run` assets
  (`flash_64k.bin`, `app_init_ram.bin`, `boot_init_ram.bin`) are present and
  verified.
- **Factual conflict — reported baseline test result is not reproducible in
  this worktree.** See §5 for exact commands and actual counts. The four
  missing gitignored files break 10 test-module imports, 1 `setUpClass`, and
  21 verifier assertions. There are 308 statically discoverable test methods
  across 26 modules (matching the brief's total), but the full discover
  command in this worktree ran 165 tests with 21 failures, 11 errors, and 8
  skips. The unaffected 14-module subset ran 125 tests OK (8 skipped).
- **Factual conflict — optional Unicorn environment not present:** the
  default Python 3.14.9 has no `unicorn` module and no usable scratch Unicorn
  venv was available in this worktree. The 5 `test_mcu_a1_forwarding` tests
  were skipped with `unicorn optional dependency not installed`; the reported
  "Unicorn venv OK (skipped 2)" could not be re-run here.
- **Skip count differs from the brief:** 8 skips were observed, not 7: 5
  Unicorn skips, 2 inspector fixture skips, and 1 pinned-firmware skip (see
  §5).
- **Legacy confidence class `verified-dynamic-offline` exists in the
  vocabulary but is unused** (0 fields in `parameter-map.json`; documented as
  not produced because no dynamic offline differential run was performed).

## 1. Environment

| Item | Value |
|---|---|
| Python | 3.14.9 (stdlib only) |
| Interpreter | workspace venv Python 3.14.9 (absolute path redacted) |
| Optional Unicorn | Not installed (`ModuleNotFoundError: unicorn`); no scratch Unicorn venv found in worktree |
| Network / hardware | None used; tests/examples use in-memory `MockDsp`/`MockTransport` |
| Firmware | `MLPH-EV1.03`, `flash_64k.bin` SHA-256 `97a5085c…b2386`, 65,536 B |
| Platform | Linux 7.0.0-48-generic (x86_64), git worktree |

## 2. Source modules and public API

Public names below were checked by file read and Python introspection
(`inspect.signature` / `__all__`). Module-level constants are summarized where
they define geometry, ranges, or evidence labels.

### 2.1 Core SDK facade — `python-zac009/zac009/core.py`

The single spec-facing, lazy-loaded facade (`CORE_VERSION = '0.1'`) composing
`zac009` legacy I/O and `zac009_sdk` codecs/safety. It never imports
`zac009_sdk` from plain `import zac009`; `zac009_sdk` depends one-way on
`zac009`.

- **Classes**
  - `ZAC009(transport, *, address=None, experimental=False,
    risk_acknowledged=False, expected_version=b'MLPH-EV1.03', resource=None,
    mock_device=None)`
    - Constructors: `ZAC009.connect(*, serial=None, address=1, timeout=1.0,
      experimental=False, risk_acknowledged=False)` (only hardware-touching
      entry point), `ZAC009.mock(device=None, *, bank04=None, globals_raw=None,
      address=1, timeout=1.0, experimental=False, risk_acknowledged=False)`.
    - Lifecycle/config: `close()`, context manager, properties `version`,
      `version_bytes`, `address`, `transport`, `safety`, `experimental`,
      `risk_acknowledged`, `mock_device`, `source`.
    - Read API: `read_globals_raw()`, `read_globals()`, `master_volume()`,
      `backup(*, label='core-backup')`, `info()`, `status()`, `channel(index)`.
  - `Channel(dsp, index)` bound to one Bank04 block (`block 0..9`,
    `channel_id H1..H10`, `number 1..10`)
    - Read: `read()`, `get_enabled()`, `get_polarity()`, `get_gain()`,
      `get_time_alignment()`, `get_crossover()`, `get_routing()`,
      `get_eq(band)`, `get_eq_typed(band)`.
    - Dry-run-by-default writes: `set_enabled(enabled, *, dry_run=True,
      confirm=False)`, `set_polarity(inverted, *, dry_run=True,
      confirm=False)`, `set_gain(gain_db, *, dry_run=True, confirm=False)`,
      `set_time_alignment(*, raw=None, delay_ms=None, delay_seconds=None,
      dry_run=True, confirm=False, allow_unverified=False)`,
      `set_crossover(*, hpf_hz=None, lpf_hz=None, dry_run=True,
      confirm=False)`, `set_routing(lanes, *, dry_run=True, confirm=False)`,
      `set_eq(band, *, freq_hz=None, gain_db=None, bandwidth_oct=None,
      dry_run=True, confirm=False)`, `set_eq_typed(band, update, *,
      dry_run=True, confirm=False)`.
  - `SourceAccess(dsp)` — read-only `read_raw()`, `get_status()`; no switch
    API.
- **Public functions**
  - `normalize_channel(index)`, `normalize_lanes(lanes)`
  - `evidence_of(field)`
  - `raw_to_gain_db(raw)`, `gain_db_to_raw(gain_db)`
  - `eq_gain_raw_to_db(raw)`, `eq_gain_db_to_raw(gain_db)`,
    `eq_freq_raw_to_hz(raw)`, `eq_freq_hz_to_raw(hz)`,
    `eq_bandwidth_raw_to_oct(raw)`, `bandwidth_oct_to_raw(bandwidth_oct)`
  - `time_raw_is_verified_safe(raw)`, `time_raw_to_seconds(raw)`,
    `time_raw_to_ms(raw)`, `time_seconds_to_raw(delay_seconds)`,
    `time_ms_to_raw(delay_ms)`
  - Re-exported PEQ response helpers: `bandwidth_oct_to_q`,
    `peq_band_response_db`, `peq_response_db`, `peq_response_delta_db`
  - Re-exported types/constants: `PEQBand`, `PEQSettings`, `PEQBandUpdate`,
    `EVIDENCE_LEVELS`, `FIELD_EVIDENCE`, `VERIFIED_STATIC`,
    `VERIFIED_RUNTIME`, `INFERRED`, `UNKNOWN`, and field/range constants
    (`BANK04_GROUP`, `BLOCK_COUNT`, `BLOCK_SIZE`, `RECORD_SIZE`,
    `RECORDS_PER_BLOCK`, `GLOBALS_SIZE`, `R31_GAIN_RAW_MIN/MAX`,
    `G1_MASTER_VOLUME_RAW_MIN/MAX`, `R32_FREQ_MIN/MAX`,
    `R33_VERIFIED_LANE_VALUES`, `TIME_ALIGNMENT_*`, `POLARITY_*`, etc.).

### 2.2 CLI — `python-zac009/zac009/__main__.py`

`python3 -m zac009` parser (`build_parser`, `main(argv=None)`) with common
connection options accepted before/after subcommands: `--mock`,
`--mock-bank`, `--mock-log`, `--serial`, `--address` (hex byte), `--timeout`,
`--json`.

Subcommands:
- Legacy read-only HID: `version`, `export <dir>` (15 slot-0 blocks + manifest).
- Offline analysis: `analyze <dir> [--firmware] [--output]`,
  `inspect <dir> [--firmware] [--format text|json] [--output]`.
- Core read: `info`, `status`, `source`, `backup <dir> [--name] [--label]`.
- Channel: `channel <1..10|H1..H10> show [--eq-band]`,
  `gain --db`, `mute`, `unmute`/`enable`, `crossover --hpf/--lpf`,
  `routing --lanes`, `eq <band> --freq/--db/--bandwidth`; each mutating
  command has mutually exclusive `--dry-run` (default) / `--apply` plus
  `--confirm` (or TTY `APPLY` prompt).
- Rollback: `rollback <backup.bin> [--manifest] [--block N]...` with
  dry-run default and confirmation gate.

No factory-reset, firmware-update, mode-switch, source-switch, global write,
or Bank03 write command exists. Internal helpers (`_open_dsp`,
`_require_confirmation`, `_backup_command`, `_rollback_command`,
`_load_backup_snapshot`, `_render_text`, `_emit`) enforce gates/formatting.

### 2.3 Legacy `zac009` package

- **`zac009/__init__.py`**: exports `APP_VERSION`, `BANKS`,
  `ReadOnlyClient`, `Client`, `Transport`, `Frame`, `ProtocolError`,
  `Reassembler`, `decode_frame`, `encode_frame`, `encode_reports`, `xor8`;
  lazy `__getattr__('ZAC009')` loads `core`.
- **`zac009/frame.py`** (pure codec, never opens a device):
  - `Frame(kind, address, slot, group, index, selector=0, echo=b'\0\0',
    payload=b'')` with `response_key` property
  - `ProtocolError`, `Reassembler(max_payload=296, *, expected_payload=None)`
    with `feed(report)`, `finish()`
  - `encode_frame`, `decode_frame`, `encode_reports`, `xor8`
  - Constants `SYNC = 77 77 77 EE`, `REPORT_SIZE = 64`, `OVERHEAD = 16`.
- **`zac009/client.py`**:
  - `APP_VERSION = b'MLPH-EV1.03'`; immutable `BANKS` mapping
    (`Bank(count, size, live_base, default_ptrs, evidence)`): group 3 =
    5 × 288 B, group 4 = 10 × 296 B; `GLOBAL_INDEXES = (2, 5, 6)`.
  - `Transport` Protocol (`write_report`, `read_report` with monotonic
    deadline).
  - `ReadOnlyClient(transport, *, address=1, timeout=1.0)`: `address`,
    `read_version()`, `read_global(index)`, `read_block(group, index, *,
    slot=0)`; session version gate, one request in flight, strict response
    type/echo/length/XOR/padding, faulted-session state, no retry.
  - `Client(ReadOnlyClient)`: `write_r33(group, index, r33_data, *, slot=0)`
    (conservative `{0x00, 0x64}`), `write_record(group, index, record,
    payload, *, slot=0, experimental=False)` (group 4, record `0..0x24`,
    8-byte payload, ACK `0x51` validation).
- **`zac009/hidraw.py`** (Linux HID transport):
  - `Device(node, hid_sysfs, usb_sysfs, serial, devnum)` with
    `provenance()`; `select_device(serial=None, *, sys_class, dev_dir)` exact
    VID/PID `0483:5750`, `bcdDevice 0200`, product `Audio_Equipment`,
    descriptors byte-match, unique-or-serial match.
  - `Hidraw(*, serial=None)`: `close()`, `read_report(deadline)`,
    `write_report(report, deadline)`; nonblocking fd, flock advisory, strict
    64-byte reports, write worker bounded by deadline, fault latch.
  - Constants `USB_DESCRIPTORS`, `REPORT_DESCRIPTOR`.
- **`zac009/export.py`**:
  - `export_banks(client, destination, *, source, device)` (new dir only,
    version + up to 15 slot-0 queries, stops at first failure, writes
    `bank-03.bin`, `bank-04.bin`, `all-banks.bin`, `manifest.json`;
    logical/packed offsets and SHA-256 metadata)
  - `file_metadata(name, data)`, `json_text(data)`, `sha256(data)`;
    `FIRMWARE_SHA256`, `LISTING_SHA256`, `EVIDENCE`.
- **`zac009/analysis.py`**:
  - `analyze_export(directory, *, firmware=None,
    include_unobserved_templates=False)` — offline manifest/hash validation,
    opaque 8-byte record slices, optional static fallback comparison against
    pinned 64 KiB firmware; rejects malformed/tampered exports.
- **`zac009/inspector.py`**:
  - `inspect_export(directory, *, firmware=None)` — offline DSP view
    (`zac009-dsp-inspector-v1`), lossless runtime/template projections,
    USART2 static payload predictions (not captures), semantic confidence
    labels only; `format_inspection(result)`; evidence anchor constants.

### 2.4 `zac009_sdk` package
- **`zac009_sdk/__init__.py`**: 139 exported names (codecs, safety,
  metadata, experiments, transport); lazy `MockDsp`/`MockTransport`.
- **`zac009_sdk/errors.py`**: `SDKError`, `ReadOnlyParameterError`,
  `ExperimentalGateError`, `ValidationError`, `SafetyViolation`,
  `TransportError`, `FaultedSessionError`, `BackupMismatchError`,
  `UnexpectedDiffError`, `RecoveryRequiredError`, `Bank03ControlError`.
- **`zac009_sdk/metadata.py`**:
  - `ParamValue(raw, physical, display, confidence, hypothesis, unit)`
  - `ParamMeta` (alias `ParamSpec`) with `verified` property and
    `as_dict()`
  - `ParameterMap(path=None, data=None)`: `meta`, `metadata`, `confidence`,
    `normalized_confidence_levels`, `as_dict`; `default_parameter_map()`
  - `normalize_confidence(value)`, `require_write_permission(meta, *,
    experimental, risk_acknowledged)`, `validate_range(meta, value)`
  - Legacy confidence constants `VERIFIED_STATIC='verified-static'`,
    `VERIFIED_DYNAMIC_OFFLINE='verified-dynamic-offline'`,
    `UNVERIFIED_DATA='unverified-data'`,
    `UNVERIFIED_PEER='unverified-peer'`, `CONFIDENCE_LEVELS`.
  - Loads repository-root `parameter-map.json`; all fields
    `default_read_only=True`, `experimental_required=True`,
    `risk_ack_required` true unless `verified-static`.
- **`zac009_sdk/peq.py`**:
  - `PEQBand(index, record, freq, gain, bandwidth, pad)` with properties
    `q`/`reserved`/`freq_hz`/`gain_db`/`bandwidth_oct`, `to_dict()`
  - `PEQSettings(freq_hz, gain_db, bandwidth_oct)` with `from_band()`,
    `to_patches()`, `to_dict()`
  - `PEQBandUpdate(freq_hz=None, gain_db=None, bandwidth_oct=None)` with
    `to_patches()`, `to_dict()`
  - `PEQBlock(block, experimental=False, risk_acknowledged=False, pmap=None)`:
    `read_band`, `read_all`, `record`, `patch`
  - `decode_band`, `patch_record`, `patch_block`, `gain_raw_to_db`,
    `gain_db_to_raw`, `freq_raw_to_hz`, `freq_hz_to_raw`,
    `bandwidth_raw_to_oct`, `bandwidth_oct_to_raw`
  - Evidence/range constants (`PEQ_FREQ_*`, `PEQ_GAIN_*`,
    `PEQ_BANDWIDTH_*`, `PEQ_VERIFIED_CHANNEL/BLOCK/RECORD`, `PEQ_*_EVIDENCE`).
- **`zac009_sdk/peq_response.py`**:
  - `bandwidth_oct_to_q`, `peq_band_response_db`, `peq_response_db`,
    `peq_response_delta_db`
  - `DEFAULT_SAMPLE_RATE_HZ=48000.0`, `PEQ_RESPONSE_MODEL`,
    `PEQ_RESPONSE_CLASSIFICATION='INFERRED_NOMINAL_MODEL'`,
    `PEQ_RESPONSE_ASSUMPTIONS` (RBJ peaking biquad, octave→Q, nominal only).
- **`zac009_sdk/output.py`**:
  - `OutputLevel`, `OutputState` (properties `flag6`, `ver7`, `pad1`
    deprecated aliases), `OutputControl(block_or_record, *, experimental,
    risk_acknowledged, pmap)` (`read`, `set_enable`, `set_polarity`,
    `set_level`, `set_level_db_candidate`, `set_time_raw`, `set_eq_on`,
    `set_eq_preset`, deprecated `set_flag6`/`set_ver7`)
  - `decode_output`, `patch_r31`, `make_output_level`; `POLARITY_LABELS`,
    `EQ_ON_LABELS`, `R31_OFFSET=248`, `R31_RECORD=31`.
- **`zac009_sdk/routing.py`**:
  - `RoutingMatrix(source, *, experimental, risk_acknowledged, pmap)`
    (`row`, `lane`, `rows`, `set_lane`, `apply_to_bank`), `RoutingRow`
  - `decode_lane`, `decode_r33`, `patch_r33`, `route_pattern`,
    `lane_side`; `R33_OFFSET=264`, `R33_RECORD=33`, `LANES=8`,
    `WEIGHT_FULL=0x64`, left/right lane hypotheses.
- **`zac009_sdk/crossover.py`**:
  - `CrossoverState`, `CrossoverControl` (`read`, `set`, `set_hpf_freq`,
    `set_hpf_type`, `set_hpf_slope`, `set_lpf_freq`, `set_lpf_type`,
    `set_lpf_slope`)
  - `decode_r32`, `patch_r32`, `dcp_sanitize_candidate` (pure DCP candidate,
    never auto-applied), `type_label`, `hpf_slope_label`,
    `lpf_slope_label`; DCP enum/slope candidate constants.
- **`zac009_sdk/time_alignment.py`** (DCP680 host-formatter hypothesis,
  legacy `unverified-peer`):
  - `decode_ms`, `encode_raw`, `decode_time`, `encode_time`, `ms_to_cm`,
    `cm_to_ms`, `patch_r31_time`, `clamp_ui_raw_candidate`; `UI_MAX_RAW=960`,
    `MAX_UI_MS=870.0`, speed-of-sound constants.
- **`zac009_sdk/globals.py`**:
  - `G0State`, `G1State`, `G2State` with `to_dict()`
  - `G0Control`, `G1Control`, `G2Control` (`read`, gated `set`/`set_raw`)
  - `decode_g0`, `decode_g1`, `decode_g2`, `decode_globals`, `patch_g0`,
    `patch_g1`, `patch_g2`.
- **`zac009_sdk/preset.py`** (pure, no device I/O):
  - `PresetBackup(raw, sha256, block_sha256, metadata)` (`to_manifest`,
    `to_dict`)
  - `export_preset`, `import_preset`, `read_preset_file`,
    `write_preset_file`, `make_backup`, `write_backup`, `diff_banks`,
    `diff_records`, `diff_blocks`, `plan_rollback`, `restore_from_backup`,
    `sha256`; geometry constants 10 × 296 = 2,960 B.
- **`zac009_sdk/transport.py`**:
  - Protocol classes `DspTransport` (`read_version`, `read_block`,
    `write_record`, `read_globals`) and `ReportTransport`
    (`write_report`, `read_report`)
  - `HidrawTransport(client)` — wraps an existing client, never opens a
    device; only groups 3/4 reads and group 4 writes pass safety checks.
- **`zac009_sdk/safety.py`**:
  - `validate_write_target(group, block, record, payload, *, slot=0)`,
    `validate_payload_policy(record, payload, *,
    allow_experimental_values=False)`, `verify_backup_integrity(backup)`
  - `BackupSnapshot(bank04, sha256, block_sha256, version, globals_raw,
    globals_status, mode, metadata)` (`block`, `record`, `to_manifest`)
  - `SafetyLayer(transport, *, experimental=False, risk_acknowledged=False,
    allow_experimental_values=False, expected_version, address)`: `backup`,
    `assert_baseline`, `write_record`, `rollback`, `verify_diff_zero`,
    `recovery_plan`, `read_version`, properties `faulted`,
    `recovery_required`, `last_error`.
  - `diagnostic_read_bank03_raw(transport, block=0)` (raw diagnostic only,
    explicitly non-audio-control).
- **`zac009_sdk/mock_dsp.py`**:
  - `Fault(kind, params)`
  - `MockDsp(bank04=None, bank03=None, globals_raw=None, version=APP_VERSION)`:
    `handle_frame`, `read_bank4`, `read_bank4_block`, `read_bank3_block`,
    `read_globals_raw`, `flush_eeprom`, `reload_from_eeprom`,
    `inject_fault`, `log_jsonl`, property `pending_flush`
  - `MockTransport(device=None, *, address=1, timeout=1.0)`: report-level
    plus `DspTransport` methods, `reset_session`; fault injection kinds
    `nack`, `timeout`, `disconnect`, `bad_checksum`, `bad_echo`,
    `malformed_length`, `corrupt_read`, `drop_report`.
  - `demo(argv=None)` / `python3 -m zac009_sdk.mock_dsp
    [--preset ...] [--json] [--log-jsonl ...]`.
- **`zac009_sdk/experiments.py`**:
  - `build_plan(baseline_path=None)`, `validate_plan(plan)`,
    `REQUIRED_SECTIONS`, `DISCLAIMER` — 8 machine-readable preparation-only
    plans generated from `preset-mode4/bank-04.bin` (missing here).

### 2.5 Package tools and root scripts

- **`python-zac009/tools/`**:
  - `mcu_a1_offline_emulator.py` — optional Unicorn 2.1.4 offline execution
    of real firmware ingress/A1/serializer path with documented stubs
    (`OFFLINE_EMULATED`, limited).
  - `verify_limiter_citations.py`, `verify_polarity_phase_citations.py`,
    `verify_time_alignment_citations.py`, `verify_track_a_citations.py`,
    `verify_track_b_citations.py`, `verify_analysis_citations.py`,
    `verify_bt_analysis_report.py`, `verify_bt_catalogue_a.py`,
    `verify_bt_catalogue_b.py`, `verify_bt_rubric_anchors.py` — offline
    citation/pin verifiers (several require the missing `export-01/` and
    `preset-mode4/` assets).
  - `build_reference_index.py` — deterministic static reference index build
    (`--check`), verified passing in `test_reference_index`.
  - `generate_polarity_phase_limiter_signals.py` — deterministic synthetic
    WAV generator.
  - `plot_limiter_transfer.py` — offline limiter-transfer CSV → SVG/JSON.
- **Repository-root scripts referenced by tests** (outside the SDK package):
  `polarity_phase1.py`, `time_alignment_phase2.py`, `monitor_input_source.py`,
  `experiment5_gpio.py`, `test-all-modes.py`, `mode_switch.py`, and numerous
  historical analysis/capture scripts. They are not part of `zac009` /
  `zac009_sdk` import surface; several encode bench/diagnostic procedures
  and should be treated as reference tooling, not shipped SDK API.

## 3. Operations supported by the reference SDK and proposed Rust mapping

Proposed workspace crates (not yet implemented):

- **`zac009-protocol`** — pure frame/report codec, reassembly, XOR, padding,
  frame constants.
- **`zac009-transport`** — `DspTransport`/`ReportTransport` traits, session
  client, version gate, allowlists, Linux hidraw discovery/IO.
- **`zac009-core`** — evidence model, indexing normalization, typed codecs,
  dry-run planning, write gates, safety layer, backup/restore, preset diff,
  experiments plan builder.
- **`zac009-analysis`** — offline export validation, inspector,
  `peq_response` nominal model, reference-index/citation verifiers, offline
  plotting/signal tooling.
- **`zac009-simulator`** — `MockDsp`/`MockTransport`, fault injection,
  asynchronous EEPROM simulation, protocol log, optional Unicorn firmware
  harness integration.
- **`zac009-cli`** — `python3 -m zac009` equivalent argument parsing, output
  rendering, confirmation prompts, JSON mode.

Priority meanings: **P1** foundation required before any downstream work;
**P2** core product behavior needed for the first Rust SDK/CLI milestone;
**P3** offline/legacy/analysis and hardware transport completeness;
**P4** optional or historical tooling.

| Operation | Python reference entry point | Proposed Rust crate | Priority |
|---|---|---|---|
| Long-frame encode/decode, XOR, terminator, 64-byte report chunking | `zac009.frame.encode_frame`, `decode_frame`, `encode_reports`, `xor8`, `Frame` | `zac009-protocol` | P1 |
| Report reassembly + strict padding/size/echo validation | `zac009.frame.Reassembler`, `ReadOnlyClient.__read_fixed` | `zac009-protocol` / `zac009-transport` | P1 |
| Error taxonomy and session faults | `zac009_sdk.errors.*`, `zac009.frame.ProtocolError` | `zac009-protocol` / `zac009-core` | P1 |
| Transport abstractions (`ReportTransport`, `DspTransport`) | `zac009.client.Transport`, `zac009_sdk.transport` | `zac009-transport` | P1 |
| Version gate `MLPH-EV1.03`, allowlisted reads (G0/G1/G2, Bank04 0..9, Bank03 diagnostic) | `ReadOnlyClient`, `HidrawTransport`, `diagnostic_read_bank03_raw` | `zac009-transport` | P1 |
| Evidence vocabulary, field matrix, geometry/range constants, channel/lane normalization | `zac009.core` (`FIELD_EVIDENCE`, `evidence_of`, `normalize_channel`, `normalize_lanes`) | `zac009-core` | P1 |
| Validation policy: group/slot/block/record/payload and r33 conservative values | `validate_write_target`, `validate_payload_policy` | `zac009-core` | P1 |
| Read version/info/status/globals/master volume/source (read-only) | `ZAC009.version`, `info`, `status`, `read_globals*`, `master_volume`, `source` | `zac009-core` | P1 |
| Read channel snapshot + typed field getters | `Channel.read`, `get_enabled/polarity/gain/time_alignment/crossover/routing/eq/eq_typed` | `zac009-core` | P1 |
| PEQ/output/routing/crossover/time/global pure codecs and RMW patchers | `zac009_sdk.peq/output/routing/crossover/time_alignment/globals` | `zac009-core` | P2 |
| Typed PEQ settings/partial updates (`PEQBand`, `PEQSettings`, `PEQBandUpdate`) | `zac009_sdk.peq`, `ZAC009.set_eq_typed` | `zac009-core` | P2 |
| Dry-run byte-diff plan generation (no write frame) | `Channel._plan_and_write` dry-run branch, all `set_*` defaults, CLI dry-run | `zac009-core` | P2 |
| Write gates (`experimental` + `risk_acknowledged` + `confirm=True`) | `Channel._plan_and_write` real branch, `SafetyLayer._require_gate` | `zac009-core` | P2 |
| Safety backup, baseline assert, single write, ACK/readback, confined diff, unexpected-diff rollback, recovery plan | `SafetyLayer.backup/write_record/rollback/recovery_plan` | `zac009-core` | P2 |
| Backup snapshot/integrity and preset export/import/diff/rollback plans | `zac009_sdk.preset.*`, `BackupSnapshot`, `verify_backup_integrity` | `zac009-core` | P2 |
| Offline nominal PEQ response model (RBJ, octave→Q, assumption labels) | `zac009_sdk.peq_response.*` | `zac009-analysis` | P2 |
| In-memory mock device, mock transport, fault injection, EEPROM flush simulation, protocol log JSONL | `MockDsp`, `MockTransport`, `zac009_sdk.mock_dsp.demo` | `zac009-simulator` | P2 |
| CLI Core commands: info/status/source/backup/channel/rollback, JSON/text output, mock seeding | `zac009.__main__` facade commands | `zac009-cli` | P2 |
| Linux hidraw discovery (VID/PID/descriptors/serial) and strict report I/O | `zac009.hidraw.select_device`, `Hidraw` | `zac009-transport` | P3 |
| Legacy read-only commands `version` / `export` (15 blocks + manifest) | `zac009.export.export_banks`, CLI | `zac009-analysis` / `zac009-cli` | P3 |
| Offline export validation and inspector (`analyze` / `inspect`) | `zac009.analysis.analyze_export`, `zac009.inspector.*` | `zac009-analysis` / `zac009-cli` | P3 |
| Experimental test-plan builder (8 plans, exact diffs) | `zac009_sdk.experiments.build_plan/validate_plan` | `zac009-core` / `zac009-analysis` | P3 |
| Citation verifiers and static reference index (`--check`) | `python-zac009/tools/verify_*.py`, `build_reference_index.py` | `zac009-analysis` | P3 |
| Synthetic validation signal generator and limiter-transfer plot | `tools/generate_polarity_phase_limiter_signals.py`, `plot_limiter_transfer.py` | `zac009-analysis` | P4 |
| Optional Unicorn firmware-path regression harness | `tools/mcu_a1_offline_emulator.py`, `tests/test_mcu_a1_forwarding.py` | `zac009-simulator` (optional) | P4 |
| Historical bench/capture scripts and root phase tools | `polarity_phase1.py`, `time_alignment_phase2.py`, `monitor_input_source.py`, `experiment5_gpio.py`, etc. | reference only / `zac009-analysis` | P4 |

## 4. Evidence limits and classifications encoded in code/docs

### 4.1 Core vocabulary and legacy confidence mapping

Core SDK `zac009.core.EVIDENCE_LEVELS` (spec vocabulary, never upgrades legacy
labels):

| Core level | Meaning | Encoded use |
|---|---|---|
| `VERIFIED_STATIC` | Proven from firmware image or peer application code | USB/frame/protocol constants, G0 flags, G1 gate, source default `0x04` static, layout/geometry; emulator/logic not hardware behavior |
| `VERIFIED_RUNTIME` | Bench-verified on reference unit for listed values/output/conditions only | TEST-001..015, polarity, time alignment, PEQ H3 r17, master volume H8 etc. |
| `INFERRED` | Derived from experiment/data; strong but not exact | PEQ numerical encodings, time alignment `raw/48000`, HPF filter code, lane semantics, routing summing, nominal PEQ model |
| `UNKNOWN` | No verified meaning; preserved by RMW and never auto-written | r31[6]/r31[7], r32 type codes/LPF filter code, r34/r35/r36, unknown globals, Bank03 semantics, limiter enable/semantics |

Legacy `zac009_sdk.metadata` confidence strings (preserved verbatim in
`ParamValue`/`ParamMeta`, never promoted by the facade). `normalize_confidence`
matches substrings in this precedence order: `unverified-peer` →
`unverified-data` → `verified-dynamic-offline` → `verified-static`/`verified` →
fallback `unverified-data`.

| Legacy string | Core-equivalent migration reading | Notes |
|---|---|---|
| `verified-static` | `VERIFIED_STATIC` | Layout/address facts; e.g. `G0.mode`, `G0.flags`, `G1.gate` |
| `verified-dynamic-offline` | **No 1:1 core level (unused)** | 0 fields in `parameter-map.json`; do not auto-promote to `VERIFIED_RUNTIME`; if encountered, preserve as legacy-only / conservative until spec re-evaluation |
| `unverified-data` | Closest to `UNKNOWN`; may become `INFERRED` only when a specific Core field basis says so | Data-based candidate (e.g. `eq.q`, `r33.lane`, r34/r35/r36) |
| `unverified-peer` | Closest to `UNKNOWN`; Core fields may separately carry `INFERRED` or `VERIFIED_RUNTIME` bases | DCP680 static candidate or peer-only semantics, not proven on ZAC (e.g. `eq.freq`, `eq.gain`, r31/r32 fields) |

There is no automatic legacy→core conversion; `Channel`/`ZAC009` decoders add
explicit spec-level `evidence`/`classification`/`verified_scope` fields from
`FIELD_EVIDENCE` while leaving legacy confidence untouched.

### 4.2 Geometry and protocol limits

- Firmware `MLPH-EV1.03`; USB HID `0483:5750`, `bcdDevice 0200`, product
  `Audio_Equipment`, 64-byte reports without report ID, sync
  `77 77 77 EE`, XOR over `[4, 14+N)`, terminator `AA`.
- Bank04: 10 blocks × 296 B = 37 records × 8 B (`r00..r36`); public channels
  `1..10`/`H1..H10` ↔ internal blocks `0..9` (`public-1`); block 10 rejected.
  Bank03: 5 × 288 B, diagnostic read only, never sent to peer, no write API.
- Globals: G0/G1/G2 = 24 B via `A2/09/02,05,06`.
- Slot-0 write persistence caveat: writes may flush to EEPROM asynchronously;
  RAM readback does not prove persistence; `persisted_verified=false` on every
  result/report. Never describe slot-0 writes as RAM-only or persistence-proven.
- No factory reset, firmware update, mode switch, source switch, global
  (G0/G1/G2) write, Bank03 write, or limiter API exists in Core SDK v0.1.

### 4.3 Field-level evidence limits encoded in `FIELD_EVIDENCE`/code

- **`r31+0` enable/mute** — `VERIFIED_RUNTIME`, TEST-008A on H8 only: `0x00`
  silent/disabled, `0x01` audio restored; other values/outputs `UNKNOWN`;
  API accepts bool only.
- **`r31+1` polarity** — `VERIFIED_RUNTIME` on H3 block 2 record `0x1F`
  (`block offset 0xF9`, `r31[1]`): A/B/A 2026-12-26, raw `0x00` Normal /
  `0x01` Reverse (waveform inversion), write block SHA
  `3b0499a7edfdb96de9a9848b1a55d7eb181e53be363e3f3a20230ef8516d3a2a`,
  restore baseline SHA
  `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`, H1 block
  unchanged. Other raw values, other outputs, continuous phase/degrees,
  quantitative phase/amplitude, and persistence are `UNKNOWN`. API accepts
  bool only; no phase/degree write path.
- **`r31+2..3` gain** — `VERIFIED_RUNTIME`, TEST-006 on H8: u16 LE,
  `gain_db = (raw - 600) / 10`, raw `480..600` (−12.0..0.0 dB), deviation
  < 0.1 dB; raw >600, raw <480, other outputs `UNKNOWN` and rejected by core.
- **`r31+4..5` time alignment** — functional delay `VERIFIED_RUNTIME` on H3
  block 2 record `0x1F` for tested raw `0/5/10/20` (write/readback byte
  verified; raw 20 burst ~400 µs observed at coarse scope resolution; raw 0
  restore simultaneous). Numerical encoding `delay_seconds = raw / 48000`
  (`20.833 µs/unit`) is `INFERRED`; internal DSP sample rate, maximum
  supported delay, independent burst repeatability, other outputs/values and
  EEPROM persistence are `UNKNOWN`. u16 `0..65535` is transport only, not a
  safe write range; default writes accept only `0/5/10/20` unless
  `allow_unverified=True` (explicit) / Python helper conversions.
- **`r31+6` eq_on byte** — `UNKNOWN`: DCP680 EQ on/off label only; TEST-011
  showed no observable amplitude change at tested points; explicitly **not**
  an EQ bypass/enable; preserved byte-for-byte by RMW. **`r31+7` eq_preset**
  — `UNKNOWN` candidate; preserved.
- **`r32` crossover** — `+0..1` HPF Hz `VERIFIED_RUNTIME` (TEST-002, H8:
  60/1000 Hz tested); `+4..5` LPF Hz `VERIFIED_RUNTIME` (TEST-001, H8:
  16000/100 Hz tested); API accepts integer Hz `1..20000`, no slope/dB/oct
  claim. `+2` HPF type code `UNKNOWN`; `+3` HPF filter code `INFERRED` from
  TEST-003 user follow-up (`0x01→0x03` steeper transition, ~7.5 dB at 750 Hz
  after noise-floor estimation; nominal dB/oct, family/order `UNKNOWN`, not in
  committed TEST-003 report); `+6` LPF type code `UNKNOWN`; `+7` LPF filter
  code `UNKNOWN` (mode selector absent from record). All code bytes preserved
  by RMW; DCP sanitize helper is candidate-only and never auto-applied.
- **`r33` routing** — `VERIFIED_RUNTIME` write path on H8 (TEST-004/TEST-005),
  8 lanes; conservative API accepts only `0x00` off / `0x64` on; other values
  (0..100) only via explicit experimental flag. Lane semantics `INFERRED`
  (mode 0x04 listening: even lanes Left, odd Right, H9 sub band; 4 co-phased
  lanes ≈ +12 dB; no physical connector names; no claim for all conditions).
- **`r00..r30` PEQ** — field functionality `VERIFIED_RUNTIME` **only on H3
  Bank04 block 2 record r17**:
  - frequency tested raw `775`/`1250` Hz (TEST-013; B−A1 normalized
    `+1.8277@500`, `+3.1482@775`, `-3.1482@1250`, `-1.4876@2000` dB; nominal
    RMS residual `0.2882` dB; A2−A1 max `0.1066` dB; S4−S0 max `0.1028` dB);
  - gain tested raw `593`/`540` (TEST-010/012/013; center attenuation
    `-5.1068` dB vs nominal `-5.3` dB for raw 593→540);
  - bandwidth tested raw `112`/`224` (TEST-012; B−A1 normalized
    `-1.8659@500`, `0.0000@775`, `-1.8748@1250` dB; octave model nominal RMS
    `0.0882` dB; direct `Q=raw/100` contradicted at RMS `2.9070` dB).
  - Encodings `INFERRED`: frequency raw u16 LE as Hz; gain
    `db = raw*0.1 - 60.0` (raw 600 ≈ 0 dB); bandwidth octave candidate
    `oct = raw*0.01 + 0.05` (`HYPOTHESIS_STRONGLY_SUPPORTED`, raw 112→1.17 Oct,
    224→2.29 Oct).
  - Limits: u16 transport `0..65535` is not a hardware operating range;
    static ISO candidate `20..20000` Hz is not all runtime-verified; software
    sanity ranges (gain raw `0..1200`, bandwidth raw `0..1000`) are not
    hardware windows; all 310 bands/channels not independently verified;
    `+6..7` unknown pad preserved; `r31[6]` not bypass; `persisted_verified=false`.
- **`r34` / `r35` / `r36`** — `UNKNOWN` at the MCU (no consumer/clamp/scale);
  peer candidate names only; never written by Core SDK, preserved by RMW. No
  limiter auto-write or bypass/enable API exists. TEST-014/015 established
  only `VERIFIED_RUNTIME` execution/restore and a scope-limited conditional
  negative: r35 word0 raw `420→200` and `420→100` on H3 block 2 changed only
  `0x118..0x119`, ACK/readback/restore verified (`a4013800f4010001` baseline,
  block SHA `b5bd743a…a9165f`; raw200 SHA `fb8310b1…a7eb7`; raw100 SHA
  `3a67d72c…654930`), but no measurable independent H3 limiting was observed
  under the tested 1 kHz/40–80% conditions; r35 word0 semantics, limiter
  activation/enable bit, other channels/ranges/frequencies, and persistence
  remain `UNKNOWN`.
- **Globals** — G0[0] source/mode byte label `UNKNOWN` (factory default
  `0x04` `VERIFIED_STATIC`; bench correlation `0x02` with Bluetooth connected;
  never name 0x02/0x04 as Bluetooth/RCA; read-only, no switching API).
  G0[2] flags `VERIFIED_STATIC` (bit0 boot/restore, bit1 mirrors peer status).
  G1[0..1] master volume `VERIFIED_RUNTIME` on H8 only, TEST-009 raw 48..66
  (raw 66 = 0 dB, approximation `raw-66`, max absolute deviation 0.32 dB at
  raw 48, per-step slope deviation ≤0.06 dB/step; whole range/raw<48/>66/all
  outputs `UNKNOWN`); read-only in Core SDK, bench `A1/09/05` not exposed.
  G1[6] gate `VERIFIED_STATIC`, never write. Other G0/G1/G2 bytes `UNKNOWN`.
- **Bank03** — geometry/layout data-based/unverified; diagnostic read only,
  excluded from default pipeline, group-3 writes raise `Bank03ControlError`.
- **Mock/emulator limits** — `MockDsp` is protocol/state simulation only, not
  DSP audio evidence; simulates async EEPROM flush and faults. Unicorn
  harness is `OFFLINE_EMULATED` (limited): stubs USB ACK builder, EEPROM page
  write, preset probe, USART2 status; cannot prove physical wiring, DSP
  acceptance, wire ACK bytes, scheduling, or persistence.
- **Nominal PEQ response model** — `INFERRED_NOMINAL_MODEL`: standard RBJ
  peaking biquad, `Q = sqrt(2**N)/(2**N-1)`, assumed `fs=48000 Hz`; not
  calibrated hardware fact.

## 5. Baseline tests actually run in this worktree

### 5.1 Full discover command (requested baseline)

```
PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q
```

Actual result in this worktree:

```
Ran 165 tests in 17.060s
FAILED (failures=21, errors=11, skipped=8)
```

Verbose rerun (`-v`) reproduced the same outcome (`Ran 165 tests in 17.492s`,
`FAILED (failures=21, errors=11, skipped=8)`).

Why the result differs from the reported 308 OK baseline:
- Static test inventory is 308 test methods across 26 modules (AST count),
  matching the reported total, but the worktree lacks four gitignored files
  (`preset-mode4/bank-04.bin`, `python-zac009/export-01/bank-03.bin`,
  `python-zac009/export-01/bank-04.bin`, `python-zac009/export-01/all-banks.bin`).
- 10 test modules fail at import time (`ImportError`/`FileNotFoundError`):
  `test_core_facade`, `test_core_peq_typed`, `test_experiments`,
  `test_mock_dsp`, `test_safety`, `test_sdk_output_routing_crossover`,
  `test_sdk_peq`, `test_sdk_preset`, `test_sdk_transport` (all
  `preset-mode4/bank-04.bin`), and `test_time_alignment_phase2`
  (`python-zac009/export-01/bank-04.bin`).
- 1 `setUpClass` error: `test_limiter_verifier` (`pinned artifact missing:
  python-zac009/export-01/bank-04.bin`).
- 21 failures: `test_time_alignment_verifier` verifier assertions fail because
  pinned sources `export-01/bank-04.bin`, `export-01/bank-03.bin`, and
  `preset-mode4/bank-04.bin` are missing (`B-028-*`, `B-029-*`, `B-030-*`,
  `B-031-*`, `B-032-*`, `B-033`, `B-034-*`, `B-043`, `B-PIN-12/13`).
- No source or test file was altered to work around these missing fixtures.

### 5.2 Unaffected-module subset (sanity check)

```
cd python-zac009/tests && PYTHONPATH=.. python3 -m unittest \
  test_client_write test_core_cli test_core_import_contract \
  test_experiment5_gpio test_inspector test_mcu_a1_forwarding \
  test_monitor_input_source test_polarity_phase1 \
  test_polarity_phase_limiter test_reference_index test_sdk_metadata \
  test_sdk_peq_response test_sdk_time_globals test_zac009 -q
```

Actual result:

```
Ran 125 tests in 10.361s
OK (skipped=8)
```

Skips and visible reasons:
1. `test_inspector.InspectTests.test_fallback_fixture_and_separation_on_partial` — `pinned workspace flash not distributed with package`
2. `test_inspector.InspectTests.test_fixture_matches_original_capture_bytes` — `owner snapshot not distributed`
3–7. Five `test_mcu_a1_forwarding.TestMcuA1ForwardingOffline` tests — `unicorn optional dependency not installed`
8. `test_zac009.Export.test_pinned_defaults` — `optional original firmware is not distributed with library`

### 5.3 Compile check

```
PYTHONPATH=python-zac009 python3 -m compileall -q \
  python-zac009/zac009 python-zac009/zac009_sdk \
  python-zac009/tests python-zac009/examples
```

Exit 0 (no syntax errors).

### 5.4 Environment limitation note

The brief's "scratch Unicorn venv gave OK (skipped 2)" could not be verified:
no `unicorn` package is installed in the default environment and no scratch
venv is present in this worktree. With Unicorn available, 5 additional tests
could run, but the missing gitignored fixtures would still block the same
modules/verifiers.

## 6. Migration risks and blockers

1. **Blocking for full test baseline:** restore the gitignored snapshot assets
   (`python-zac009/export-01/*`, `preset-mode4/bank-04.bin`) or add a tracked
   fixture-provisioning step before re-running the 308-test baseline. Their
   documented SHA-256 values are in `fixtures/manifest.json`
   (`missing_in_worktree`) for verification once provisioned.
2. **Optional Unicorn harness:** not runnable in this worktree until
   `unicorn==2.1.4` is present in an isolated environment; keep the Rust
   simulator independent of Unicorn.
3. **No hardware validation:** all runtime claims remain scoped to the
   existing bench reports/reference unit; ES/EEPROM persistence remains
   `persisted_verified=false`; no hardware validation or new limiter/unknown
   bypass behavior may be claimed by this audit or migration.
4. **Evidence labeling:** preserve the four core levels and the legacy
   confidence strings; never auto-upgrade legacy `unverified-*` labels, and
   keep `UNKNOWN` bytes preserved by RMW.
