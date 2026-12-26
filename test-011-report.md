# TEST-011 — EQ bypass candidate r31[6] runtime report

## Current state

**S4_BASELINE_RESTORED** — W1, W2, W3 and W4 have all executed and verified.
Bench is back at exact baseline (r17 `07 03 51 02 70 00 00 00`, r31
`01 00 58 02 00 00 00 06`, block SHA `b5bd743a...a9165f`). No further writes
planned; operator measurements at M0–M4 pending archive.

## W1 — S0 → A1 (executed 2026-12-26)

- Operator instruction: `chuyển a1-neg6`.
- Exact phrase supplied to tool:
  `CONFIRM TEST-011 W1 block=2 record=0x11 gain=540 r31[6]=0`.
- Tool: `test-011-eq-bypass.py w1 --backup runs/eq-prep-b02-20261226T133322Z --execute`
  (uploaded to remote `phase2-readonly/`).
- Target: Bank04 block 2 (H3), record `0x11` (r17), offset `0x8A`.
- Payload: `07 03 1C 02 70 00 00 00`.
- TX frame: `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  selector/record `17`, echo `0000`; `ack_ok=true`.
- r17: `07 03 51 02 70 00 00 00` → `07 03 1C 02 70 00 00 00`.
- r31: `01 00 58 02 00 00 00 06` (unchanged; `r31[6]=0`).
- Full-block diff: only `0x8A: 0x51→0x1C`.
- Readback block SHA-256: `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e`.
- H1 block0 SHA before/after:
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`
  (unchanged).
- `writes_sent=1`, `readback_verified=true`, `persisted_verified=false`.
- Post-W1 read-only backup: `post-t011-w1-b02-20261226T144118Z` (block SHA
  `8fa97471…ff997e`; firmware `MLPH-EV1.03`; readback verified).

## W2 — A1 → B (executed 2026-12-26)

- Operator instruction: `Chuyển B — Byte 6 = 1`.
- Exact phrase supplied to tool:
  `CONFIRM TEST-011 W2 block=2 record=0x1F r31[6]=1 r17_gain=540`.
- Tool: `test-011-eq-bypass.py w2 --backup runs/eq-prep-b02-20261226T133322Z --execute`.
- Pre-check note: first dry-run refused with `REFUSED_RECORD_STATE_MISMATCH`
  (`writes_sent=0`, no write) because the local script's W2 expected-pre
  constant had `r31[6]` mis-typed; fixed `S1_R31` to baseline `...0006`,
  re-uploaded, dry-run matched `old_r31=0100580200000006`, then executed.
- Target: Bank04 block 2, record `0x1F` (r31), absolute offset `0xFE`.
- Payload: `01 00 58 02 00 00 01 06`.
- TX frame: `77 77 77 EE A1 01 00 04 02 1F 00 00 08 00 01 00 58 02 00 00 01 06 ED AA`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  selector/record `31`, echo `0000`; `ack_ok=true`.
- r17: `07 03 1C 02 70 00 00 00` (unchanged).
- r31: `01 00 58 02 00 00 00 06` → `01 00 58 02 00 00 01 06`.
- Full-block diff: only `0xFE: 0x00→0x01`.
- Readback block SHA-256: `d7ee05aa6f48c11cea89b9820b1af497e6c90d41b3397e834ca96b9fb3fe6280`.
- H1 block0 unchanged:
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- `writes_sent=1`, `readback_verified=true`, `persisted_verified=false`.
- Post-W2 backup: `post-t011-w2-b02-20261226T144632Z` (block SHA
  `d7ee05aa…fe6280`; r31 record SHA
  `4c58e150daf2db7c605eb27978c260912da5da489616c088d8ff28bdf65ebbc8`).

## W3 — B → A2 (executed 2026-12-26)

- Operator instruction: `chuyển A2 — Byte 6 = 0`.
- Exact phrase supplied to tool:
  `CONFIRM TEST-011 W3 block=2 record=0x1F r31[6]=0 r17_gain=540`.
- Tool: `test-011-eq-bypass.py w3 --backup runs/eq-prep-b02-20261226T133322Z --execute`.
- Dry-run matched B predecessor and expected `0xFE: 01→00`; then one write.
- Target: Bank04 block 2, record `0x1F` (r31), absolute offset `0xFE`.
- Payload: `01 00 58 02 00 00 00 06`.
- TX frame: `77 77 77 EE A1 01 00 04 02 1F 00 00 08 00 01 00 58 02 00 00 00 06 EC AA`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  selector/record `31`, echo `0000`; `ack_ok=true`.
- r17: `07 03 1C 02 70 00 00 00` (unchanged).
- r31: `01 00 58 02 00 00 01 06` → `01 00 58 02 00 00 00 06`.
- Full-block diff: only `0xFE: 0x01→0x00`.
- Readback block SHA-256: `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e`
  (matches A1, as expected for A2).
- H1 block0 unchanged:
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- `writes_sent=1`, `readback_verified=true`, `persisted_verified=false`.
- Post-W3 backup: `post-t011-w3-b02-20261226T144914Z` (block SHA
  `8fa97471…ff997e`; r31 record SHA
  `40d5c03facb64bd38cb33454a0dd55bf97d7e1981d53c946a8c4bd0b0ef001b0`).

## W4 — A2 → S4 baseline restore (executed 2026-12-26)

- Operator instruction: `chuyển S4 — Restore`.
- Exact phrase supplied to tool:
  `CONFIRM TEST-011 W4 block=2 record=0x11 gain=593 r31[6]=0`.
- Tool: `test-011-eq-bypass.py w4 --backup runs/eq-prep-b02-20261226T133322Z --execute`.
- Dry-run matched A2 predecessor and expected `0x8A: 1C→51`; then one write.
- Target: Bank04 block 2, record `0x11` (r17), absolute offset `0x8A`.
- Payload: `07 03 51 02 70 00 00 00`.
- TX frame: `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 51 02 70 00 00 00 98 AA`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  selector/record `17`, echo `0000`; `ack_ok=true`.
- r17: `07 03 1C 02 70 00 00 00` → `07 03 51 02 70 00 00 00` (baseline).
- r31: `01 00 58 02 00 00 00 06` (baseline, unchanged).
- Full-block diff: only `0x8A: 0x1C→0x51`; block returned byte-identical to
  verified baseline.
- Readback block SHA-256: `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`.
- H1 block0 unchanged:
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- `writes_sent=1`, `readback_verified=true`, `persisted_verified=false`.
- Post-W4 backup: `post-t011-w4-b02-20261226T145057Z` (block SHA
  `b5bd743a…a9165f`; r31 record SHA
  `40d5c03facb64bd38cb33454a0dd55bf97d7e1981d53c946a8c4bd0b0ef001b0`).

## Next steps

- No further hardware writes; bench at baseline S4.
- Pending operator measurements at 775 Hz and 2000 Hz for M0 (baseline), M1
  (A1), M2 (B), M3 (A2), M4 (baseline restore) to archive and classify the
  r31[6] A/B/A experiment.
- `persisted_verified=false`; no power cycle or EEPROM persistence test.
- No automatic retries or unrelated writes.
