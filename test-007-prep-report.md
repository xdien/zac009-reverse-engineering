# TEST-007 — Preparation and E0 baseline state

- Timestamp UTC: `2026-12-23T13:39:55Z`
- Artifact directory: `test-007-prep-20261223T133955Z`
- Firmware: `MLPH-EV1.03`
- Target: Bank 04 block 7 (H8); future EQ write record `0x13` (r19), 8 bytes.

## Preflight and backup

- Backup: `bank04_block7_before.bin` (296 B), `globals_before.json`.
- Globals before/after (unchanged):
  - G0 (`09/02`): `02 00 03 00 00 00 00 00`
  - G1 (`09/05`): `42 00 19 00 00 32 01 00`
  - G2 (`09/06`): `06 0C 0F 12 16 17 00 00`
- r19 at offset `0x98`: `40 06 58 02 70 00 00 00` — matches required baseline.
  - Candidate decode: frequency raw `1600`, gain raw `600`, Q raw `112`, bytes 6–7 zero.
- r32: `3C 00 00 01 80 3E 00 01` (full-range).
- r33: `64 00 00 00 00 00 00 00` (lane 0).
- r34: `04 00 38 00 F4 01 01 00`; r35: `A4 01 38 00 F4 01 00 01`.
- Before SHA-256: `ae923d72f1d83ec3810f0d28cee5058b6fb9912ae9e4499a36a487d8e309220c` (state after TEST-006 G4).

## Restore r31 to TEST-007 baseline raw 600

- Before: r31 `01 00 E0 01 00 00 00 06` (raw 480, TEST-006 G4).
- TX A1 slot=0 group=0x04 block=0x07 record=0x1F N=8:

```
77 77 77 EE A1 01 00 04 07 1F 00 00 08 00 01 00 58 02 00 00 00 06 E9 AA
```

- RX ACK `0x51` (echo `01 00 04 07 1F 00 00`, length 0, XOR `0x4C`, `AA`, padding zero):

```
77 77 77 EE 51 01 00 04 07 1F 00 00 00 00 4C AA
```

- Readback diff: `0xFA: 0xE0→0x58`, `0xFB: 0x01→0x02` — only the gain field at `0xFA–0xFB`.
- r31 after: `01 00 58 02 00 00 00 06`.
- After SHA-256: `e1480ffdcfbb36437da3632538aabf7eb95feeb94927190c46f00bd03eb9cc6d`.
- r19, r32, r33, r34, r35, EQ and globals unchanged.

## E0 baseline status

- E0 payload `40 06 58 02 70 00 00 00` equals the existing r19 baseline, so **no r19 write was sent**.
- **Status: READY_FOR_E0_BASELINE_MEASUREMENT** — wait for user RMS measurements at `800, 1200, 1600, 2000, 2500, 3200, 5000 Hz`.
- No E1/E2/E3 writes attempted.

## Prepared rollback (not executed)

- r33 baseline payload `64 64 64 64 64 64 64 64`; tx frame `77 77 77 EE A1 01 00 04 07 21 00 00 08 00 64 64 64 64 64 64 64 64 8A AA`.
- r31 baseline payload `01 00 58 02 00 00 00 06`; tx frame `77 77 77 EE A1 01 00 04 07 1F 00 00 08 00 01 00 58 02 00 00 00 06 E9 AA`.
- Expected block 7 baseline SHA-256 after full rollback: `f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4`.
