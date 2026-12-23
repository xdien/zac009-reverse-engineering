# ZAC-009 USB HID protocol (offline reconstruction)

Confidence **high** means the behavior follows from the Thumb instructions and reconstructed startup tables; it does not mean a frame was captured on the bench. Addresses are image VAs. Any fixture below is a byte-level prediction, not a captured response.

## USB transport

- Both images advertise USB 2.0, `0483:5750`, `bcdDevice=0x0200`, manufacturer and product `Audio_Equipment`, serial string index 3, and one HID interface. Configuration length 41 bytes, HID descriptor v1.10, report descriptor 33 bytes. Device/config/report starts: boot `0x08003D78 / 0x08003D8A / 0x08003DB3`; app `0x0800C46C / 0x0800C47E / 0x0800C4A7`. Descriptor RAM pointers are listed in `evidence/scatter.json`; the strings are not just loose occurrences.
- Interrupt OUT `0x01`, interrupt IN `0x82`, max packet 64 each, interval 1. HID usage page `0x8C`, input usage `0x03`, output usage `0x04`, 64 × 8 bits in both directions. **No HID Report ID item on the wire**. A host API's optional leading zero report-ID placeholder is not a byte of this firmware's report.
- **App RX:** vector slot 36 (`0x08005090`) → `0x08007FFC` → ISR `0x08009F00` → CTR_RX callback table at `0x20000084` (slot for EP1 = Thumb pointer `0x08006199`) → `0x08006198` → copy 64 bytes from PMA logical offset `0x98` (`0x08007BA0`, PMA at `0x40006000`), rearm EP1, feed all bytes to `0x08007D78` with source 0 (`0x080061B6`). The byte parser persists between USB reports. Main loop calls `0x080097A4` at `0x0800C21C` after IRQ delivery.
- **App TX:** `0x0800982C` constructs the response. Source 0 takes the HID branch, copies each 64-byte report via `0x0800A174` to PMA logical offset `0x118`, and makes EP2 TX valid via `0x08008BD0`. Final short chunk is zero-padded; exact multiples have no extra padding report in this routine. The EP2 TX-complete callback `0x080061C8` (pointer at `0x2000006C`) clears the 64-byte pad buffer.
- **Boot:** vector slot 36 (`0x08000090`) → `0x08002E80` → `0x08002DC4`. EP1 OUT callback `0x08000E88` → `0x08001C7C`; foreground `0x080027A4`; response builder `0x0800282C` → PMA `0x118` + EP2 TX; EP2 completion `0x08000EB8`. Boot and app use the same USB identity, so enumeration alone does not identify the active image.

## Long frame (confirmed on USB paths)

| Offset | Size | Meaning / evidence |
|---|---:|---|
| 0–3 | 4 | **`77 77 77 EE`**. App counts `0x77` at `0x08007DCA`, requires exactly 3 before `EE` at `0x08007DD8–0x08007DF8`; TX writes at `0x08009830–0x0800983A`. Boot equivalent `0x08001CF2–0x08001D10`. |
| 4 | 1 | Type. `A1` write/control, `A2` query/operation (some A2 operations have side effects); `51` write ACK, `53` reply, `52` validation error in the foreground handler. |
| 5 | 1 | Logical device address. App requires `frame[5] == *(uint8_t *)0x20000227` at `0x08007E4C–0x08007E56`. Startup scatter initializes it to `01`; `0x08006BC4` restores EEPROM offset `0x14` and normalizes an out-of-range value to `01`. Read/write group `09` command `15` accesses this field. Actual EEPROM contents were not supplied. No equivalent address rejection in the boot byte collector `0x08001C7C`. |
| 6 | 1 | Copied into reply; not assigned a meaning in the traced host paths. |
| 7 | 1 | Group (passed as `r1` at dispatch). |
| 8 | 1 | Opcode in group (passed as `r2`). On groups `03`/`04`, it is a block/channel index instead. |
| 9 | 1 | Subindex for blocks (passed as `r3`). For group `09`, leave semantics open. |
| 10–11 | 2 | Copied into reply. Offset 10 participates in mode selection for block queries (`0x08008092`, `0x080081FC`). Offset 11 unresolved. |
| 12–13 | 2 | Payload length `N`, uint16 little-endian; no report boundary assumed by collector. |
| 14…13+N | N | Payload. |
| 14+N | 1 | XOR of bytes `[4, 14+N)`. See `0x08005B2C`, `0x0800983C–0x0800987C`, boot `0x08000848`/`0x0800282C`. Not authentication and not a CRC. |
| 15+N | 1 | `AA` terminator. Total frame length `N + 16`; USB padding follows outside the frame. |

