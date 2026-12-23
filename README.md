# ZAC-009 DSP Reverse Engineering Project

This repository contains tools, analysis, and reports for reverse engineering the ZAC-009 DSP amplifier firmware and protocol.

## Project Structure

- `python-zac009/` - Python library for ZAC-009 communication and analysis
- `report/` - Static firmware analysis reports and decompiled code
- `verified-run/` - Reproducible analysis runs with evidence
- `i2c-analysis/` - I²C bus capture analysis
- `factory-reset-analysis/` - Factory reset command investigation
- `global-diagnostics/` - Global parameter diagnostics
- `h3-diagnosis/` - H3 output diagnosis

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

## License

Reverse engineering for personal use and compatibility analysis.
