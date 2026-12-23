# TEST-006 — r31 Output Gain Calibration

## Scope and method

- Target: Bank 04 block 7 (H8), record `0x1F` (r31), 8 bytes via USB HID `0483:5750` A1, slot 0.
- Firmware: `MLPH-EV1.03`; H8 full-range `r32 = 3C 00 00 01 80 3E 00 01`; r33 fixed to lane 0 `64 00 00 00 00 00 00 00`; r34/r35 and EQ unchanged.
- Each write used one A1 attempt, strict ACK/echo/XOR verification, full 296-byte readback and diff checking. Only the uint16 LE gain field at `0xFA–0xFB` changed; r33, r32/r34/r35, EQ and globals were preserved.
- All G1–G4 ACKs: `77 77 77 EE 51 01 00 04 07 1F 00 00 00 00 4C AA` (echo `01 00 04 07 1F 00 00`, XOR `0x4C`, length 0, padding zero).

## Writes performed

| Config | Stage timestamp UTC | Raw gain | r31 payload | Diff vs previous | Block 7 SHA-256 after |
|---|---|---:|---|---|---|
| prep | `2026-12-23T13:24:44Z` | 600 | `01 00 58 02 00 00 00 06` | r33 T2 → lane 0; r31 already 600 | `e1480ffdcfbb36437da3632538aabf7eb95feeb94927190c46f00bd03eb9cc6d` |
| G1 | `2026-12-23T13:30:58Z` | 570 | `01 00 3A 02 00 00 00 06` | `0xFA: 0x58→0x3A` | `3b6a8c3e1b7eba00c30ada116ff959b95237c72f84002174d064696745f7d0f1` |
| G2 | `2026-12-23T13:32:04Z` | 540 | `01 00 1C 02 00 00 00 06` | `0xFA: 0x3A→0x1C` | `ff309eab61afeb0a38d5c86959079bbff5b3c30c61f22c2c3d0038bab5e71f18` |
| G3 | `2026-12-23T13:33:17Z` | 510 | `01 00 FE 01 00 00 00 06` | `0xFA: 0x1C→0xFE`, `0xFB: 0x02→0x01` | `f4217706626a663f095049c289450b5a3eead8e6a05fecb5e87f23bcabe2f018` |
| G4 | `2026-12-23T13:34:46Z` | 480 | `01 00 E0 01 00 00 00 06` | `0xFA: 0xFE→0xE0` | `ae923d72f1d83ec3810f0d28cee5058b6fb9912ae9e4499a36a487d8e309220c` |

G0 was the baseline `raw = 600` state; no r31 write was needed during TEST-006 preparation. G0/G1/G2 globals observed before/after each write were unchanged by that write (G0 was observed as `04` during G1 and `02` during G2–G4 due to source-state changes; no mode/source command was sent by these scripts).

## Manual measurement results reported by the user

| Raw gain | Gain by formula `(raw−600)/10` | RMS (mV) | Vpp (mV) | RMS relative to raw 600 | Delta from formula |
|---:|---:|---:|---:|---:|---:|
| 600 | 0.0 dB | 529 | 1560 | 0.00 dB | 0.00 dB |
| 570 | −3.0 dB | 372 | 1150 | −3.06 dB | −0.06 dB |
| 540 | −6.0 dB | 265 | 840 | −6.00 dB | 0.00 dB |
| 510 | −9.0 dB | 189 | 670 | −8.94 dB | +0.06 dB |
| 480 | −12.0 dB | 134 | 490 | −11.93 dB | +0.07 dB |

The formula `gain_db = (raw − 600) / 10` was experimentally verified by the user for H8 in the raw range 480–600, with measurement deviation below 0.1 dB using the RMS values. Raw 600 is the 0 dB reference. These oscilloscope measurements are user-reported; the USB scripts verified register writes/readback, ACK and diffs only.

## Constraints/limits

- No raw above 600 was tested.
- Results apply to H8 in the tested lane-0 routing and fixed source/volume conditions; other output blocks, raw >600, clipping behavior and other modes remain `UNVERIFIED`.
- Rollback baseline for r31 remains `01 00 58 02 00 00 00 06`; r33 baseline `64 64 64 64 64 64 64 64`; block 7 baseline SHA-256 `f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4`.
