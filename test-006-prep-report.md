# TEST-006 — Preparation and G0 baseline state

## Scope

- Target: H8 = Bank 04 block 7, record `0x21` (r33).
- Goal of this step: backup G0/G1/G2 and Bank 04 block 7, set routing to lane 0 only (`64 00 00 00 00 00 00 00`), verify r31 raw gain 600 baseline (`01 00 58 02 00 00 00 06`), and stop before baseline G0 measurement.
- Firmware: `MLPH-EV1.03`.
- Timestamp UTC: `2026-12-23T13:24:44Z`.
- Artifact directory: `test-006-prep-20261223T132444Z` (local `/home/xdien/.hermes/cache/scratch/zac009/` and remote `/home/xdien/workspaces/dsp-zac009/`).

## Preflight and backup

- Version: `MLPH-EV1.03`.
- Globals before/after (unchanged):
  - G0 (`09/02`): `02 00 03 00 00 00 00 00`
  - G1 (`09/05`): `42 00 19 00 00 32 01 00`
  - G2 (`09/06`): `06 0C 0F 12 16 17 00 00`
- Backup files: `bank04_block7_before.bin` (296 B), `globals_before.json`.
- r31 before: `01 00 58 02 00 00 00 06` (raw gain 600); **already baseline, no r31 write sent**.
- r32 before: `3C 00 00 01 80 3E 00 01` (full-range baseline).
- r33 before: `64 00 64 00 00 00 00 00` (T2 from TEST-005).
- r34 `04 00 38 00 F4 01 01 00`; r35 `A4 01 38 00 F4 01 00 01`.
- Before SHA-256: `ecc3a96081d2ba20ddffaa4e904a605bec7f75f2834b1c90cdd373c9854974f9`.

## r33 lane 0 write

- TX A1 slot=0 group=0x04 block=0x07 record=0x21 N=8:

```
77 77 77 EE A1 01 00 04 07 21 00 00 08 00 64 00 00 00 00 00 00 00 EE AA
```

- RX ACK `0x51` (echo `01 00 04 07 21 00 00`, length 0, XOR `0x72`, `AA`, padding zero):

```
77 77 77 EE 51 01 00 04 07 21 00 00 00 00 72 AA
```

- Readback diff: exactly one byte — `0x10A: 0x64 → 0x00`; only inside r33.
- r33 after: `64 00 00 00 00 00 00 00`.
- After SHA-256: `e1480ffdcfbb36437da3632538aabf7eb95feeb94927190c46f00bd03eb9cc6d`.
- r31/r32/r34/r35, EQ and G0/G1/G2 unchanged; no bytes outside r33 changed.

## Current state

- **Status: READY_FOR_G0_BASELINE_MEASUREMENT** — stop and wait for user to measure RMS/Vpp at baseline gain raw 600.
- No G1–G4 writes attempted.
- Prepared rollback (not executed):
  - r33 baseline payload `64 64 64 64 64 64 64 64`; frame `77 77 77 EE A1 01 00 04 07 21 00 00 08 00 64 64 64 64 64 64 64 64 8A AA`.
  - r31 baseline payload `01 00 58 02 00 00 00 06`; frame `77 77 77 EE A1 01 00 04 07 1F 00 00 08 00 01 00 58 02 00 00 00 06 E9 AA`.
  - Expected block 7 SHA-256 after both: `f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4`.
