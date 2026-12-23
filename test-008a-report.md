# TEST-008A — Output Enable/Mute Validation (preflight + M1)

- Timestamp UTC: `2026-12-23T14:08:27Z`
- Artifacts: `test-008a-prep-m1-20261223T140827Z`
- Firmware: `MLPH-EV1.03`; target Bank 04 block 7 (H8), record `0x1F` (r31), 8 bytes.

## Static/data check for r31+0

- `r31-analysis.md`: firmware MCU has no read/test/consumer for `r31+0`; it only copies/serializes the 8-byte record (USB/EEPROM/template/USART2). Semantics must come from the peer DSP or audio testing.
- Preset data check:
  - `preset-mode4/bank-04.bin` (mode 04): all 10 blocks have `r31[0] = 0x01`.
  - `python-zac009/export-01/bank-04.bin` (mode 02): H1/H2/H4/H6/H10 = `0x00`; H3/H5/H7/H8/H9 = `0x01`.
  - Observed values are only `0x00` and `0x01`.
- Working candidate before live test: `0x01` = output enabled, `0x00` = output disabled/muted; **not verified** until audio check.

## Preflight

- G0/G1/G2 before rollback: `G0 = 02 00 03 00 00 00 00 00`, `G1 = 42 00 19 00 00 32 01 00`, `G2 = 06 0C 0F 12 16 17 00 00`.
- r31 `01 00 58 02 00 00 00 06`; r32 `3C 00 00 01 80 3E 00 01`; r33 `64 00 00 00 00 00 00 00`; r34 `04 00 38 00 F4 01 01 00`; r35 `A4 01 38 00 F4 01 00 01`.
- Backup: `bank04_block7_before.bin` (296 B), `globals_before.json`.
- Before SHA-256: `458bbe771e11b8b59e91b5296643d4d876ff658a1586c2ab56497e8745010609` (TEST-007 E4 active).

## TEST-007 rollback

- Restored r19 from E4 `C4 09 FE 01 37 01 00 00` to E0 baseline `40 06 58 02 70 00 00 00`.
- TX A1 record 0x13: `77 77 77 EE A1 01 00 04 07 13 00 00 08 00 40 06 58 02 70 00 00 00 D4 AA`
- RX ACK `0x51`: `77 77 77 EE 51 01 00 04 07 13 00 00 00 00 40 AA` (echo `01 00 04 07 13 00 00`, XOR `0x40`, length 0, padding zero).
- Diff: `0x98:C4→40`, `0x99:09→06`, `0x9A:FE→58`, `0x9B:01→02`, `0x9C:37→70`, `0x9D:01→00` — only r19.
- SHA-256 after rollback: `e1480ffdcfbb36437da3632538aabf7eb95feeb94927190c46f00bd03eb9cc6d` (TEST-007 initial state; matches r19 baseline + lane0 H8).
- r31/r32/r33/r34/r35 and G0/G1/G2 unchanged; no other EQ changed.
- Note: this rollback restored TEST-007's EQ changes and kept r33 lane0 as required by TEST-008A. Full-range baseline `f30966…` (r33 all `64`) was not restored in this step.

## M1 — Disable candidate write

- State before M1: r31 `01 00 58 02 00 00 00 06`; r19 E0 baseline; r32/r33/r34/r35 baseline per TEST-008A.
- TX A1 record 0x1F N=8: `77 77 77 EE A1 01 00 04 07 1F 00 00 08 00 00 00 58 02 00 00 00 06 E8 AA`
- RX ACK `0x51`: `77 77 77 EE 51 01 00 04 07 1F 00 00 00 00 4C AA` (echo `01 00 04 07 1F 00 00`, XOR `0x4C`, length 0, padding zero).
- r31 after: `00 00 58 02 00 00 00 06`
- Readback diff: exactly one byte — `0xF8: 0x01→0x00`; no other byte in the 296-byte block changed.
- SHA-256 after M1: `1d45050cc03f40ee82fd45303cd0ffd711ed83f10a45c8d29f755e02c2e5a391`.
- G0/G1/G2 before/after: unchanged (`G0 = 02 00 03 00 00 00 00 00`); no mode/source command sent.
- `UNVERIFIED`: audio behavior; user must check whether H8 is silent, changes response, or unchanged.

## M1 result

- User reported: **H8 mất tiếng hoàn toàn** after M1 (`r31+0 = 0x00`).
- Interpretation: strongly supports `r31+0` as output enable/mute control (`0x00` = disabled/muted). This is not an EQ bypass (bypass would keep audio with changed response) and not "no effect". Audio-only observation cannot fully separate internal "output mute" from "channel disable"; effective output path is muted/disabled.
- `UNVERIFIED`: behavior of other values than `0x00/0x01`, and effect on other outputs.

## M2 — Re-enable

- Timestamp UTC: `2026-12-23T14:10:58Z`; artifacts: `test-008a-m2-20261223T141058Z`.
- Pre-write state confirmed: r31 `00 00 58 02 00 00 00 06`, SHA `1d45050cc03f40ee82fd45303cd0ffd711ed83f10a45c8d29f755e02c2e5a391`; r19 `40 06 58 02 70 00 00 00`; r32/r33 lane0/r34/r35 baseline.
- TX A1 record 0x1F N=8: `77 77 77 EE A1 01 00 04 07 1F 00 00 08 00 01 00 58 02 00 00 00 06 E9 AA`
- RX ACK `0x51`: `77 77 77 EE 51 01 00 04 07 1F 00 00 00 00 4C AA` (echo `01 00 04 07 1F 00 00`, XOR `0x4C`, length 0, padding zero).
- r31 after: `01 00 58 02 00 00 00 06`
- Readback diff: exactly one byte — `0xF8: 0x00→0x01`; no other byte in the 296-byte block changed.
- SHA-256 after M2: `e1480ffdcfbb36437da3632538aabf7eb95feeb94927190c46f00bd03eb9cc6d` (TEST-007 initial state; matches pre-M1 state).
- G0/G1/G2 before/after unchanged (`G0 = 02 00 03 00 00 00 00 00`); r19/r32/r33/r34/r35 and other EQ unchanged.
- **Status: READY_FOR_M2_AUDIO_CHECK** — wait for user confirmation that H8 audio is restored.
- M2 result: user confirmed **H8 có tiếng trở lại bình thường** after restoring `r31+0 = 0x01`.
- **Status: TEST_008A_COMPLETE** — live audio validation of `r31+0` completed: `0x01` enables output, `0x00` disables/mutes output. Other values and exact internal mute-vs-channel-disable distinction remain unverified.
- Full-range baseline `f30966…` not restored in this step; r33 remains lane0 for TEST-008A. Full-range rollback needs r33 `64 64 64 64 64 64 64 64`; prepared TX `77 77 77 EE A1 01 00 04 07 21 00 00 08 00 64 64 64 64 64 64 64 64 8A AA` (not sent).

