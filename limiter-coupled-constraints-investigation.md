# Limiter & Compression — coupled threshold constraints and DCP680 object trace

Date: 2026-12-27. Scope: static analysis of `/home/xdien/zac-chs-re-ghidra/DCP680.exe`
plus existing ZAC runtime evidence. No new hardware writes, no blind parameter
scanning. Grades: `VERIFIED_STATIC` (PC app or ZAC MCU image),
`VERIFIED_RUNTIME`, `HYPOTHESIS`, `UNKNOWN`.

## 0. Key conclusions

1. TEST-015 final restore is complete and independently audited: bench is
   byte-exact S0 baseline, no W3/W4 executed (section 1).
2. DCP680 object `+0x1E76` is the right-column row-0 field (UI also labels it
   `Level`), default raw **300**, range **[0,360]**. It is clamped to
   `<=` the left-column `Level` (`+0x1E6E`, default 420), and the left Level
   handler clamps upward to `>= +0x1E76`. The row-column coupling is real in
   the **DCP680 GUI**, not a probe of ZAC DSP behavior.
3. DCP680 dialog 108 has **no Enable/Disable checkbox/radio/button**; hidden
   combos are unrelated or unknown. Full layout is in section 3.
4. DCP680 writers serialize all four right-column numeric fields in **r34**,
   but the byte order is `[u16 right-row0][u16 right At.Time][u16 right
   Re.Time][u8 Ratio][u8 uninitialised]` — **not**
   `[Threshold][Ratio][At.Time][Re.Time]`. r35 serializes the three
   left-column numeric fields in bytes 0..5 and never writes bytes 6/7.
5. Do **not** transfer the DCP680 constraint to ZAC as an established fact.
   On ZAC block2, r34 word0 is `03 00` (channel-ID-like), not `300`. If the
   coupled schema existed, Level 100/200 would satisfy `>= 3`; the actual
   violation is only against the DCP680 default threshold 300. Whether ZAC's
   DSP interprets r34 word0 as a threshold is `UNKNOWN`.
6. Invalid combinations can be blocked by the DCP680 UI, but the setters have
   no intrinsic clamp and MCU/USB transport is raw pass-through. DSP rejection,
   clamping or ignoring is `UNKNOWN`; the TEST-014/015 nulls fit several
   hypotheses equally.

## 1. TEST-015 restore audit — complete

- W1 (`r35 word0 raw420→100`) was executed and verified:
  payload `64 00 38 00 F4 01 00 01`, ACK type `81`/echo `0000`, readback SHA
  `3a67d72c...654930`, H1 unchanged. Operator report: no observable change at
  source volume 40/60/80% (qualitative only; no fabricated mVpp/dB table).
- W2 (`CONFIRM TEST-015 W2 block=2 record=0x23 r35_w0=420`) was executed
  after the separate operator phrase. Readback r35 `a4013800f4010001`, r31
  `0100580200000006`, block SHA
  `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`,
  diffs only `0x118 64→A4`, `0x119 00→01`, ACK `ack_ok=true`,
  `readback_verified=true`, `h1_unchanged=true`, `persisted_verified=false`.
- Independent post-write backup audit:
  `post-t015-w2-b02-20261227T014147Z/block-04-b02.bin` is byte-identical to
  `test015-prep-b02-20261227T012727Z/block-04-b02.bin` (`diff=[]`); H1 backup
  also unchanged. No W3/W4 repeat was executed.
- Docs committed/pushed as `b4cdade docs: close TEST-015 with verified baseline restore`.
  **TEST-015 is closed.**

## 2. `+0x1E76` trace — constructor, GUI, getters, setters, sync, serializer

### 2.1 Object and defaults (`VERIFIED_STATIC`)

Constructor/init path `0x4AF390` (`0x4AF478` etc.) lays out the limiter object:

| Field | Offset | Default | Range in dialog 108 |
|---|---:|---:|---:|
| Left Level | `+0x1E6E` | `0x1A4` = 420 | [0,420] |
| Left At.Time | `+0x1E70` | `0x38` = 56 | [0,206] |
| Left Re.Time | `+0x1E72` | `0x64` = 100 | [50,5000] (handler subtracts 50) |
| Right row-0 / threshold candidate | **`+0x1E76`** | **`0x12C` = 300** | **[0,360]** |
| Right At.Time | `+0x1E78` | `0x38` = 56 | [0,206] |
| Right Re.Time | `+0x1E7A` | `0x64` = 100 | [50,5000] (handler subtracts 50) |
| Ratio | `+0x1E7C` (u8) | 1 | [1,191] |
| r34 tail byte 7 | `+0x1E7D` (u8) | none / uninitialised | no reference anywhere |

