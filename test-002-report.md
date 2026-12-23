# TEST-002 — HPF validation report

- Timestamp UTC: `2026-12-23T10:42:04Z`
- Device: HID `0483:5750`, serial `497521743638`, `/dev/hidraw4` (dynamic select)
- Firmware: `MLPH-EV1.03`
- Bluetooth/source: kept connected/unchanged; G0 before = `02 00 03 00 00 00 00 00`, G0 after = same.
- Bank 04 block 7 before: 296 B, SHA-256 `f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4`
- Baseline r32 verified: `3C 00 00 01 80 3E 00 01` (HPF 60 Hz / type 0 / slope 1; LPF 16000 Hz / type 0 / slope 1)
- Backup (remote): `/home/xdien/workspaces/dsp-zac009/test-002-backup-20261223T104204Z`
- Backup (local copy): `/home/xdien/.hermes/cache/scratch/zac009/test-002-backup-20261223T104204Z`

## Write request (single A1 frame; no retry)

- slot `0`, group `0x04`, block `0x07`, record `0x20`, N `8`
- Original r32 payload: `3C 00 00 01 80 3E 00 01`
- New r32 payload: `E8 03 00 01 80 3E 00 01`
- XOR checksum: `DE`

```
TX_FRAME (24 B)
77 77 77 EE A1 01 00 04 07 20 00 00 08 00 E8 03 00 01 80 3E 00 01 DE AA

TX_REPORT (64 B)
77 77 77 EE A1 01 00 04 07 20 00 00 08 00 E8 03 00 01 80 3E 00 01 DE AA 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
```

## ACK response (single report)

- Type `0x51` ACK; echo `01 00 04 07 20 00 00`; payload length `0`; XOR `0x73`; terminator `AA`; padding 16..63 zero.

```
RX_ACK_REPORT (64 B)
77 77 77 EE 51 01 00 04 07 20 00 00 00 00 73 AA 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
```

## Readback (all 296 bytes, selector `0x77`)

- Readback response first report: `77 77 77 EE 53 01 00 04 07 77 00 00 28 01 14 00`
- After SHA-256: `84d3aef25e8592de5574d7b5125c3f99d5d23538776e27916d197a1df4facebb`
- After r32: `E8 03 00 01 80 3E 00 01`
- Diff count: **2**
  - `0x100`: `0x3C → 0xE8`
  - `0x101`: `0x00 → 0x03`
- No other byte changed. HPF = `0x03E8` = 1000 Hz; LPF = `0x3E80` = 16000 Hz unchanged.

## Current state

- LPF remains `80 3E` = 16000 Hz unchanged. Only HPF is now 1000 Hz (`E8 03`).
- **No rollback executed.** Waiting for manual audio validation.
- No mode switch, reset, flash, retry, or other write.

## Prepared rollback (execute only after explicit confirmation)

- Payload: `3C 00 00 01 80 3E 00 01`
- Planned frame (not sent):

```
77 77 77 EE A1 01 00 04 07 20 00 00 08 00 3C 00 00 01 80 3E 00 01 09 AA
```

After confirmation: single A1 slot0/group4/block7/record0x20 write, verify ACK/echo/XOR, read back all 296 bytes; require `0x100: E8→3C`, `0x101: 03→00`, SHA-256 back to `f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4`.
