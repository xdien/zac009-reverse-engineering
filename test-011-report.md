# TEST-011 — EQ bypass candidate r31[6] runtime report

## Current state

**W1_A1_ACTIVE** — state A1 (r17 gain raw 540, r31[6]=0) is active after the
single approved W1 write. No W2/W3/W4 write has been sent. Bench is not at
baseline until W3+W4 are executed.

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

## Next planned steps (not executed)

- Measure **M1**: H1 and H3 Vpp at **775 Hz and 2000 Hz** in state A1.
- W2 is prepared only: change only `r31[6]` `0→1` (state B); exact phrase
  `CONFIRM TEST-011 W2 block=2 record=0x1F r31[6]=1 r17_gain=540`; expected
  block SHA `d7ee05aa6f48c11cea89b9820b1af497e6c90d41b3397e834ca96b9fb3fe6280`.
- Then measure M2 at 775/2000 Hz, followed by W3 (A2), M3, W4 (baseline), M4.
- No automatic retries, power cycling, or unrelated writes.