Other traces of the same offsets in copy/clone helpers (`0x4B35A8`,
`0x4B371C`, `0x4B5DF9`, sync `0x4B07E8`) copy the 8-byte pair
`[+0x1E76..+0x1E7D]` between objects; they are not independent validation or
new value writers.

### 2.2 GUI handlers and clamp (VERIFIED_STATIC)

- Right row-0 edit `9500+i` / updown `9540+i`, for channels `i=0..7`.
  Handler wrapper `0x43BBC0` -> `0x403F53` -> leaf `0x43B8C0`.
- Leaf `0x43B8C0` calls Level getter thunk `0x4013FC -> 0x4B19A0`
  (`mov ax,[eax+0x1E6E]` at `0x4B19C0`) and clamps the proposed right value
  to `<= Level`, then calls setter thunk `0x4021B2 -> 0x4B0370`.
- Setter `0x4B0370`: signed-16 compare at `0x4B0390`, store word at
  `0x4B03A3` (`[edx+0x1E76]`), then marks timestamp `[+0x1EAC]` at
  `0x4B03BB`. No explicit range clamp inside the setter itself.
- Left Level edit `5620+i` / updown `5650+i` -> leaf `0x43A500` clamps
  proposed Level to `>=` threshold getter. Getter thunk `0x402EF5 -> 0x4B1860`
  reads `[+0x1E76]` at `0x4B1880`; Level setter thunk `0x401127 -> 0x4B0540`
  stores `+0x1E6E`.
- Group sync `0x4B0700` copies two dwords `[+0x1E76..+0x1E7D]` to peer
  objects in the same group via helper `0x404921`; `0x4B0820` copies three
  words `[+0x1E6E..+0x1E73]`. These are copy operations, not validators.
- `0x4B3EC0` copies `[+0x1E76]` and `[+0x1E7A]` dwords into serialized
  r34 bytes: threshold/right At are in the first dword and right Re/Ratio/
  byte7 in the second.

### 2.3 What `+0x1E76` is not

No instruction in the limiter handler path reads a limiter-enable flag; the
value is only a signed 16-bit numeric parameter. The DCP680 resource label
for both row-0 columns is **`Level`** (statics `5600` and `5603`), not a
separate `Threshold` caption; `Threshold` is a candidate name from the broader
schema, not a dialog caption. There is no static evidence that changing
`+0x1E76` is gated by `r35[6]`, `r35[7]`, or any other byte.

## 3. DCP680 dialog 108 — full decoded resource (`VERIFIED_STATIC`)

Resource `RT_DIALOG` 108, title empty, **153 items**: 57 edit controls
`ORD:129` (plus 57 `msctls_updown32` spinners), 18 statics `ORD:130`, 13
combos `ORD:133`, 8 buttons `ORD:128`. There are **0 push buttons, 0
checkboxes, 0 radio buttons, 0 toggles**.

### 3.1 Layout and labels

- 8 group boxes `5610..5617`, captions `CH1..CH8 Limiter && Compression`,
  arranged 4 groups on row 1 (CH1–CH4) and 4 on row 2 (CH5–CH8).
- Each group contains two numeric columns:
  - **left column** (Limiter): `Level` (row 0), no Ratio cell,
    `At.Time` (row 2), `Re.Time` (row 3);
  - **right column** (Compression candidate): `Level` (row 0), `Ratio`
    (row 1), `At.Time` (row 2), `Re.Time` (row 3).
- Row labels are shared across the four groups in a row:
  `Level` ids `5600`/`5603`, `Ratio` ids `9136`/`9137`, `At.Time` ids
  `5601`/`5604`, `Re.Time` ids `5602`/`5605`.
- For channel `i=0..7` (IDs at base + `i`):
  - left edits `5620+i` (Level), `5630+i` (At.Time), `5700+i` (Re.Time),
    spinners `5650+i`, `5660+i`, `5710+i`;
  - right edits `9500+i` (row 0), `9510+i` (Ratio), `9520+i` (At.Time),
    `9530+i` (Re.Time), spinners `9540+i`, `9550+i`, `9560+i`, `9570+i`.
