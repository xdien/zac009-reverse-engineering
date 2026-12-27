# ZAC-009 — Deep static analysis of MCU-to-DSP forwarding

**Firmware:** MLPH-EV1.03 (`verified-run/input/flash_64k.bin`, SHA-256 `97a5085c…b2386`)
**Initial RAM snapshot:** `verified-run/evidence/app_init_ram.bin` (SHA-256 `1c133769…2642`)
**Scope:** static firmware analysis plus isolated offline emulation. No hardware access, USB/UART traffic, EEPROM write, firmware flash, preset change, or device configuration change.

Evidence labels used below: **VERIFIED_STATIC**, **OFFLINE_EMULATED**, **INFERRED**, **UNKNOWN**. Physical wire behaviour and DSP acceptance are **UNKNOWN** and are not implied by emulator output.

## 1. Answer

**VERIFIED_STATIC:** Bank04 record `0x23` (`r35`) written through an A1 group-04 single-record host command with slot 0 takes the **same generic execution path** as records `0x11` (`r17`), `0x1F` (`r31`) and `0x22` (`r34`). There is no record-specific branch for `0x23`:

1. the live payload is copied to `0x20000DA6 + block*0x128 + record*8`;
2. the fresh RAM bytes are serialized and transmitted immediately over USART2 before the host ACK is built;
3. all eight payload bytes are emitted verbatim, with no transformation;
4. the frame is repeated by other legitimate paths (startup bulk, batch re-send, block-apply and timed main-loop retransmit) and is not bulk-only;
5. the MCU never waits for a DSP response before forwarding or ACKing the host.

Only two record-sensitive guards exist in the group-04 handler: `record <= 0x24` (`0x0800A36E`) and `record == 0x24` skips forwarding (`0x0800A412`). `0x23` passes both. Only `record == 0x24` is a RAM-only local record. `0x08009E64` is a three-instruction USART2 data-register write helper, not a DSP response parser.

**OFFLINE_EMULATED (limited):** Unicorn executed the real ingress parser, XOR checker, dispatcher, handler and serializer with explicit stubs. Synthetic block-0 r17/r31/r35 frames and the exact block-2 r35 TEST-014/015 payloads all produced the predicted 24-byte frames and the same path/call sequence. Stubs and limits are listed in §6; physical USART2 wiring, ACK bytes at runtime, EEPROM persistence and DSP acceptance were not emulated.

**Consequence for TEST-014/015:** the negative listening result cannot be explained by the MCU dropping, deferring, filtering or transforming record `0x23`. The unresolved question moved to DSP-side interpretation and the far-end meaning of record `0x23` (and possibly of the F flag at frame offset 10), both **UNKNOWN**.

## 2. Annotated call graph

### 2.1 Live USB HID A1 write

```
USB HID EP1 receive / interrupt
  └─ 0x08006198  HID ingress
       └─ 0x08007D78  USB frame ingress parser (one byte per call)
            • sync / XOR / length checks, host address 0x20000227
            • sets frame-ready 0x20000162 = 1
            └─ 0x080097A4  USB dispatcher
                 └─ 0x0800A1A0  A1 handler (group 4 branch: 0x0800A368..0x0800A4B6)
                      ├─ bounds: block <= 0x0A, record <= 0x24
                      ├─ slot handling: slot > 6 coerced to 0; slot 1..6 goes to
                      │    0x08006B48 direct EEPROM block upload (no RAM/forward)
                      ├─ slot 0:
                      │    copy 8 bytes → 0x20000DA6 + block*0x128 + record*8
                      │    PC 0x0800A408 for the 8-byte copy
                      ├─ 0x080098EC(group=4, block, record)  USART2 serializer
                      │    ├─ 0x08009A4C(byte)  per-byte transmit helper
                      │    │    ├─ 0x08009D1C  poll USART2 TC
                      │    │    └─ 0x08009E64  DR write helper → 0x40004404
                      │    └─ 24 output bytes: 5A 5A 5A EE ... AA
                      ├─ dirty/retransmit flags:
                      │    0x20000200=0, 0x200001D8=1, 0x200001F4=0,
                      │    0x20000238 |= 0x20 << block,
                      │    triplet (0x200001E4,E5,E6) = (4, block, record)
                      ├─ 0x0800982C  local USB host ACK type 0x51 (after USART2 TX)
                      └─ branch record == 0x24: ACK only; no USART2 forward/flags
```