Notes: The app stages a completed frame after address match, then checks XOR and `AA` in foreground. A frame at the wrong address is not queued; a completed long frame that fails the foreground checks goes through the `0x52` branch at `0x080097CA–0x080097D6`. Do not assume the echoed fields are current for that branch, since it branches before copying the validated header. `0x08007D78` also recognizes a distinct short **`55 55 55 DD`** form, collecting seven post-sync bytes and testing `A5`. The short form has separate state consumed by `0x0800AAA4` and may be recognized through the shared ingress parser. The `0xCC` operation here is on the long form, not the short form.

## `09/CC` and version `09/04`

In the app, `0x08009806–0x0800980E` selects `A2`; `0x0800802C` handles group `09`. `0x08008536 → 0x08008638 → 0x0800878A` is the `CC` arm. If `RAM[0x20000168] == 1` it returns without TX. Otherwise it writes payload `00`, length 1, then sets type `53` and calls the response builder. The same RAM byte is cleared by main at `0x0800C24C`. **There is no comparison against an 8-byte zero payload in this CC arm, and it does not itself open a session by setting that flag.** `09/04` is a separate query returning the 11 bytes `MLPH-EV1.03` from `0x08008000` (`0x080085EE`, length bound at `0x080085F6`). It does not branch through the `CC` handler. A sibling app may still choose to issue both in sequence.

Assembly-normalized pseudocode (Ghidra misses some implicit argument propagation; `listing.tsv` is authoritative):

```c
// 0x080097A4, simplified to the validated A2 path
if (frame_ready) {
    frame_ready = 0;
    if (xor_valid(rx) && rx.terminator == 0xAA) {
        copy(tx + 5, rx + 5, 7);
        if (rx[4] == 0xA2)
            dispatch_a2(rx[6], rx[7], rx[8], rx[9], rx[10], rx[11], load_le16(rx + 12));
    }
}
// 0x08008536 → 0x0800878A → 0x0800853E, app group 09 CC
if (gate_20000168 == 1) return;
tx[14] = 0; store_le16(tx + 12, 1); tx[4] = 0x53;
build_and_send(tx);
```

`evidence/protocol_fixtures.json` contains clean-state predictions (default address `01`, unassigned request fields set to zero) and their 64-byte forms. For example the **app ACK** before padding is `77 77 77 EE 53 01 00 09 CC 00 00 00 01 00 00 96 AA`. The boot arm `0x08001C02 → 0x08001C5A` also checks a local flag (`0x2000014B`), but branches through `0x08001C0C`, overwriting the temporary reply length with zero. It emits an **empty** `53` reply if not suppressed. The boot version branch copies `boot-V1.02` but reaches the same length-zero store; do not claim that the string is in the boot wire reply. See the branch and store in the listing rather than the decompiler's inferred call parameters.

## Comparison with sibling software

- CHS `68 68 68 EE` and Alpine PXE `7C 7C 7C EE`: shared family layout/XOR and `09/CC`, but neither prefix is accepted by the traced HID state machine. Their reported version prefixes also differ from `MLPH-EV1.03`.
- **`5A 5A 5A EE` is real, but not the host HID header.** Application routine `0x080098EC` emits it with `51` via `0x08009A4C`; its USART2 base literal at `0x08009A6C` is `0x40004400`. Calls from apply/preset paths (`0x080089E0`, `0x0800A1A0`) move parameter records over this UART. A raw byte search found no contiguous four-byte literal because writes use separate immediate instructions. This route is downstream of the MCU; it does not establish which chip is physically wired to USART2.