- The top/foreign section has `NoiseGate` static `2062`, `Source` static
  `2061`, visible combo `2063`, edit `2059`, spinner `2060`. Message map:
  `2063 -> 0x43A420` is a no-op; `2059 -> 0x43A450` reads unrelated
  `+0x8E...` fields. It is not a limiter Enable control and does not touch the
  `0x1E6E..0x1E8C` block.
- Hidden/unpopulated combos: `5640..5645` (style `0x40010003`, no
  `WS_VISIBLE`) map to Re.Time leaf `0x43AC80` with channel-like args 0..5;
  `9130..9135` map to leaf `0x43B5B0`, writing flags `+0x1E88/+0x1E8C` and
  inverse bytes `+0x1E7F/+0x1E80`, serialized in the separate group-3
  record `0x20` path (`0x4D5940`/`0x4D5A30`), not r34/r35. Their real purpose
  is `UNKNOWN`.
- Empty/placeholder statics `2513..2520` sit under the edit areas (hidden or
  layout-only; no message-map binding found).

### 3.2 Control-to-field dependency map

| UI control (per i) | Handler -> leaf | Object field | DCP default | Coupling / display |
|---|---|---:|---:|---|
| `5620+i`/`5650+i` left Level | `0x43A500` -> `0x4B0540` | `+0x1E6E` u16 | 420 | clamped `>= +0x1E76`; display `0.1*raw−30` dBu |
| `5630+i`/`5660+i` left At.Time | `0x43A910` -> `0x4B05C0` | `+0x1E70` u16 | 56 | range [0,206]; `raw<=6 -> (raw+3)*0.1 ms`, else `raw−6 ms`; raw56 -> 50.0 ms |
| `5700+i`/`5710+i` left Re.Time | `0x43AC80` -> `0x4B0640` | `+0x1E72` u16 | 100 | [50,5000], stores spin−50; formatter semantics `UNKNOWN` |
| `9500+i`/`9540+i` right row-0 | `0x43BBC0` -> `0x43B8C0` -> `0x4B0370` | `+0x1E76` u16 | **300** | clamped `<= +0x1E6E`; range [0,360]; no separate dialog caption |
| `9510+i`/`9550+i` Ratio | `0x43C790` -> setter | `+0x1E7C` u8 | 1 | range [1,191] |
| `9520+i`/`9560+i` right At.Time | `0x43C060` -> `0x43BE40` -> setter | `+0x1E78` u16 | 56 | range [0,206] |
| `9530+i`/`9570+i` right Re.Time | `0x43C510` -> `0x43C2E0` -> setter | `+0x1E7A` u16 | 100 | range [50,5000] |
| group boxes `5610..5617` | no command action | — | — | visual grouping only |

## 4. Both serializers (`VERIFIED_STATIC`)

### 4.1 r34 writer `0x4B3EC0`

- Reads dword `[obj+0x1E76]` (`threshold`, right `At.Time`) and dword
  `[obj+0x1E7A]` (`Re.Time`, byte `+0x1E7C` Ratio, byte `+0x1E7D`).
- Computes destination `0x81DAF8 + channel_index*0x128` and stores both
  dwords: bytes `0x110..0x117` of Bank04 block memory.
- If `arg!=0` calls `0x404A70(4, channel, 0x22)`, which routes USART2 group 4
  record `0x22`; no read of any enable/mode flag.
- Byte 7 comes from `+0x1E7D`, which has **no direct references** in the
  disassembly (copy/uninitialised byte); its runtime value is `UNKNOWN`.
- Thus r34 layout is:
  `00-01 threshold (u16 LE)`, `02-03 right At.Time (u16 LE)`,
  `04-05 right Re.Time (u16 LE)`, `06 Ratio (u8)`, `07 uninitialised/tail`.

### 4.2 r35 writer `0x4B3F60`

- Reads words `[+0x1E6E]` (Level), `[+0x1E70]` (At.Time), `[+0x1E72]`
  (Re.Time); computes `0x81DB00 + channel_index*0x128`; stores words at
  `+0`, `+2`, `+4` only. It does **not** write bytes 6/7 (`0x81DB06/07`);
  those are zeroed at init `0x43F232`/`0x43F242` and have no nonzero writer
  in DCP680.