`0x080098EC` builds the frame at USART2 offset 10 from flag byte `0x200001C1`; it reads that byte twice (`0x0800994C`, `0x08009962`) and never branches on it. There are 16 literal-resolved listing rows touching `0x200001C1`: 2 reads and 14 writes, all writers setting only 0 or 1. It is therefore a peer-visible frame flag, **not** a limiter-enable gate or a forwarding-suppression branch. A normal single A1/04 write has host flag byte `0x00`, so the emitted F byte is normally 0. EBUSY-style concurrency does not change this path.

### 2.2 Other paths that transmit the same saved record

- Startup bulk: `0x080089E0`, ten blocks × records `0..0x23`, F flag temporarily 1.
- Long-payload A1 batch re-send (`payload length > 8`): `0x0800A430`, records `0..0x23` for one block, F=1.
- A2 group-4 block apply: `0x0800802C` / `0x080084C4`, records `0..0x23`.
- Main-loop retransmit: `0x0800C1EC` at `0x0800C2EA` when `0x200001F6 > 3` and `0x2000000E == 0`, re-sending the saved `(4, block, record)` triplet. The main loop also flushes dirty EEPROM blocks after the `0x200001F4 > 0x14` count (`FUN_080073F8(0,0)` → `0x9A0 + block*0x128`).

### 2.3 Mode handling

`0x0800A0C0` (mode-apply) is the only mode special case: mode `0x02` sets PB9 via BSRR; mode `0x04` and other values reset PB9 through BRR. Mode apply sends only group-9 frames and never touches Bank04. The Bank04 copy/serialize path is not gated by mode, slot-specific except for the slot 1..6 EEPROM branch above, or by record identity.

## 3. Track A — USB A1 execution and branches

- Ingress parser: `0x08007D78`; XOR/length checks; host address must match `frame[5] == 0x20000227`; dispatcher `0x080097A4`; A1 handler `0x0800A1A0`.
- Handler parameters are `frame[6]=slot`, `frame[7]=group`, `frame[8]=block`, `frame[9]=record`, payload length at body `+0x0c..+0x0d`, and host flag byte at body `+0x0a`.
- Group-04 branch: `0x0800A368–0x0800A4B6`.
  - `block > 0xA` / `record > 0x24` return silently with **no ACK**.
  - `record == 0x24` writes the RAM copy, then returns after ACK without forwarding.
  - `record 0x00..0x23` call the same serializer. No per-record branches exist for `0x11`, `0x1F`, `0x22` or `0x23`.
- RAM destination: `0x20000DA6 + block*0x128 + record*8`. For block 2, the block base is `0x20000FF6`; r35 is at `0x2000110E..0x20001115`.
- Dirty/scheduling state is written **after** the USART2 transmit completes, then the local ACK is emitted. The ACK is independent of any DSP response; the A1 path and serializer do not read a DSP reply.
- The complete list of 31 conditional branches affecting record `0x23` is in the Track A report, §8. Key conditions are `frame[6]` slot clamp, `slot == 0`, `group == 4`, `block <= 0xA`, `record <= 0x24`, `record != 0x24`, payload length `<= 8`, and the flag byte path. No branch tests `0x23` specifically.

Full report: [mcu-to-dsp-track-a-usb-execution.md](mcu-to-dsp-track-a-usb-execution.md).

## 4. Track B — bank-to-wire payload path and F flag

