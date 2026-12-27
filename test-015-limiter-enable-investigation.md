# TEST-015 follow-up — Limiter Enable and forwarding investigation

Date: 2026-12-27. Scope: static analysis plus TEST-014/015 bench evidence; no
new hardware writes, no brute-force or automatic flag scanning. DCP680 facts
are PC-application static facts only and do **not** prove ZAC-009 DSP behavior.
Evidence grades: `VERIFIED_STATIC`, `VERIFIED_RUNTIME`, `HYPOTHESIS`, `UNKNOWN`.

## 1. DCP680 Limiter Enable/Disable GUI trace

- **`VERIFIED_STATIC` — no enable/disable control in the limiter panel.**
  `RT_DIALOG` 108 has 57 edits, 57 updowns, 18 statics, 13 combos, and 8
  buttons (`5610..5617`), which are the `CH1..CH8 Limiter &&Compression`
  group boxes. There is **no checkbox, radio, push-button, or toggle** for
  limiter enable/disable in the panel.
- Hidden combos `5640..5645` map to the Re.Time leaf `0x43ac80` (args 0..5);
  hidden combos `9130..9135` map to leaf `0x43b5b0`, which writes object flags
  `+0x1e88/+0x1e8c` and inverse bytes `+0x1e7f/+0x1e80`. Those flags feed
  group-3, stride-`0x120`, record-`0x20` writers (`0x4d5940`, `0x4d5a30`), not
  the group-4 296-byte r34/r35 block. They are not a limiter enable.
- Dialog 136 has `ALLBYPASS` button 1976 and `BY` buttons `5320..5350`,
  `5686`, `5687` (handlers `0x4efbf0`, `0x4f0410...`, `0x4f19b0`,
  `0x4f1bf0`). They operate on a separate **31-item** block (helper
  `0x4013a2 -> 0x4b2540`, fields around `+0x800/+0x808/+0x80c/+0x838`), not
  the limiter object range `+0x1e6e..+0x1e8c` and not the 296B bank.
  Relationship to limiter, if any: `UNKNOWN`.
- Limiter writers `0x4b3ec0` (r34) and `0x4b3f60` (r35) read only the channel
  index `+0x1eb0` and numeric parameter fields; neither reads any Enable,
  Disable, Bypass, mode, or flag byte. Constructor `0x4af390` sets numeric
  defaults, not an enable flag. Object fields `+0x1e61=1`, `+0x1e60=0`,
  `+0x1e6a=1`, `+0x1e6b=0` exist but are not referenced by the traced limiter
  handlers/writers; `UNKNOWN`.
- **`UNKNOWN`:** DCP680 menu, toolbar, context-menu, or command-ID activation
  paths were not exhaustively parsed. Absence in dialog 108/resources is
  verified; no global menu claim is made.

**Answer to task 3:** no setter, getter, object offset, or serialized record
byte for a "Limiter Enable" exists in the traced DCP680 r34/r35 paths. r35
bytes 6/7 are not DCP680 GUI fields: writer `0x4b3f60` writes only words 0..2
to `0x81db00/02/04`, while bank init zeroes `0x81db06/07` at
`0x43f232/0x43f242`; a full-disassembly scan found no other writer to those
two ZAC/DCP tail addresses. Therefore a DCP680 enable experiment cannot be
derived from an existing setter/byte pair.

## 2. r35[6] and r35[7] evidence (priority)

Baseline live H3 currently has `r35 = 64 00 38 00 F4 01 00 01` (byte6 `00`,
byte7 `01`). Files/templates inspected across all ten blocks:

| Source | blocks | r35 bytes |
|---|---|---|
| ZAC flash power-on template (10 blocks) | H1..H10 | `A4 01 38 00 F4 01 00 00` = `[420,56,500,0,0]` |
| mode 0x02 export | H1..H8 | `A4 01 38 00 F4 01 00 00` (byte7=0) |
| mode 0x02 export | H9..H10 | `00 00 01 00 00 00 00 01` (form B; byte7=1) |
| mode 0x04 preset | H1..H8, H10 | `A4 01 38 00 F4 01 00 01` (byte7=1) |
| mode 0x04 preset | H9 | `A4 01 38 00 F4 01 00 00` (byte7=0) |
| TEST-014/015 runtime backups | H1/H3 baseline | `A4 01 38 00 F4 01 00 01` |