- If `arg!=0` calls `0x404A70(4, channel, 0x23)` -> USART2 group 4 record
  `0x23`; again no enable/mode flag read.
- r35 layout: `00-01 Level (u16)`, `02-03 left At.Time (u16)`,
  `04-05 left Re.Time (u16)`, `06-07 init-zero / not written by DCP`.

### 4.3 Field coverage

| Serialized record | DCP fields present | DCP defaults | Notes |
|---|---|---|---|
| r34 `0x22` `0x110..0x117` | right-row0 (threshold), right At, right Re, Ratio, tail | `[300,56,100,1,uninit]` | ratio is byte6; byte order correction above |
| r35 `0x23` `0x118..0x11F` | left Level, left At, left Re, two tail bytes | `[420,56,100,0,0-init]` | DCP writes only 6 bytes |
| group-3 record `0x20` | separate 31/288B-family flags | — | not r34/r35; hidden combo path |

Therefore on DCP680, compression threshold, ratio, right At.Time and right
Re.Time are **all in r34**; the left limiter trio is in r35. No other record
contains a second copy of these fields. ZAC observations differ: ZAC r34
`[03,56,500,1,0]`, r35 `[420,56,500,0,1]`; that is a **ZAC/peer mismatch**,
not evidence of an ExtraField or an enable bit.

## 5. Invalid combinations: what can be said (`VERIFIED_STATIC` / `UNKNOWN`)

- DCP GUI constraints are symmetric clamps:
  - editing left Level forces new Level `>=` current right-row0;
  - editing right-row0 forces new value `<=` current left Level.
  - Both have independent spin ranges (`Level 0..420`, `right 0..360`);
    Ratio `1..191`; At `0..206`; Re `50..5000` with the stored
    `spin-50` offset.
- A caller using the underlying setters directly, or a bulk/raw USB/EEPROM
  payload, bypasses those UI clamps. The DCP app's serialization path does not
  revalidate; the ZAC MCU is strictly pass-through raw bytes.
- **DSP-side behavior for `Level < right-row0` or out-of-range values is
  `UNKNOWN`.** Plausible outcomes are: DSP rejects/ignores the filter block,
  clamps internally, bypasses compression/limiter, or consumes the fields
  with different units/scales. There is no evidence selecting one; TEST-014
  (raw200) and TEST-015 (raw100) only show no observable change under the
  tested Optical/H1/H3 bench and 40–80% source range.
- Important ZAC qualification: with DCP defaults, `Level 100` would violate
  `Level >= 300` and the DCP GUI would not emit it through normal editing.
  On ZAC block2, however, r34 bytes `03 00 38 00 F4 01 01 00` mean
  right-row0 = 3 (channel-ID-like), not 300. So if the same coupled schema
  were active on ZAC, `100 >= 3` is **not** a violation of the coupling; the
  raw3 field interpretation is still `UNKNOWN`. Do not claim TEST-015 was
  necessarily "outside the coupled constraint" on ZAC — it is outside only the
  DCP **default** constraint (300), which may not describe ZAC's dataset.

## 6. DCP680 static vs ZAC runtime — strict separation

- **DCP680 `VERIFIED_STATIC`:** property names/controls, defaults, clamp
  handlers, constructor, writers, record offsets and byte layouts above.
- **ZAC MCU `VERIFIED_STATIC`:** raw 8-byte storage at `0x20000DA6 +
  block*0x128 + record*8`, raw USB A1 update, raw EEPROM/template, group-4
  raw USART2 serializer; no validation, no scaling, no consumer in MCU image.
- **ZAC runtime `VERIFIED_RUNTIME`:** r17 EQ, r31[1] polarity and r31[4:6]
  time-alignment changes affect H3 RCA pre-out; H1/h3 backup/SHA checks work.
  TEST-015 raw100 null is qualitative only, no fabricated voltage numbers.
- **`HYPOTHESIS` / `UNKNOWN`:** DCP r34/r35 names, dBu scaling, attack/release
  semantics, threshold coupling, flag bytes, and DSP behavior cannot be
  promoted to ZAC facts. In particular the DCP UI layout and defaults are
  evidence about the PC application, not proof that the ZAC DSP consumes the
  same fields.
