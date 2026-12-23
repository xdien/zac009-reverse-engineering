# TEST-003 — HPF filter-code validation (r32+3: 0x01 → 0x03)

- Timestamp UTC: `2026-12-23T11:22:40Z`
- Device: HID `0483:5750`, serial `497521743638`, `/dev/hidraw4` (dynamic select)
- Firmware: `MLPH-EV1.03`
- Source/mode: kept unchanged; G0 before/after = `04 00 03 00 00 00 00 00` (unchanged)
- Bank 04 block 7 before: 296 B, SHA-256 `84d3aef25e8592de5574d7b5125c3f99d5d23538776e27916d197a1df4facebb`
- Verified r32 before: `E8 03 00 01 80 3E 00 01` (HPF 1000 Hz, LPF 16000 Hz, byte r32+3 = `0x01`)
- Backup (remote): `/home/xdien/workspaces/dsp-zac009/test-003-backup-20261223T112240Z`
- Backup (local copy): `/home/xdien/.hermes/cache/scratch/zac009/test-003-backup-20261223T112240Z`

## Intent

Change only byte at block offset `0x103` (r32+3) from `0x01` to `0x03`. Do not assign slope/order/type/Q meaning until measurement is compared.

## Write request (single A1 frame; no retry)

- slot `0`, group `0x04`, block `0x07`, record `0x20`, N `8`
- Original r32: `E8 03 00 01 80 3E 00 01`
- New r32: `E8 03 00 03 80 3E 00 01`
- XOR checksum: `DC`

```
TX_FRAME (24 B)
77 77 77 EE A1 01 00 04 07 20 00 00 08 00 E8 03 00 03 80 3E 00 01 DC AA

TX_REPORT (64 B)
77 77 77 EE A1 01 00 04 07 20 00 00 08 00 E8 03 00 03 80 3E 00 01 DC AA 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
```

## ACK response (single report)

- Type `0x51` ACK; echo `01 00 04 07 20 00 00`; payload length `0`; XOR `0x73`; terminator `AA`; padding 16..63 zero.

```
RX_ACK_REPORT (64 B)
77 77 77 EE 51 01 00 04 07 20 00 00 00 00 73 AA 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
```

## Readback (all 296 bytes, selector `0x77`)

- Readback first report: `77 77 77 EE 53 01 00 04 07 77 00 00 28 01 14 00`
- After SHA-256: `7dc253b74b70a772c533f6bd6b0e36b93008d2a8f09db7bb9b57a296d70f033d`
- After r32: `E8 03 00 03 80 3E 00 01`
- Diff count: **1**
  - `0x103`: `0x01 → 0x03`
- No other byte changed. G0 unchanged `04 00 03 00 00 00 00 00`.

## Baseline measurements — Filter 01 (user-reported, oscilloscope DSO2512G, H8+ vs GND, high noise floor, not direct differential across speaker)

HPF 1000 Hz, LPF 16000 Hz.

| Frequency | RMS |
|---|---|
| Silence | 160 mV |
| 250 Hz | 160 mV |
| 500 Hz | 165 mV |
| 1000 Hz | 275 mV |
| 2000 Hz | 329 mV |
| 4000 Hz | 285 mV |

Filter 03 measurement pending; no interpretation assigned yet.

## Current state

- **Only `r32+3` is now `0x03`**; all other block 7 bytes unchanged.
- **No rollback executed.** Waiting for user's Filter 03 oscilloscope measurements.
- No mode/source change, no other write, no reset/flash/direct EEPROM write, no retry.

## Prepared rollback (execute only after explicit confirmation)

- Payload: `E8 03 00 01 80 3E 00 01`
- Planned frame (not sent):

```
77 77 77 EE A1 01 00 04 07 20 00 00 08 00 E8 03 00 01 80 3E 00 01 DE AA
```

After confirmation: single A1 slot0/group4/block7/record0x20 write, verify ACK/echo/XOR, read back all 296 bytes; require `0x103: 03→01`, SHA-256 back to `84d3aef25e8592de5574d7b5125c3f99d5d23538776e27916d197a1df4facebb`.

## Rollback executed after user confirmation — verified

- Timestamp UTC: `2026-12-23T11:27:24Z`
- G0 before/after rollback: `02 00 03 00 00 00 00 00` (unchanged; note G0 at TEST-003 write time was `04 00 03 00 00 00 00 00`)
- TX A1 rollback frame: `77 77 77 EE A1 01 00 04 07 20 00 00 08 00 E8 03 00 01 80 3E 00 01 DE AA`
- RX ACK `0x51`: `77 77 77 EE 51 01 00 04 07 20 00 00 00 00 73 AA` (echo/length/XOR `0x73`/AA/padding validated)
- Before rollback SHA-256: `7dc253b74b70a772c533f6bd6b0e36b93008d2a8f09db7bb9b57a296d70f033d`
- After rollback SHA-256: `84d3aef25e8592de5574d7b5125c3f99d5d23538776e27916d197a1df4facebb`
- Diff vs before rollback: exactly 1 byte — `0x103: 0x03 → 0x01`
- `r32` restored: `E8 03 00 01 80 3E 00 01` (HPF 1000 Hz kept; LPF 16000 Hz kept; filter code restored to 01)
- Full 296-byte block byte-identical to TEST-002 after-state (`MATCHES_TARGET_T002_STATE True`).
- Rollback artifacts: `/home/xdien/.hermes/cache/scratch/zac009/test-003-rollback-20261223T112724Z` (remote: `/home/xdien/workspaces/dsp-zac009/test-003-rollback-20261223T112724Z`).
- No other parameters changed; no retry performed.