- Serializer: `0x080098EC(group, block, record)`.
- Frame bytes: `5A 5A 5A EE | 51 01 03 | group | block | record | F | 08 | 8 payload bytes | block | record | xor8 | AA` (24 bytes total).
- `F` is sampled from `0x200001C1` at `0x0800994C` / `0x08009962`; it is emitted at USART2 frame offset 10 (the 11th byte) and included in the XOR. It is not compared or branched on in MCU code. All 14 writer sites set only 0/1. Default RAM is 0; it pulses to 1 only during bulk/batch/block-apply or when the A1 host flag byte is 1, then clears. Its DSP-side meaning is **UNKNOWN**.
- All eight payload bytes are copied from Bank04 and passed to the serializer without modification or masking; the 8-byte record at `0x20000DA6 + block*0x128 + record*8` is preserved verbatim.
- USART2 setup: APB1 PCLK1 = 36 MHz (`0x08008C7A`); `USART2_BRR (0x40004408)` written with `0x0271` at `0x08009E50` (`0x04E2` is USART1/PCLK2). Result: **57600 baud, 8N1**.
- Individually verified transmit primitive: `0x08009A4C(byte)` → `0x08009E64(0x40004400, byte&0x1FF)`; `0x08009E64` is `ubfx r1,r1,#0,#9; strh r1,[r0,#4]; bx lr`.
- `0x08009E64` is **not** a response parser. The application response consumer is the USART2 RX interrupt handler `0x08009C30` (`app_vector_54`).

Full report: [mcu-to-dsp-track-b-dsp-forwarding.md](mcu-to-dsp-track-b-dsp-forwarding.md).

## 5. Track C — DSP replies, status flags and modes

- Application DSP frames are `7F 7F 7F` + 17 payload bytes (20 bytes total). The parser is `0x08009C30`; the boot-phase 14-byte variant is `0x08002B58`.
- There is no record ID, block ID, length byte, checksum or timeout in that parser. It therefore cannot provide a per-record ACK, NAK or error status.
- Only three payload bytes have named MCU effects: `payload[14]` → `0x20000802`; `payload[15]` → `0x20000803`, comparing against cached `0x200001C2`, resetting the 16-bit counter at `0x200001C4` on change and driving `G0[2]` (`0x200019DA`) bit 1 from `payload[15] & 0x30`; `payload[16]` → `0x20000804`, with `== 0x5A` setting peer-ready flags `0x200001BF` and `0x200001C0`. Those meanings are peer-level **UNKNOWN**.
- There is no per-record MCU/DSP acknowledgement or rejection. The USB `0x51` ACK is local and is produced after the serializer writes the frame to USART2. The main-loop retry is time-based, not status-based.
- Startup bulk sends all blocks/records including r35 with F=1, while a normal live single A1 write uses F=0. Both use the same serializer and payload layout.
- Modes `0x02` and `0x04` differ only in PB9 handling in `0x0800A0C0`; no Bank04/r34/r35 mode-specific MCU path was found. Any DSP-side mode interpretation remains **UNKNOWN**.

Full report: [mcu-to-dsp-track-c-dsp-response-mode.md](mcu-to-dsp-track-c-dsp-response-mode.md).

## 6. Track D — offline emulator

Feasible with Unicorn 2.1.4 (Thumb) in an isolated scratch virtual environment. The harness loads the 64 KiB flash and `app_init_ram.bin`, feeds complete 64-byte HID reports through the real ingress parser `0x08007D78` → dispatcher `0x080097A4` → handler `0x0800A1A0` → serializer `0x080098EC`, and hooks writes to `0x40004404` to capture outgoing USART2 bytes.

Observed output frames:

| Case | Outgoing USART2 frame (hex) |
|---|---|
| r17 synthetic | `5a 5a 5a ee 51 01 03 04 00 11 00 08 11 22 33 44 55 66 77 88 00 11 d7 aa` |
| r31 synthetic | `5a 5a 5a ee 51 01 03 04 00 1f 00 08 a1 b2 c3 d4 e5 f6 07 18 00 1f 57 aa` |
| r35 synthetic | `5a 5a 5a ee 51 01 03 04 00 23 00 08 0f 1e 2d 3c 4b 5a 69 78 00 23 5f aa` |
| r35 block 2, raw200 (TEST-014) | `5a 5a 5a ee 51 01 03 04 02 23 00 08 c8 00 38 00 f4 01 00 01 02 23 5b aa` |
| r35 block 2, raw420 (baseline) | `5a 5a 5a ee 51 01 03 04 02 23 00 08 a4 01 38 00 f4 01 00 01 02 23 36 aa` |
| r35 block 2, raw100 (TEST-015) | `5a 5a 5a ee 51 01 03 04 02 23 00 08 64 00 38 00 f4 01 00 01 02 23 f7 aa` |

For block-0 r17/r31/r35 the emulator reports identical coverage (63 basic blocks), identical call counts/order, one serializer call, 24 DR writes per frame, and exact 8-byte Bank04 preservation. For the exact TEST-014 block-2 raw200 case the data write is at `0x2000110E` by instruction `0x0800A408`, and the same path is used for r17/r31/r35.

**Stubs and unsupported assumptions:** USB ACK builder `0x0800982C` is stubbed (so ACK bytes/timing are not emulated); EEPROM page write `0x08006B48` is stubbed; preset probe `0x08007C34` returns 1; USART2 status is preloaded with TC (`0x40`); no DSP RX, interrupts, DMA, physical timing, or EEPROM persistence. The initial RAM image is a snapshot and the stack is placed at `0x20005000`. All results are **OFFLINE_EMULATED (limited)**, not wire evidence.

Tool: `python-zac009/tools/mcu_a1_offline_emulator.py`; unittest `python-zac009/tests/test_mcu_a1_forwarding.py`. The emulator itself is read-only with respect to the repository and firmware and requires `unicorn` only when run; the test skips if Unicorn is unavailable.

Full report: [mcu-to-dsp-track-d-offline-emulation.md](mcu-to-dsp-track-d-offline-emulation.md).

## 7. Record-by-record forwarding comparison

| Record | Name | Host group-04 live path | RAM copy | USART2 frame | ACK after TX | Notes |
|---|---|---|---|---|---|---|
| `0x11` | PEQ | same generic path | yes | yes, 8 bytes verbatim | yes | runtime-verified reference |
| `0x1F` | Time Alignment / Polarity | same generic path | yes | yes, 8 bytes verbatim | yes | runtime-verified reference |
| `0x22` | r34 threshold/parameters | same generic path | yes | yes, 8 bytes verbatim | yes | record identity is not a branch |
| `0x23` | r35 limiter | same generic path | yes | yes, 8 bytes verbatim | yes | same path; DSP meaning UNKNOWN |
| `0x24` | r36 | bounds allowed, but `record == 0x24` branch | yes | **no** (skipped) | yes | ACK-only after RAM copy |

## 8. ACK timing and semantics

The A1 handler executes the RAM copy, serializes the frame to USART2 (including polling per byte), writes the dirty/resend flags, and only then builds the local USB ACK (`0x51`). The serialized forward is therefore **before** the ACK. The ACK does not wait for, read, or check any DSP response; an early-return bounds error produces no ACK. The DSP's own reply is limited to the `7F 7F 7F` mechanism in §5 and is not a per-record acknowledgement.

## 9. Evidence classification and TEST-014/015 ranking

| Claim | Label |
|---|---|
| Live A1 group-04 slot-0 r35 is copied and serialized through the generic record path | VERIFIED_STATIC |
| r35 uses no record-specific branch and all eight bytes are preserved | VERIFIED_STATIC |
| ACK is emitted after USART2 serialization and is independent of DSP response | VERIFIED_STATIC |
| F at `0x200001C1` is a frame flag, not a forwarding gate | VERIFIED_STATIC (MCU side) |
| F's meaning and r35's effect inside the DSP | UNKNOWN |
| Block-0 r17/r31/r35 and block-2 raw200/raw420 output frames match the model | OFFLINE_EMULATED (limited) |
| Physical USART2 wiring/levels and actual DSP acceptance | UNKNOWN |
| Persistent EEPROM state after writes | Not verified; persistence requires separate power-cycle/EEPROM readback evidence (`persisted_verified=false`) |
| TEST-014/015 negative means MCU forwarding failed | **Contradicted** by static and offline evidence |
| TEST-014/015 negative is caused by DSP-side handling of r35 or its coupled value | Best remaining hypothesis; **INFERRED**, not proven |