- **r35[6] = `00`:** constant across all 20 mode blocks, flash template, and
  runtime backups; DCP680 writer never sets it; no static MCU consumer.
  Semantics `UNKNOWN` (reserved/padding or dormant active-high enable both
  possible; no evidence chooses). No basis to toggle it.
- **r35[7] = `01` on live H3:** varies with mode/form/template and H9, so it
  is not a clean channel-enable bit. H3 is audible in mode02 with byte7=0,
  while mode04/live H3 has byte7=1. TEST-015 raw100 with byte7=1 produced no
  observable change at 40/60/80%. Therefore "byte7=1 enables the limiter" is
  not supported; it is at most a mode/form/template byte, and its actual
  meaning in the DSP is `UNKNOWN`. DCP680 has no writer for it.
- Priority: investigate the producer of mode/template byte7 (EEPROM/template
  or peer DSP), not blind toggling. Any toggle of r35[6]/r35[7] would require
  separate static support and a separate approved single-variable test; none
  is prepared here.

## 3. r35 word1=56 and word2=500 — possible attack/release?

DCP680 mapping (static, DCP only):
- **word1** (`r35` bytes 2..3, object `+0x1e70`, setter `0x4b05c0`, handler
  `0x43a910`): label `At.Time`; spin range `[0,206]`; formatter `0x4b4a80`:
  `raw <= 6 -> (raw+3)*0.1 ms`, `raw > 6 -> raw-6 ms`; raw56 displays
  **50.0 ms**. This is a strong attack/time-domain candidate (`VERIFIED_STATIC`
  for field mapping/scaling; actual ZAC semantics `HYPOTHESIS`/`UNKNOWN`).
- **word2** (`r35` bytes 4..5, object `+0x1e72`, setter `0x4b0640`, handler
  `0x43ac80` subtracts 50): label `Re.Time`; spin range `[50,5000]`;
  formatter `0x4b4bc0` maps raw `0..5` to displayed `Atk *2/4/6/8/16/32` and
  >5 to blank; DCP constructor default is **100**. ZAC defaults are **500**
  in all blocks and modes (except form B). The label says Re.Time but the
  formatter describes an attack multiplier, and ZAC's 500 differs from the
  DCP default 100. Word2 release semantics remain **`UNKNOWN`**, not proven.
- Both words were preserved by TEST-014/015 (payloads kept `38 00 F4 01`);
  only word0 was changed. Neither field has been runtime-tested on ZAC.

## 4. All-channel defaults and firmware/template comparison

- DCP680 constructor: r34 `[300,56,100,1]`, r35 `[420,56,100]`; no constructor
  byte6/7 (bank tail zeroed on init). DCP r35 word2=100, not 500.
- ZAC flash template all H1..H10: `[420,56,500,0,0]`; mode02 H1..H8
  `[420,56,500,0,0]`, H9/H10 form B `[0,1,0,0,0,0,0,1]`; mode04 H1..H8,H10
  `[420,56,500,0,1]`, H9 `[420,56,500,0,0]`. Existing runtime backups
  generally show mode04-style `[420,56,500,0,1]` (e.g. H1/H3), except test
  writes to H3 word0 in TEST-014 (`200` then restored) and TEST-015 (`100`,
  currently active). r34 on ZAC is `[channel_id,56,500,1,0]` (varies H1..H10),
  not the DCP constructor values.
- This across-the-board mismatch (word2 500 vs 100; r34 word0 channel IDs vs
  300; byte7 semantics) is evidence that DCP680 UI defaults/scaling must not
  be assumed as ZAC DSP truth.
