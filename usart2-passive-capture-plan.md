# Passive USART2 logic-analyzer capture plan (plan only)

Scope: plan for passive capture of ZAC-009 STM32 USART2 traffic to compare
known-working r17/r31 writes against r35 writes. **No writes, no HID/UART
commands, no power cycling/reset induced solely for this plan are authorized
by this document.** Execute only under a separate operator-approved session,
after fresh backups and restore phrase.

## 1. Connection / pinout

- USART2 peripheral: STM32F103 USART2 base `0x40004400`, PA2 = TX
  (MCU -> DSP peer), PA3 = RX (DSP peer -> MCU), GND = common reference.
- Board-specific test pads are **not mapped in the available static files**;
  locate MCU PA2/PA3 before probing (continuity with power off), or use a
  high-impedance SOIC/test-pad clip. Do not assume a header pinout.
- Logic analyzer channels:
  - CH0 = PA2 TX (capture primary MCU->DSP frames)
  - CH1 = PA3 RX (capture DSP->MCU replies, optional sync)
  - CH2 = MCU GND reference (ground lead)
  - Do **not** connect analyzer TX/output to PA3; PA3 is receive and must
    remain high-impedance.
- Common ground: one short ground lead at MCU GND; use a laptop on battery or
  USB isolator if analyzer/PC has another mains ground. Never connect probe
  ground to a BTL speaker terminal.

## 2. Electrical levels

- PA2/PA3 are STM32 USART2 TTL pins: nominal **3.3 V CMOS**, idle-mark
  **high** (~3.3 V), not RS-232 (±12 V) and not 5 V logic.
- Logic analyzer input must be 3.3 V-compatible, high impedance (>=1 MΩ);
  use a 3.3 V buffer/level shifter if the analyzer is 5 V-only.
- Before connecting, with the analyzer ground referenced to MCU GND, verify
  idle voltage with a high-Z DMM: expect ~3.3 V and no negative/excess voltage.
  Abort if >3.6 V, negative, or if the MCU supply is unknown. Probe only
  while powered down, then power up normally.
- UART format/baud (`VERIFIED_STATIC` from ZAC firmware): **57600 8N1**
  (USART2 BRR `0x0271`, PCLK1 36 MHz). Actual on-wire baud is not yet
  measured; capture should smoothly decode at 57600; if not, record and do
  not blind-change the device.

## 3. Sampling and trigger

- Bit time at 57600 = 17.36 µs. Use at least **1 MS/s** (>=17 samples/bit);
  **2 MS/s** preferred (>=34 samples/bit), 4 MS/s if memory allows.
- 8-channel logic analyzer, 3.3 V threshold; trigger on falling edge of PA2.
- 24-byte MCU->DSP frame at 8N1 = 24*10/57600 = **4.17 ms**; bulk/preset
  sends repeat roughly every 10 ms.
- For single-write comparison, capture 100–500 ms around the trigger; for
  boot/bulk, stream to host or capture in >=6 s segments with 2 MS/s
  (12 M samples/channel), limited by analyzer RAM. Save raw `.sr`/CSV and a
  decode log (`usart2-decoder/u2dec.py` can decode `5A 5A 5A EE` frames).

## 4. Expected frame structure

Static serializer `0x080098EC` for group 4 emits a **24-byte MCU->DSP** frame:

`5A 5A 5A EE 51 01 03 04 <block> <record> <F> 08 <8 payload bytes> <block> <record> <xor> AA`

- bytes 0..3 sync `5A 5A 5A EE`; bytes 4..6 `51 01 03`; byte7 group `04`;
  byte8 block (`02` for H3 block2); byte9 record; byte10 F flag
  (`0x200001C1`, normally `00`, can be `01` during bulk/push); byte11 length
  `08`; bytes12..19 raw 8-byte record; bytes20/21 repeat block/record;
  byte22 XOR over bytes4..21; byte23 `AA`.
- Byte 10 is the outbound MCU F flag (a peer-visible header flag, **not** a
  limiter enable or branch gate); group 1/2/3 are
  filtered by serializer, group 4 is sent only when caller invokes it.
