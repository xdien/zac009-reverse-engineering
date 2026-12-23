# ZAC-009 Core SDK v0.1 — Test Report

**Date:** 2026-12-23
**Scope:** Core SDK v0.1 (`zac009/core.py` facade, `zac009/__main__.py` CLI,
`zac009_sdk` integration, offline tests and examples).
**Environment:** fully offline, Python 3.14.9 stdlib only, in-memory `MockDsp` /
`MockTransport`; **no hardware was opened, no USB/HID/UART command was sent, no
flash/reset/preset change was performed.** All code paths that could touch a
real device (`Hidraw`, `ZAC009.connect`) are never imported or called by the
offline test suite or the examples.

## 1. Commands and results actually executed

| Command | Result |
|---|---|
| `cd python-zac009 && python3 -m unittest discover tests` | **Ran 146 tests in 7.867s — OK (skipped=2)** |
| `cd python-zac009/tests && PYTHONPATH=.. python3 -m unittest test_client_write test_experiments test_inspector test_mock_dsp test_safety test_sdk_metadata test_sdk_output_routing_crossover test_sdk_peq test_sdk_preset test_sdk_time_globals test_sdk_transport test_zac009` | **Ran 96 tests in 0.604s — OK (skipped=2)** (12 baseline modules; 95 pre-existing + 1 new safety rollback-version test) |
| `PYTHONPYCACHEPREFIX=<scratch>/pycache python3 -m compileall -q zac009 zac009_sdk tests examples` | exit 0, clean |
| `python3 examples/01_read_status.py` | exit 0 (mock read-only tour) |
| `python3 examples/02_dry_run_changes.py` | exit 0 (`OK: no write frame was sent; mock bank unchanged.`) |
| `python3 examples/03_mock_apply_rollback.py` | exit 0 (`OK: mock write, readback and rollback verified; no hardware touched.`) |
| `bash examples/04_cli_walkthrough.sh` | exit 0 (`OK: mock CLI walkthrough completed; no hardware opened.`) |
| `grep -n "Hidraw\|ZAC009.connect\|open(" tests/test_core_*.py` | no matches (new tests never open a device) |

The two skipped tests are the existing firmware-fixture tests:
`test_inspector.InspectTests.test_fallback_fixture_and_separation_on_partial`
and `test_zac009.Export.test_pinned_defaults` (original 64 KiB firmware image
is not distributed with the package).

## 2. Test inventory (146 tests, 15 modules)

| Test module | Tests | Focus |
|---|---:|---|
| `test_zac009.py` | 14 | baseline frame/client/hidraw/export contract |
| `test_inspector.py` | 6 | offline inspector on validated export |
| `test_client_write.py` | 4 | `Client.write_record` / `read_global` ACK, echo, XOR, padding, fault handling |
| `test_sdk_metadata.py` | 7 | legacy parameter map metadata/confidence |
| `test_sdk_peq.py` | 6 | PEQ codecs and record patching |
| `test_sdk_output_routing_crossover.py` | 10 | r31/r32/r33 codecs and patch functions |
| `test_sdk_time_globals.py` | 7 | time alignment + G0/G1/G2 codecs |
| `test_sdk_preset.py` | 5 | backup/restore pure helpers |
| `test_sdk_transport.py` | 4 | transport protocol framing |
| `test_mock_dsp.py` | 13 | in-memory device behavior and faults |
| `test_safety.py` | 14 | Experimental gate, backup, verified write, rollback, diagnostics, new backup-version mismatch rejection |
| `test_experiments.py` | 6 | experimental workflow helpers |
| `test_core_import_contract.py` | 8 | lazy import contract and subprocess import orders |
| `test_core_facade.py` | 31 | public `ZAC009` facade: indexing, read codecs, evidence labels, dry-run, write gates, RMW, safety regression, set_eq per-field basis |
| `test_core_cli.py` | 11 | CLI read commands, channel writes/dry-run/confirmation, backup, rollback, version-mismatch refusal |
| **Total** | **146** | 15 modules (96 in the 12 baseline modules + 50 in the 3 new Core SDK modules) |

## 3. What the new Core SDK v0.1 tests cover

- **Import safety:** plain `import zac009` keeps `zac009_sdk` and `zac009.core`
  out of `sys.modules`; all tested import orders resolve
  `APP_VERSION == b'MLPH-EV1.03'`; `zac009_sdk -> zac009` remains one-way.
- **Indexing:** public channels `1..10`/`H1..H10` → internal blocks `0..9`;
  rejection of `0`, `11+`, `'H0'`, `'H11'`, bools, floats, internal block `10`;
  lane `0..7` uniqueness; EQ band `0..30`.
- **Evidence vocabulary:** only `VERIFIED_STATIC` / `VERIFIED_RUNTIME` /
  `INFERRED` / `UNKNOWN`; legacy `zac009_sdk.metadata` confidence values are
  unchanged; out-of-window gain/master-volume readings carry
  `in_verified_window=False`; G0/G1 unknown bytes carry explicit `UNKNOWN`
  evidence labels; `source.g0_0` stays `UNKNOWN` with no switching API.
- **Parameter codecs:** enable `0/1`, gain uint16 LE verified window
  `raw 480..600`, master volume `raw` vs `raw−66` with step note, HPF/LPF Hz
  with filter-code bytes preserved, r33 only `0x00`/`0x64`, PEQ freq/gain/band
  patch with unknown `+6..7` preserved, and `set_eq` returning the basis of the
  actually patched field(s) only.
- **Unknown-byte preservation (RMW):** crafted non-zero polarity, time
  alignment, EQ on/preset, filter codes, EQ pad, r34/r35/r36 and r36 name are
  byte-identical after r31/r32/r33/EQ writes.
- **Dry-run:** every setter defaults to dry-run; a `RaiseOnWrite` transport
  proves `write_record` is never called and the mock bank is unchanged.
- **Write gates:** real write requires `dry_run=False` + `confirm=True` and
  instance `experimental=True` + `risk_acknowledged=True`; validation errors
  occur before any I/O.
- **SafetyLayer regression:** rollback of 3 differing records in one block,
  scoped rollback, strict mismatch recovery, and rollback refusal when the
  backup firmware version differs from the live device.
- **CLI:** `info`, `status`, `source`, `backup`, `channel show`,
  `gain/mute/unmute/crossover/routing/eq` dry-run plans, `--apply --confirm`
  gating, no `0xa1` write frames in dry-run mock log, forbidden commands
  absent, rollback from backup with tamper and version-mismatch refusal.

## 4. Hardware-limit coverage

No test or example opens a real device. The following are explicitly **not**
covered by automated tests and remain bench/hardware-validation items:

- Real `ZAC009.connect()` / `Hidraw` enumeration and live I/O timing.
- EEPROM persistence of slot-0 writes (asynchronous flush; RAM readback only,
  `persisted_verified=False`).
- Source switching / mode switching / global writes / Bank03 writes / factory
  reset / firmware update — intentionally absent from Core SDK v0.1.
- Output behaviors outside H8 and values outside the verified windows; see
  `docs/experimental-evidence-summary.md` and `docs/field-evidence-matrix.md`.

## 5. Relationship to the pre-Core-SDK baseline

Baseline at commit `fe7d67b` (before the facade/CLI commits): 12 modules, 95
tests, OK (skipped=2). Current tree: 15 modules, 146 tests, OK (skipped=2). The
12 original test modules were not weakened; the only shared-code change outside
the new modules is the `SafetyLayer._rollback_one_record` `expected_block` fix
plus the new backup-version comparison in `SafetyLayer.rollback`, both covered
by regression tests.
