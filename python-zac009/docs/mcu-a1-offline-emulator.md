# MCU A1 forwarding — offline Unicorn regression harness

`tools/mcu_a1_offline_emulator.py` executes the real STM32 `MLPH-EV1.03`
instructions for the USB HID → A1 group-04 → USART2 path against the verified
flash/RAM snapshots. It is an **offline regression tool**, not a physical
STM32/DSP emulator.

## What is covered

- Ingress byte parser `0x08007D78` (64-byte HID report, source 0).
- Foreground dispatcher `0x080097A4` and XOR/AA validation `0x08005B2C`.
- A1 write handler `0x0800A1A0` and Bank04 RAM writes.
- 5A serializer `0x080098EC` → `0x08009A4C` → `0x08009E64`.
- Captured bytes written to the USART2 DR address `0x40004404`.
- r17 / r31 / r35 path equality and F-flag (`0x200001C1`) propagation.
- Exact TEST-014/015 block-2 r35 payloads and the 36-record bulk resend path.

Stubbed dependencies are listed in `docs/mcu-to-dsp-track-d-offline-emulation.md`:
USB ACK builder `0x0800982C`, EEPROM write `0x08006B48`, preset probe
`0x08007C34` (returns 1), USART2 SR (TC pre-set), no IRQs/DMA, no baud timing.

## Requirements

- Python 3.10+ (tested with Python 3.14)
- `unicorn==2.1.4` only for this optional harness; the Core SDK itself remains
  stdlib-only.
- Repository root as working directory (contains `verified-run/`).

Install in an isolated venv (never needed for normal SDK tests):

```bash
cd <repo-root>
python3 -m venv .venv-emulator
.venv-emulator/bin/pip install 'unicorn==2.1.4'
```

## Run

```bash
cd <repo-root>
PYTHONPATH=python-zac009 .venv-emulator/bin/python \
  python-zac009/tools/mcu_a1_offline_emulator.py \
  --out /tmp/zac009-mcu-emulator-results.json
```

Print a compact check of the regression suite:

```bash
cd <repo-root>
PYTHONPATH=python-zac009 .venv-emulator/bin/python \
  python-zac009/tests/test_mcu_a1_forwarding.py -v
```

Expected: `Ran 5 tests ... OK`. The five tests assert input hashes, exact
r17/r31/r35 frames, block-2 RAM writes at `0x2000110E`, and the F-flag path.

## Inputs

| File | Role |
|---|---|
| `verified-run/input/flash_64k.bin` | STM32 firmware, SHA-256 `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386` |
| `verified-run/evidence/app_init_ram.bin` | initial 0x5000-byte RAM snapshot, SHA-256 `1c133769bcfd41b77d097dd8124a4415c53936f8106e0f442eba404622882642` |

The harness does **not** prove physical USART2 wiring, DSP acceptance, ACK
bytes on the wire, EEPROM persistence, or power-cycle behavior. Those remain
`UNKNOWN` / `OFFLINE_EMULATED` limits documented in the Track D report.

## Provenance

Copied from the verified scratch harness after cross-review and committed
alongside `python-zac009/tests/test_mcu_a1_forwarding.py`. The original
track report is `mcu-to-dsp-track-d-offline-emulation.md`.