Ranked explanations for the negative listening result (all static/offline-compatible):

1. **DSP-side record semantics / processing state (highest likelihood):** the DSP receives r35 but does not act on it under the tested conditions, or the audible limiter change is below observation thresholds. This is supported by the fact that MCU forwarding is proven and there is no MCU branch/filter for r35.
2. **Parameter interpretation / coupled constraints in the DSP:** the DSP may require r35 fields or companion r34/r35 values to satisfy an internal constraint. The earlier DCP680 coupling is **not** transferable as proof for ZAC DSP behaviour; ZAC Bank04 block-2 static data has `r34[0] = 0x0003`, not the DCP680 default 300, so the DCP680 argument must not be overclaimed.
3. **Route/observation issue:** the limiter may act on a different path than the measured RCA pre-out, or source content/volume did not exceed the effective threshold. This is **UNKNOWN/INFERRED**; no physical voltage measurements were fabricated.
4. **Persistence or power-cycle issue:** the write was RAM-confirmed but EEPROM persistence was not verified; this would explain state loss after restart, not the immediate listening result.

The prior DCP680 static work remains useful as a separate-component constraint model only. It does not establish a ZAC runtime rule.

## 10. Proposed next step (no hardware write)

No new write experiment is justified by this static evidence. The highest-value non-invasive step is to obtain the DSP-side documentation or a read-only USART2 capture of a known-good write (ideally r17/r31 alongside r35) on accessible test pads. A physical capture must use the known 57600 8N1, idle-high 3.3 V TTL USART2 pins PA2 (MCU TX) / PA3 (RX), and must not drive the analyzer TX into PA3. See `usart2-passive-capture-plan.md` for the pin/probe plan. Do not lower thresholds, scan flags, inject traffic, or power-cycle as part of this analysis.

## 11. Corrections to earlier notes

- `python-zac009/docs/limiter-analysis.md`: group 3 returns before any store to `0x200001D9`; it does not clear that byte. Also, `0x08009E64` is the USART2 DR writer, not a response parser.
- `python-zac009/docs/input-source-analysis.md`: `payload[15]` is the byte compared with cached `0x200001C2` and used for `G0[2]` bit1; `payload[14]` is the separate store to `0x20000802`.
- `python-zac009/docs/bt-autoswitch-catalogue-b.md`: `0x200001D9` is write-only (no reader); the main loop clears it after a retransmit, it is not a pending-retransmit gate.
- `r33-write-analysis.md`: the retransmit is controlled by the main-loop counter (`0x200001F6 > 3`) and `0x2000000E == 0`, not by `0x200001D9 == 1`.
- `0x200001C1` should be described as an outbound **F flag** at USART2 offset 10, not as a limiter-enable gate.
- All earlier references to "ACK type 81" in decimal notation correspond to `0x51`; use hex consistently.

## 12. Reproduction

Static evidence and full citations: Track A/B/C reports above; detailed branch table in Track A §8. Offline checks:

```bash
cd /home/xdien/workspaces/zac009-core-sdk
python3 -m pytest -q python-zac009/tests/test_mcu_a1_forwarding.py
# with Unicorn available in a Python environment:
python3 python-zac009/tools/mcu_a1_offline_emulator.py --out /tmp/mcu_a1_results.json
```

The unittest skips cleanly when `unicorn` is not installed; the scratch verification used Unicorn 2.1.4 and reported `CHECKS: PASS`.
