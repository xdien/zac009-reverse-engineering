# TEST-004 — Preparation + Lane 0 activation report

- Timestamp UTC: `2026-12-23T11:35:58Z`
- Device: HID `0483:5750`, serial `497521743638`, `/dev/hidraw4` (dynamic select)
- Firmware: `MLPH-EV1.03`
- Source/mode kept unchanged; G0/G1/G2 read before and after (identical):
  - G0 (`09/02`): `04 00 03 00 00 00 00 00`
  - G1 (`09/05`): `42 00 19 00 00 32 01 00`
  - G2 (`09/06`): `06 0C 0F 12 16 17 00 00`
- Backup: all 10 Bank 04 blocks (2960 B), total SHA-256 `150668036feb2e5b9380a5615b4e939ef4bbf3313e958fc840b35e738819591d`
  - Remote: `/home/xdien/workspaces/dsp-zac009/test-004-backup-20261223T113558Z`
  - Local: `/home/xdien/.hermes/cache/scratch/zac009/test-004-backup-20261223T113558Z`
  - Includes `bank04_all_2960.bin`, per-block files, `bank04_manifest.json`, globals before/after.

## Step 1 — Restore H8 r32 to full-range baseline

- Before: SHA-256 `84d3aef25e8592de5574d7b5125c3f99d5d23538776e27916d197a1df4facebb`, r32 `E8 03 00 01 80 3E 00 01`
- Target baseline: `3C 00 00 01 80 3E 00 01`
- TX A1 slot=0 group=0x04 block=0x07 record=0x20 N=8:

```
77 77 77 EE A1 01 00 04 07 20 00 00 08 00 3C 00 00 01 80 3E 00 01 09 AA
```

- RX ACK `0x51` (echo `01 00 04 07 20 00 00`, length 0, XOR `0x73`, `AA`, padding zero):

```
77 77 77 EE 51 01 00 04 07 20 00 00 00 00 73 AA
```

- Readback diff: exactly 2 bytes — `0x100: 0xE8 → 0x3C`, `0x101: 0x03 → 0x00`
- After SHA-256: `f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4`
- Full 296-byte block byte-identical to original full-range baseline backup.
- Baseline verified before lane 0:
  - r31 `01 00 58 02 00 00 00 06`
  - r32 `3C 00 00 01 80 3E 00 01`
  - r33 `64 64 64 64 64 64 64 64`
  - r34 `04 00 38 00 F4 01 01 00`
  - r35 `A4 01 38 00 F4 01 00 01`
  - G0/G1/G2 identical before/after.

## Step 2 — Activate lane 0 only

- TX A1 slot=0 group=0x04 block=0x07 record=0x21 N=8, payload `64 00 00 00 00 00 00 00`:

```
77 77 77 EE A1 01 00 04 07 21 00 00 08 00 64 00 00 00 00 00 00 00 EE AA
```

- RX ACK `0x51` (echo `01 00 04 07 21 00 00`, length 0, XOR `0x72`, `AA`, padding zero):

```
77 77 77 EE 51 01 00 04 07 21 00 00 00 00 72 AA
```

- Full 296-byte readback:
  - Before SHA-256: `f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4`
  - After SHA-256: `e1480ffdcfbb36437da3632538aabf7eb95feeb94927190c46f00bd03eb9cc6d`
  - Diff count: 7 bytes, all inside r33:
    - `0x109`..`0x10F`: `0x64 → 0x00` each
  - r33 after: `64 00 00 00 00 00 00 00` (lane 0 only)
  - r31/r32/r34/r35 unchanged; G0/G1/G2 unchanged.

## Lane 1–7 activation history

Each write was one A1 slot=0 group=0x04 block=0x07 record=0x21 N=8 attempt, with the same ACK `77 77 77 EE 51 01 00 04 07 21 00 00 00 00 72 AA` (echo `01 00 04 07 21 00 00`, XOR `0x72`, length 0, padding zero). Each readback changed only the target lane bytes inside r33; r31/r32/r34/r35, EQ and G0/G1/G2 were unchanged.

| Lane | Timestamp UTC | Payload | r33 after | Block 7 SHA-256 after |
|---|---:|---|---|---|
| 1 | `2026-12-23T12:20:34Z` | `00 64 00 00 00 00 00 00` | `00 64 00 00 00 00 00 00` | `7ea97d5784530ad2a43c0ffb23494f978d8f6ce57e958b919a45c5bfd721f7d9` |
| 2 | `2026-12-23T12:22:45Z` | `00 00 64 00 00 00 00 00` | `00 00 64 00 00 00 00 00` | `e457e7cc39e13a682148ee571b10a2aaa2e8a8f6a0b98f02cf4fa31037797929` |
| 3 | `2026-12-23T12:24:36Z` | `00 00 00 64 00 00 00 00` | `00 00 00 64 00 00 00 00` | `91664571077b0da89d122c766fc487f857da81a4502813c5b720ec31da3270da` |
| 4 | `2026-12-23T12:31:43Z` | `00 00 00 00 64 00 00 00` | `00 00 00 00 64 00 00 00` | `90631c813bb34579f500985a2d297cd1655e085fa825c8dbb4cf6e20e5c32d6f` |
| 5 | `2026-12-23T12:33:51Z` | `00 00 00 00 00 64 00 00` | `00 00 00 00 00 64 00 00` | `98ca67689999bf060590e168c009912f14dacf9ddfce86d942d6b5c668c4dff5` |
| 6 | `2026-12-23T12:35:42Z` | `00 00 00 00 00 00 64 00` | `00 00 00 00 00 00 64 00` | `94ee60184f5598fae018e7b0f9997cae8a4522b23ac30c2dca93d5dc294df7c4` |
| 7 | `2026-12-23T12:37:19Z` | `00 00 00 00 00 00 00 64` | `00 00 00 00 00 00 00 64` | `174b6de8fcf07192a9c81812c40d3ee66938782eb656cb6e75b0cdc12e9beddf` |

## User-verified lane mapping (TEST-004 completion)

The following mapping was reported by the user from listening tests using Bluetooth:

| Lane | Signal |
|---|---|
| 0 | Left |
| 1 | Right |
| 2 | Left |
| 3 | Right |
| 4 | Left |
| 5 | Right |
| 6 | Left |
| 7 | Right, amplitude to verify |

- All lanes produced 250 Hz, 1000 Hz and 5000 Hz signals on H8.
- Lane 5 was not bass-only under the tested conditions.
- Front, Rear, Surround or other physical function names for the pairs are not yet determined.
- `UNVERIFIED`: exact amplitude/gain behavior of lane 7 relative to the other lanes.

## Current state

- TEST-004 lane 0–7 writes are complete; final lane 7 had r33 `00 00 00 00 00 00 00 64`.
- TEST-005 subsequently overwrote r33 for mixing-gain tests; see `test-005-report.md`.
- TEST-006 preparation then set r33 back to lane 0 only; see `test-006-prep-report.md`.

## Prepared rollback (r33 baseline; not executed)

- Payload: `64 64 64 64 64 64 64 64`
- Planned A1 slot=0 group=0x04 block=0x07 record=0x21 N=8 frame (not sent):

```
77 77 77 EE A1 01 00 04 07 21 00 00 08 00 64 64 64 64 64 64 64 64 8A AA
```

- After confirmation: verify ACK/echo/XOR and all 296 bytes return to baseline SHA `f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4`; confirm r32 stays `3C 00 00 01 80 3E 00 01`.
