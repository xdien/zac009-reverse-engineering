# TEST-012 — PEQ bandwidth encoding runtime report (H3 r17)

Prepared/executed: 2026-12-26. Target: H3 Bank04 block 2, record r17 (`0x11`),
group 4, address 1, slot 0. Firmware `MLPH-EV1.03`.

## Current state

**W2_B_ACTIVE** — state B is active after the single approved W2 write:
r17 gain raw 540, frequency 775 Hz, bandwidth raw 224. No W3/W4 write has been
sent. Bench is not at baseline until W4 is executed. `persisted_verified=false`.

## W1 — S0 → A1 reference (executed 2026-12-26T15:09Z)

- Operator confirmation phrase:
  `CONFIRM TEST-012 W1 block=2 record=0x11 gain=540 bandwidth=112`.
- Tool: `test-012-eq-bandwidth.py w1 --backup runs/test012-prep-b02-20261226T145421Z --execute`.
- Dry-run verified predecessor baseline `b5bd743a…a9165f`, target A1
  `8fa97471…ff997e`, diff only `0x8A: 0x51→0x1C`.
- TX frame:
  `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  selector/record `17`, echo `0000`; `ack_ok=true`.
- Readback r17: `07 03 1C 02 70 00 00 00` (gain raw 540, freq raw 775,
  bandwidth raw 112); r31 unchanged `01 00 58 02 00 00 00 06`.
- Readback full-block SHA-256:
  `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e`,
  matching target/prepared SHA.
- H1 block0 before/after unchanged:
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- `writes_sent=1`, `write_attempted=true`, `readback_verified=true`,
  `persisted_verified=false`.
- Post-W1 backups:
  `post-t012-w1-b02-20261226T150920Z` (block SHA `8fa97471…ff997e`),
  `post-t012-w1-b00-20261226T150926Z` (H1 SHA `df8fc0fd…9afa`).

## W2 — A1 → B bandwidth 224 (executed 2026-12-26T15:15Z)

- Operator confirmation phrase:
  `CONFIRM TEST-012 W2 block=2 record=0x11 bandwidth=224`.
- Tool: `test-012-eq-bandwidth.py w2 --backup runs/test012-prep-b02-20261226T145421Z --execute`.
- Dry-run verified predecessor A1 SHA `8fa97471…ff997e`, target B SHA
  `934c3f43…826c34`, diff only `0x8C: 0x70→0xE0`.
- TX frame:
  `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 E0 00 00 00 45 AA`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  selector/record `17`, echo `0000`; `ack_ok=true`.
- Readback r17: `07 03 1C 02 E0 00 00 00` (gain raw 540, freq raw 775,
  bandwidth raw 224); r31 unchanged `01 00 58 02 00 00 00 06`.
- Readback full-block SHA-256:
  `934c3f4329e05915f4b69df38d46b37d771df9f07db193ddc9b841c2e5826c34`,
  matching target/prepared SHA.
- H1 block0 before/after unchanged:
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- `writes_sent=1`, `write_attempted=true`, `readback_verified=true`,
  `persisted_verified=false`.
- Post-W2 backup: `post-t012-w2-b02-20261226T151551Z` (block SHA
  `934c3f43…826c34`).

## Next planned steps (not executed)

- Measure **M2/B** H1 and H3 Vpp at 500, 775, 1250 Hz (optional 300, 2000 Hz).
- W3 prepared only: restore only r17 field+4 low byte `0x8C: 0xE0→0x70`
  (bandwidth raw 224→112), gain remains 540. Expected A2 SHA
  `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e`.
  Phrase: `CONFIRM TEST-012 W3 block=2 record=0x11 bandwidth=112`.
- Then measure M3/A2, execute W4 baseline restore gain 593/bw112 (phrase
  `CONFIRM TEST-012 W4 block=2 record=0x11 gain=593 bandwidth=112`), measure
  M4/S4.
- No automatic retries, batch writes, power cycling, or unrelated mutations.