- DSP->MCU frames start `7F 7F 7F`; byte16 = `0x5A`; capture both if possible.
- Boot/bulk also sends group 9 handshake frames (`5A 5A 5A EE 51 01 03 09 ...`)
  and group 4 record 0..0x23; use these to validate wiring/baud passively.

### Expected baseline frames (H3, block 2, current restored baseline)

These are statically calculated MCU->DSP frames for baseline payloads. Byte 10
is shown for `F=00`; if the F flag is high, change byte 10 to `01` and increment
the XOR byte accordingly (the displayed F=01 line gives the exact variant).

- r17 `0x11`, baseline payload `07 03 51 02 70 00 00 00`:
  - F=00: `5A 5A 5A EE 51 01 03 04 02 11 00 08 07 03 51 02 70 00 00 00 02 11 78 AA`
  - F=01: `5A 5A 5A EE 51 01 03 04 02 11 01 08 07 03 51 02 70 00 00 00 02 11 79 AA`
- r31 `0x1F`, baseline payload `01 00 58 02 00 00 00 06`:
  - F=00: `5A 5A 5A EE 51 01 03 04 02 1F 00 08 01 00 58 02 00 00 00 06 02 1F 02 AA`
  - F=01: `5A 5A 5A EE 51 01 03 04 02 1F 01 08 01 00 58 02 00 00 00 06 02 1F 03 AA`
- r35 `0x23`, baseline payload `A4 01 38 00 F4 01 00 01`:
  - F=00: `5A 5A 5A EE 51 01 03 04 02 23 00 08 A4 01 38 00 F4 01 00 01 02 23 36 AA`
  - F=01: `5A 5A 5A EE 51 01 03 04 02 23 01 08 A4 01 38 00 F4 01 00 01 02 23 37 AA`
- Historical TEST-015 W1 raw100 payload `64 00 38 00 F4 01 00 01` (reference
  only; **do not replay without a new approved phrase**):
  - F=00: `5A 5A 5A EE 51 01 03 04 02 23 00 08 64 00 38 00 F4 01 00 01 02 23 F7 AA`
  - F=01: `5A 5A 5A EE 51 01 03 04 02 23 01 08 64 00 38 00 F4 01 00 01 02 23 F6 AA`

Note: host USB frames use `55 55 55 DD` framing and are a different layer;
the analyzer sees the MCU->DSP `5A 5A 5A EE` frame above.

## 5. Passive procedure (future approved session only)

1. **Preflight:** record firmware `MLPH-EV1.03`, create fresh remote S0/H1
   backups and local copies; confirm baseline r31/r34/r35 and SHA. Record
   analyzer sample rate, threshold, probe model and trigger settings.
2. **Attach powered-down:** clip PA2, PA3 and MCU GND; verify continuity/
   polarity; power bench normally (do not induce an extra reset).
3. **Capture A — passive boot/bulk:** record full boot handshake and bulk
   group 4 stream with no host write. Decode all 24-byte frames at 57600;
   verify group 9 prefix, record 0x23 appears for all 10 blocks, baseline
   r17/r31/r35 payloads match backups, byte10 F flag state and XOR.
4. **Capture B — known-working r17/r31 reference writes:** in a separately
   approved session, perform the already validated r17 and r31 writes one at
   a time with their own restore, capturing both PA2 TX and PA3 RX; save USB
   reply and USART2 frame together. Compare payload byte-for-byte with the
   host A1 frame and backup; no payload transform is expected.
5. **Capture C — r35 write (only if separately approved):** under a new
   confirmation phrase (not supplied here), capture the r35 write and its
   USART2 frame with the same trigger; do not scan flags or try multiple
   values. Restore immediately and re-audit S0/H1.
6. **Compare:** tabulate for each write: USB ACK/SHA, MCU RAM readback,
   USART2 frame presence/timing, group/block/record/flag, 8 payload bytes,
   XOR, DSP reply (if any), and whether payload equals host write. If r35
   frame is present and unmodified while audible effect is absent, the
   remaining suspect is DSP-side consumer/activation, not MCU transport. If
   r35 frame is absent while r17/r31 appear, investigate dispatch trigger.
   This distinction is passive observation; do not infer enable-bit meaning
   from flag byte 10 (`0x200001C1` is a frame F flag, not a limiter enable).
