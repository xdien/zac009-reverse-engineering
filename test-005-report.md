# TEST-005 — Routing Matrix Mixing Gain & Normalization

## Scope and method

- Target: Bank 04 block 7 (H8), record `0x21` (r33), 8 bytes, via USB HID `0483:5750` A1 frame, slot 0.
- Firmware: `MLPH-EV1.03`.
- Operating state: H8 full-range baseline `r32 = 3C 00 00 01 80 3E 00 01`; r31 `01 00 58 02 00 00 00 06`; r34 `04 00 38 00 F4 01 01 00`; r35 `A4 01 38 00 F4 01 00 01`; EQ unchanged.
- Each test used one A1 write attempt, strict ACK/echo/XOR verification, full 296-byte readback, and diff verification showing changes only inside r33 (`0x108–0x10F`).
- All writes returned the same ACK:
  - `77 77 77 EE 51 01 00 04 07 21 00 00 00 00 72 AA`
  - echo `01 00 04 07 21 00 00`, length 0, XOR `0x72`, `AA`, padding zero.
- No mode switch, factory reset, firmware flash, direct EEPROM write, or other block/record write was performed.

## Configurations written

| Test | Lanes | Payload written | r33 after | Artifact (local/remote) |
|---|---|---|---|---|
| T0 | All-off | `00 00 00 00 00 00 00 00` | `00 00 00 00 00 00 00 00` | `test-005-t0-20261223T124431Z` |
| T1 | 0 | `64 00 00 00 00 00 00 00` | `64 00 00 00 00 00 00 00` | `test-005-T1-20261223T130730Z` |
| T2 | 0, 2 | `64 00 64 00 00 00 00 00` | `64 00 64 00 00 00 00 00` | `test-005-T2-20261223T130845Z` |
| T3 | 0, 2, 4 | `64 00 64 00 64 00 00 00` | `64 00 64 00 64 00 00 00` | `test-005-T3-20261223T131009Z` |
| T4 | 0, 2, 4, 6 | `64 00 64 00 64 00 64 00` | `64 00 64 00 64 00 64 00` | `test-005-T4-20261223T131118Z` |
| T5 | All-on | `64 64 64 64 64 64 64 64` | `64 64 64 64 64 64 64 64` | `test-005-T5-20261223T131220Z` |

State transition SHA-256 (Bank 04 block 7):

| Test | SHA-256 before | SHA-256 after |
|---|---|---|
| T0 | `174b6de8fcf07192a9c81812c40d3ee66938782eb656cb6e75b0cdc12e9beddf` | `e5cc01c025a9e865d2ac08b61a51a5b11881ae48079cdae71ceb92f5bed73aa4` |
| T1 | `e5cc01c025a9e865d2ac08b61a51a5b11881ae48079cdae71ceb92f5bed73aa4` | `e1480ffdcfbb36437da3632538aabf7eb95feeb94927190c46f00bd03eb9cc6d` |
| T2 | `e1480ffdcfbb36437da3632538aabf7eb95feeb94927190c46f00bd03eb9cc6d` | `ecc3a96081d2ba20ddffaa4e904a605bec7f75f2834b1c90cdd373c9854974f9` |
| T3 | `ecc3a96081d2ba20ddffaa4e904a605bec7f75f2834b1c90cdd373c9854974f9` | `dc20e2598b087cb215844771fec2b031931e86affbae959a6e82337bdaade242` |
| T4 | `dc20e2598b087cb215844771fec2b031931e86affbae959a6e82337bdaade242` | `22689e7616b9bdf1ac3d7ca346e0626647b1702443b53fffec1aae0f6620551c` |
| T5 | `22689e7616b9bdf1ac3d7ca346e0626647b1702443b53fffec1aae0f6620551c` | `f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4` |

T5 is byte-identical to the full-range baseline. No rollback write was required after T5.

Additional state transitions from retests:

| Action | r33 before | r33 after | SHA-256 after |
|---|---|---|---|
| T5 → T1 retest (`2026-12-23T13:14:11Z`) | `64 64 64 64 64 64 64 64` | `64 00 00 00 00 00 00 00` | `e1480ffdcfbb36437da3632538aabf7eb95feeb94927190c46f00bd03eb9cc6d` |
| T1 → T2 retest (`2026-12-23T13:17:09Z`) | `64 00 00 00 00 00 00 00` | `64 00 64 00 00 00 00 00` | `ecc3a96081d2ba20ddffaa4e904a605bec7f75f2834b1c90cdd373c9854974f9` |

## Manual measurement results reported by the user

The following values were measured externally by the user; the USB tooling verified register state, ACK/readback and diffs, not the oscilloscope measurements.

| Test | RMS (mV) | Vpp (mV) | Relative RMS vs T1 | Relative Vpp vs T1 |
|---|---:|---:|---:|---:|
| T0 | 0 | 285 | noise floor | noise floor |
| T1 | 530 | 1550 | 0.00 dB | 0.00 dB |
| T2 | 1060 | 3000 | +6.02 dB | +5.74 dB |
| T3 | 1610 | 4500 | +9.65 dB | +9.26 dB |
| T4 | 2150 | 6090 | +12.16 dB | +11.89 dB |
| T5 | 2150 | 6090 | +12.16 dB | +11.89 dB |

Reference formulas:

- `Gain_dB = 20 × log10(Vtest / Vreference)` with T1 as reference.
- T1/T2/T3/T4 activate 1, 2, 3 and 4 Left lanes respectively according to the user-confirmed lane mapping (`test-004-report.md`); with Left-only input, T4 and T5 produced the same measured level.

## User-reported conclusions

- Routing r33 sums signals approximately linearly when lanes carry in-phase signals.
- Four Left lanes produced about 11.89 dB increase over one lane (Vpp ratio; RMS ratio is about 12.16 dB from the reported values).
- No normalization by the number of active lanes was observed in the T4/T5 experiment.
- Do not claim the DSP has no limiter or normalization under all conditions.
- `UNVERIFIED`: behavior for out-of-phase signals, clipping, source levels other than the fixed test level, other output blocks, other records, and other modes.

## Final state after TEST-005

- T5 returned r33 to `64 64 64 64 64 64 64 64` and block 7 SHA-256 to baseline `f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4`.
- Before TEST-006 preparation, T2 was active again (`64 00 64 00 00 00 00 00`).
- G0 was observed as `04 00 03 00 00 00 00 00` during some tests and `02 00 03 00 00 00 00 00` during others; no mode/source write was sent by these scripts, and G0 was identical before and after each individual write. G1 `42 00 19 00 00 32 01 00` and G2 `06 0C 0F 12 16 17 00 00` remained unchanged.
