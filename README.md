# ZAC-009 DSP Reverse Engineering Project

This repository contains tools, analysis, and reports for reverse engineering the ZAC-009 DSP amplifier firmware and protocol, and the in-progress original **ZAC Studio** application.

## ZAC Studio (Tauri Phase 0–6 + Qt/QML Q0/Q1)

- Roadmap, ADRs and phase task board: `docs/architecture/`
- Rust workspace: `zac009-protocol`, `zac009-transport`, `zac009-core`,
  `zac009-simulator`, `zac009-analysis`, `zac009-usb`, `zac009-cli`,
  `zac009-qtbridge` (shared offline core for both frontends)
- Qt/QML workstation: `apps/studio-qt/` — Q0 read-only bridge (owner PASS),
  Q1 full draft-only tuning workbench RC (H2 `NOT_REQUESTED`; Q1-07
  remediation ready for independent re-review). Tauri studio retained
  unchanged under `apps/studio/`.
- Fixture provenance manifest: `fixtures/manifest.json`
- Offline CI equivalent: `./scripts/ci.sh` (no hardware/network)
- Reference Python SDK: `python-zac009/` (preserved; not modified by Phase 0)
- Current status: Phase 6 accepted; Qt/QML Q1 RC packaged on `feature/qt-qml-frontend` (see `docs/q1-handoff-report.md`); no hardware mutation authorized (H2 `NOT_REQUESTED`).

## Reverse-engineering Project Structure

- `python-zac009/` - Python library for ZAC-009 communication and analysis
  - `zac009/` - Core SDK v0.1 high-level `ZAC009` facade + CLI (`python3 -m zac009`)
  - `zac009_sdk/` - parameter codecs, SafetyLayer, MockDsp, preset helpers
  - `docs/` - protocol reference, experimental evidence summary, field evidence
    matrix, test report, Input Source backlog
  - `examples/` - offline mock examples (no hardware opened)
- `report/` - Static firmware analysis reports and decompiled code
- `verified-run/` - Reproducible analysis runs with evidence
- `i2c-analysis/` - I²C bus capture analysis
- `factory-reset-analysis/` - Factory reset command investigation
- `global-diagnostics/` - Global parameter diagnostics
- `h3-diagnosis/` - H3 output diagnosis

## Core SDK v0.1

Offline-first high-level API + CLI over the existing `python-zac009` packages:

```python
from zac009 import ZAC009

with ZAC009.mock() as dsp:          # in-memory mock; never opens hardware
    print(dsp.status())
    ch = dsp.channel(8)             # public H8 -> internal Bank04 block 7
    print(ch.get_gain())
    ch.set_gain(-6.0)               # dry-run default: planned diff only
```

Key documents:

- `python-zac009/README.md` - usage, indexing, safety rules, CLI
- `python-zac009/docs/protocol-reference.md` - updated protocol reference
- `python-zac009/docs/experimental-evidence-summary.md` - TEST-001..TEST-008A + Master Volume
- `python-zac009/docs/field-evidence-matrix.md` - VERIFIED/INFERRED/UNKNOWN field matrix
- `python-zac009/docs/test-report.md` - offline test report
- `python-zac009/docs/input-source-backlog.md` - read-only Input Source backlog
- `python-zac009/examples/` - runnable offline examples

Offline test suite: `cd python-zac009 && python3 -m unittest discover tests`.

## Key Files

- `test-all-modes.py` - Test all operating modes (0x00-0x05)
- `mode_switch.py` - Mode switching utility
- `backup_live.py` - Live backup tool
- `preset-analysis.md` - Detailed preset routing analysis
- `input/flash_64k.bin` - Firmware dump (64KB STM32 flash)

## Usage

### Install Dependencies

```bash
cd python-zac009
pip install -r requirements.txt
```

### Test All Modes

```bash
python3 test-all-modes.py --modes 00,01,03,05
```

### Export Preset Data

```bash
cd python-zac009
python3 -m zac009 export ./export-output
```

## Findings Summary

- **Mode 0x02**: Only H3 output active (PB9 GPIO set)
- **Mode 0x04**: H1, H2, H5, H6, H7 active (factory default routing)
- **Routing Matrix**: 8-lane mapping stored in preset block 0x04
- **Protocol**: USB HID with 0x77 0x77 0x77 0xEE header, XOR checksum

## Reports

- `preset-analysis.md` - Complete preset structure analysis
- `report/protocol.md` - USB HID protocol documentation
- `factory-reset-analysis/report.md` - Reset command investigation

## ZAC Studio local release candidate (Phase 6)

- User manual (install/extract/launch, simulator demo, preset backup/restore, troubleshooting):
  [`docs/user-manual.md`](docs/user-manual.md)
- Release report (Linux amd64 `.deb` hashes, build/smoke evidence, test counts, known limits):
  [`docs/release-report.md`](docs/release-report.md)
- Release-readiness audit: [`docs/architecture/phase-6-release-readiness.md`](docs/architecture/phase-6-release-readiness.md)
- Maintainer guide (repo map, firmware profiles/transports/verified fields, safety invariants, tests/CI, release checklist):
  [`docs/maintainer-guide.md`](docs/maintainer-guide.md)

The P6-02 candidate is a local, unsigned, simulator-only Linux build.
It is not published, tagged, or signed; Windows/macOS/Android/iOS and
real hardware remain untested/unsupported. Licence decision is pending.

## License

Reverse engineering for personal use and compatibility analysis.