- Cross-check all ten blocks in mode02/mode04 exports: `r34` bytes 4..7 are
  constant `F4 01 01 00` everywhere (word2 500, Ratio 1, trailing 0), while
  `r34[0]` is channel-ID-like `1,2,3,4,1,2,3,4,6,5` in both modes. `r31[0]`
  is 1 on H3,H5,H7,H8,H9 in mode02 and 1 on all ten in mode04; `r31[6]` is
  1 only on H1 in mode02; `r31[7]` is `06` everywhere; `r33` routing lanes
  differ by mode. The mode byte is external, not inside these bank dumps.
  These co-varying fields explain why H9/mode differences cannot be assigned
  causally to limiter enable.

## 5. Is r35 write forwarded STM32→DSP over USART2?

- **`VERIFIED_STATIC` path:** ZAC USB A1 group4 handler stores r35 at
  `Bank04_RAM 0x20000DA6 + block*0x128 + record*8`; USART2 serializer
  `0x080098EC` group-4 path computes the same address and emits the eight raw
  bytes via `0x08009A4C` / hardware byte-out `0x08009E64`:
  `5A 5A 5A EE 51 01 03 04 <block> 23 <flag> 08 <8 bytes> <block> <record>
  <xor> AA`. No transform/clamp in MCU.
- **Runtime limit:** no logic-analyzer/USART2 capture of the r35 W1 frame
  exists in the recorded evidence. Earlier runtime changes to r17 and r31 in
  the same group-4 block path did affect H3 output, which indirectly supports
  that group-4 frames reach the DSP. Direct wire-level confirmation of
  record `0x23` on TEST-015 W1 remains **`UNKNOWN`/not captured**; static
  serializer path is verified but actual DSP consumption/semantics is absent
  (`PXE-DSP APP AV1.08` firmware not in workspace).

## 6. Does the limiter act on RCA pre-outs?

- `VERIFIED_RUNTIME`: H3 RCA pre-out changes when group-4 block2 fields
  r17 (EQ), r31[1] (polarity), r31[4:6] (time alignment) change. Therefore
  per-output DSP processing for block2 demonstrably reaches the RCA pre-out
  signal path.
- `UNKNOWN`/inferable: if the peer DSP implements limiter/compression from
  r34/r35 in the same output chain, it should affect RCA pre-out; however
  no DSP firmware/schematic/probe confirms the limiter is in that chain
  rather than speaker-only or post-pre-out. TEST-014/015 nulls are equally
  consistent with dormant/gated limiter, wrong field/scaling, or topology.
  Do not claim "RCA pre-outs bypass limiter" as fact.

## 7. Enable experiment decision (task 8/9)

**Not prepared — static support condition is not met.** No DCP680 Limiter
Enable/Disable control, getter/setter/offset, or serialized enable byte was
found; r35[6] is constant zero and never written; r35[7] varies by
mode/form/template and is not supported as an enable; MCU has no consumer.
Toggling either with raw100 would be unsupported flag exploration (prohibited
no-brute-force/no-blind-scan). No frames, SHAs, or confirmation phrases are
issued for a enable write. Required prior evidence: DSP firmware
(`PXE-DSP APP AV1.08`), USART2 capture, or a static producer/consumer for
r35 tail bytes or a documented DCP menu/command enable handler.

## 8. TEST-015 closure state

- W1 write/ACK/readback/SHA/H1/diff verified; runtime operator report:
  no observable difference at source volume 40/60/80% (qualitative only, no
  numeric values fabricated).
- Combined TEST-014 (raw200) and TEST-015 (raw100) conditionally negative for
  expected DCP680 threshold behavior; scope-limited, not universal disproof.
- **TEST-015 closed — baseline restored:** W2 executed with phrase
  `CONFIRM TEST-015 W2 block=2 record=0x23 r35_w0=420`; readback r35
  `a4013800f4010001`, full-block SHA
  `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`,
  `readback_verified=true`, `h1_unchanged=true`; independent post-write
  backup byte-identical to S0 (`diff=[]`), H1 unchanged; `persisted_verified=false`.
  No W3/W4 repeat executed.
