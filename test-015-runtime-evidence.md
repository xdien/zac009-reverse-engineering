# TEST-015 — Aggressive low-threshold limiter validation (runtime evidence)

Firmware `MLPH-EV1.03`. Same bench: Optical Left only, 1 kHz sine, CH1 H1
reference RCA, CH2 H3 target RCA, Time Alignment = 0, Polarity = Normal,
speaker power outputs disconnected. Only H3 Bank04 block2 record `0x23` (r35)
word0 was changed; all other bytes/enable flags untouched.

## 1. W1 write audit (VERIFIED_RUNTIME)

- Pre-write baseline backup `test015-prep-b02-20261227T012727Z`, 296 B, SHA-256
  `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`;
  r35 `a4013800f4010001`, r31 `0100580200000006`, r34 `03003800f4010100`.
- H1 backup SHA-256 `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`;
  stayed identical after W1.
- Operator phrase `CONFIRM TEST-015 W1 block=2 record=0x23 r35_w0=100`.
- TX frame `77 77 77 EE A1 01 00 04 02 23 00 00 08 00 64 00 38 00 F4 01 00 01 25 AA`.
- ACK type `81`, address 1, slot 0, group 4, opcode 2, block 2,
  record/selector 35, echo `0000`; `ack_ok=true`.
- Readback r35 `64003800f4010001`; r31 `0100580200000006`; full-block SHA-256
  `3a67d72c70fe89f28eb3392251cfa64bf98013fba85cac2293ca66d674654930`;
  `readback_verified=true`, `writes_sent=1`, `h1_unchanged=true`,
  `persisted_verified=false`.
- Independent local post-write backup `post-t015-w1-b02-20261227T012952Z`:
  only `0x118 A4→64`, `0x119 01→00` differ from baseline; r31/r34/r35 bytes
  2..7 and all other 294 bytes unchanged.

## 2. Operator observation (qualitative only)

- Operator reports **no observable difference at source volume 40%, 60%, and
  80%** with r35 word0 raw `100`. No exact voltage measurements were provided;
  **none are fabricated or inferred here**. No normalized dB table is claimed
  for TEST-015.
- Combined TEST-014 (raw200) and TEST-015 (raw100) results do not support the
  expected DCP680 conditional threshold behavior under current bench
  conditions. This is a scope-limited conditional negative, not universal
  disproof: alternate scaling/gating/enable state, wrong field, frequency/
  channel/amplitude range, or downstream-only topology remain possible.
- Conditional nominal prediction for raw100 (~219.2 mVpp) was ~0 dB at 40%,
  ~−4.66 dB at 60%, ~−12.06 dB at 80%; the operator observed no observable
  difference. Because no numeric mVpp were captured, no residual/attenuation
  number is reported.

## 3. Restore status — **PENDING**

- **Final W2 restore has NOT been executed.** No `CONFIRM TEST-015 W2 ...`
  phrase was sent and the task instructed stop before hardware writes.
- Read-only check after the user's closure message still shows live bench at
  A1: block SHA `3a67d72c70fe89f28eb3392251cfa64bf98013fba85cac2293ca66d674654930`,
  r35 `64003800f4010001`.
- Dry-run W2 (no bytes sent) shows restore target:
  payload `a4013800f4010001`, SHA
  `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`,
  frame `77 77 77 EE A1 01 00 04 02 23 00 00 08 00 A4 01 38 00 F4 01 00 01 E4 AA`.
  Phrase required: `CONFIRM TEST-015 W2 block=2 record=0x23 r35_w0=420`.
- W2 completion/readback/H1-integrity audit remains unverified until an
  authorized W2 write is executed. Therefore TEST-015 is **runtime-observed
  but NOT fully closed**; pending restore phrase.

## 4. Next investigation

Static follow-up is being prepared separately: DCP680 Limiter Enable/Disable
GUI handlers and serialization, r35[6]=00 / r35[7]=01 semantics, word1=56 /
word2=500 possible attack/release, all-channel/mode defaults, and STM32→DSP
USART2 forwarding evidence. No hardware writes are authorized.
