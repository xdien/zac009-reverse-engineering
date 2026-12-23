# TEST-001 — H8 LPF validation report

- Timestamp UTC: `2026-12-23T10:31:27Z`
- Device: HID `0483:5750`, serial `497521743638`, `/dev/hidraw4` (dynamic select)
- Firmware: `MLPH-EV1.03`
- G0 before (verified): `04 00 03 00 00 00 00 00` → mode `0x04`
- Bank 04 block 7 before: 296 B, SHA-256 `f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4`
- Backup dir (remote): `/home/xdien/workspaces/dsp-zac009/test-001-backup-20261223T103127Z`
- Backup dir (local copy): `/home/xdien/.hermes/cache/scratch/zac009/test-001-backup-20261223T103127Z`

## Write request (single A1 frame; no retry)

- slot `0`, group `0x04`, block `0x07`, record `0x20`, N `8`
- Original r32 payload: `3C 00 00 01 80 3E 00 01`
- New r32 payload: `3C 00 00 01 64 00 00 01`
- XOR checksum: `D3`

```
TX_FRAME (24 B)
77 77 77 EE A1 01 00 04 07 20 00 00 08 00 3C 00 00 01 64 00 00 01 D3 AA

TX_REPORT (64 B)
77 77 77 EE A1 01 00 04 07 20 00 00 08 00 3C 00 00 01 64 00 00 01 D3 AA 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
```

## ACK response (single report)

- Type `0x51` ACK; echo `01 00 04 07 20 00 00` matches request response key; payload length `0`; XOR `0x73`; terminator `AA`; padding 16..63 all zero.

```
RX_ACK_REPORT (64 B)
77 77 77 EE 51 01 00 04 07 20 00 00 00 00 73 AA 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
```

## Readback (all 296 bytes, selector `0x77`)

- Readback response first report header: `77 77 77 EE 53 01 00 04 07 77 00 00 28 01 14 00` (length `0x0128` = 296)
- After SHA-256: `5d4ee4198ed3aabf44c7ac94830adfaefaca44a8d9df7d93aebb04c5dd6bf96d`
- After r32: `3C 00 00 01 64 00 00 01`
- Diff count: **2**
  - `0x104`: `0x80 → 0x64`
  - `0x105`: `0x3E → 0x00`
- No other byte in block 7 changed. G0 re-read after: `04 00 03 00 00 00 00 00` (mode `0x04` unchanged).

## Current state

- LPF frequency changed from `0x3E80` = 16000 Hz to `0x0064` = 100 Hz; all other parameters untouched.
- **No rollback executed.** Waiting for manual audio testing.
- No mode switch, reset, flash, retry, or other write performed.

## Prepared rollback (execute only after explicit confirmation)

- Payload: `3C 00 00 01 80 3E 00 01`
- Planned frame (not sent):

```
77 77 77 EE A1 01 00 04 07 20 00 00 08 00 3C 00 00 01 80 3E 00 01 09 AA
```

After explicit confirmation: send once via A1 slot0/group4/block7/record0x20, verify ACK/checksum/echo, read back all 296 bytes, require exactly `0x104: 0x64→0x80`, `0x105: 0x00→0x3E`, SHA-256 back to `f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4`.

## Rollback executed after user confirmation — verified

- Timestamp UTC: `2026-12-23T10:39:37Z`
- G0 before/after rollback: `02 00 03 00 00 00 00 00` (unchanged; Bluetooth on)
- Current block before rollback SHA-256: `5d4ee4198ed3aabf44c7ac94830adfaefaca44a8d9df7d93aebb04c5dd6bf96d`
- TX A1 rollback frame: `77 77 77 EE A1 01 00 04 07 20 00 00 08 00 3C 00 00 01 80 3E 00 01 09 AA`
- RX ACK `0x51`: `77 77 77 EE 51 01 00 04 07 20 00 00 00 00 73 AA` (echo/length/XOR `0x73`/AA/padding validated)
- After SHA-256: `f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4`
- Diff vs before rollback: exactly 2 bytes — `0x104: 0x64→0x80`, `0x105: 0x00→0x3E`
- Full 296-byte block equals original backup (`MATCHES_ORIGINAL_BACKUP True`); r32 restored to `3C 00 00 01 80 3E 00 01`.
- Rollback artifacts: `/home/xdien/.hermes/cache/scratch/zac009/test-001-rollback-20261223T103937Z` (remote: `/home/xdien/workspaces/dsp-zac009/test-001-rollback-20261223T103937Z`).
- No other parameters changed; no retry performed.
