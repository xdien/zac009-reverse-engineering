# DCP680 Task-5 static follow-up report (CHS DCP680, PE32 MFC)

Target: `/home/xdien/zac-chs-re-ghidra/DCP680.exe` (image base `0x400000`).
Method: offline static analysis only; existing Ghidra project read with `-readOnly -noanalysis`, plus offline parsing of `out/full_disasm.txt` and PE data. No hardware, Wine, flashing, or runtime execution was used.

Key address conventions used below:
- 296-byte bank: base `0x81d9e8`, 8 blocks × `0x128` (one per channel). Block(ch) = `0x81d9e8 + ch*0x128`.
- 288-byte bank: base `0x81d328`, 6 blocks × `0x120` (InputData). Block(i) = `0x81d328 + i*0x120`.
- "296 block offsets" below are relative to the start of each 0x128 block.

---

## Q1. Trace getter/setter of r31[4:6] (time alignment); raw→ms conversion and continuity at 99/100

### Answer
- **Storage:** 296-bank r31 bytes `[4:6]` = block offset `0xFC` (`0x81dae4 + ch*0x128`), a `uint16` raw value.
- **Object field:** same value is held in the OutData object at `this+0x1e68` (`int16`).
- **Getter:** `FUN_004b1720` — body at `0x4b1740`: `mov ax, WORD PTR [eax+0x1e68]; ret` (thunk `0x40207x`/resolved target `0x4b1720`; callers are UI step routines, e.g. `FUN_004f1cd0`).
- **Setter:** `FUN_004af9d0` — plain `__thiscall` store of the 16-bit parameter into `[this+0x1e68]`; no clamp/validation in the setter itself (disassembly shows the field store and save/notify tail, no compare).
- **Bank writer:** `FUN_004b38e0` (`0x4b3951` region) copies object+`0x1e68` to `WORD PTR [bank + ch*0x128 + 0xFC]` (`0x81dae4`). Sibling writes in the same function:
  - `+0xF8` ← `+0x1e61`, `+0xF9` ← `+0x1e60`, `+0xFA` (u16) ← `+0x1e62` or 0, `+0xFC` (u16) ← `+0x1e68`, `+0xFE` ← `+0x1e6a`, `+0xFF` ← `+0x1e6b`.
- **Display formatter (`raw -> ms`):** `FUN_004b4830` (Ghidra decompile):
  ```c
  if (*(short *)(obj + 0x1e68) < 100) {
      ms = (double)*(short *)(obj + 0x1e68) * 0.1;   // const at 0x7c2c78 = 0.1
  } else {
      ms = (double)(*(short *)(obj + 0x1e68) - 100) + 10.0; // const at 0x7be310 = 10.0
  }
  // both branches format with "%0.1fms"
  ```
- **Boundary check raw 99 vs 100 (exact):**
  - raw 98 → 9.8 ms; raw 99 → **9.9 ms**
  - raw 100 → **10.0 ms**; raw 101 → 11.0 ms
  - There is no gap/overlap: 99→9.9 and 100→10.0 are continuous. Below 100 the grid is 0.1 ms; at/above 100 the grid is 1 ms (integer ms). The formatter uses double arithmetic and prints with `%0.1fms`, so below 100 it shows one decimal, at/above 100 it shows `.0`.
  - Constant values were read from the executable: double at `0x7c2c78 = 0.1`, double at `0x7be310 = 10.0` (verified with `t5_verify_facts.py`).
- **Clamps / editing path:**
  - `FUN_004f1cd0` handles time-alignment step/arrow changes: reads getter `0x4b1720`, applies a raw delta for key code `0xfad`, or calls `0x441760` (`0xfae`) / `0x441b50` (`0xfaf`) for two unit-adapted step modes, then **clamps result to `[0, 0x3c0]` = `[0, 960]`**, and calls setter `0x4af9d0` only if changed.
  - `0x441760` and `0x441b50` each also clamp their working value to `[0, 0x3c0]` in their own code (observed `0x3c0` limit tests).
  - The setter has no clamp; clamping is only in UI paths. So a direct caller can store values outside 0..960.
- **`ms -> raw` inverse:** no explicit text-parse/ms→raw conversion function was found. The UI operates in raw units and uses raw-delta / unit-step helpers (`0x441760`, `0x441b50`) and integer arrows; no `atof`/`%f`→raw conversion path for the time field was located. This is reported as **not found**, not assumed.
- **String formats:** The time formatter at `0x4b4830` uses `"%0.1fms"` (at `0x7c66ec`). `"%0.0fCM"`, `"%0.3fMS"`, `"%dms"` exist in the binary and are used by other UI display/step code; `%0.0fCM` is associated with unit/distance display paths, not with r31 time storage. `%dms` is used by the Level/At.Time family (e.g. `FUN_004b4a80` branch with `raw-6`).

### Evidence / confidence
- Addresses: `0x4b1720` getter (field access at `0x4b1740`), `0x4af9d0` setter, `0x4b38e0` bank writer (`0x4b3951` copy, `0x43f1xx`/`0x43efxx` bank reset), `0x4b4830` formatter.
- Disassembly snippets: `004b1740: 66 8b 40 68`-style access to `[eax+0x1e68]`; decompiled formatter shown above; `004f1cd0` clamp compares `0x3c0` and `0`.
- Constant evidence: `0x7c2c78=0.1`, `0x7be310=10.0`, `0x7c66ec="%0.1fms"`.
- **Confidence: High** for storage, getter/setter, formatter math and 99/100 continuity; **High** for UI clamp `[0,960]`; **Medium** for the exact role of the `0x441760`/`0x441b50` unit modes (only clamp/step behavior and call sites inspected).
- **Not verified:** behavior of the two unit adapters (`0x441760`, `0x441b50`) at every raw/unit combination; existence of any non-UI text-entry parser outside scanned code; runtime confirmation of values.

---

## Q2. Filter type (0..2) and slope (0..6/7) enum mapping for HPF/LPF in the 296 bank

### Answer
Filter parameters live in the **r32 record at block offset `0x100` (0x81dae8 + ch*0x128)**:
- `[0:2]` u16 HPF frequency (raw), `[2]` u8 HPF type, `[3]` u8 HPF slope
- `[4:6]` u16 LPF frequency (raw), `[6]` u8 LPF type, `[7]` u8 LPF slope

The in-memory filter object fields (getters/setters) are:
- Frequency: getter `FUN_004794b0` reads `[obj+0x7f8]` (`u32`); setter path `0x479770` (with low/high state fields).
- Type: getter `FUN_00478610` reads `[obj+0x820]` (`u32`); setter `FUN_00479fe0` stores `param_2` (32-bit) directly into `[obj+0x820]`, calls `0x47bc10`, and conditionally marks state.
- Slope: getter `FUN_00478650` reads `[obj+0x824]` (`u32`); setter `FUN_00479b80` stores `param_2` (32-bit) directly into `[obj+0x824]`, calls `0x47bc10`, and conditionally marks state.
- Related field `[obj+0x840]` is a mode selector used by the LPF slope formatter (0/1).

**Type enum mapping** — `FUN_00477ee0` reads `+0x820` and selects label strings (language switch `DAT_008282fc`):
| value | English label | Chinese label (GBK) |
|---|---|---|
| 0 | `"Link_Ril"` (0x7c? literal in code; ASCII export/header `"Link_Ril"`) | `"宁克"` at `0x7c3010` |
| 1 | `"Bessel"` | `"贝塞尔"` at `0x7c3008` |
| 2 | `"Butter_W"` | `"巴特沃斯"` at `0x7c2ffc` |
| anything else | empty string `DAT_007bc7f8` | empty string |

**HPF slope mapping** — `FUN_00478080` reads `+0x824`:
| value | label |
|---|---|
| 0 | `"6dB/Oct"` |
| 1 | `"12dB/Oct"` |
| other | empty |

**LPF slope mapping** — `FUN_00478180` reads mode `+0x840` and slope `+0x824`:
| mode +0x840 | slope | label |
|---|---|---|
| 0 | 0,1,2,3,4,5,6 | `12dB/Oct`, `18dB/Oct`, `24dB/Oct`, `30dB/Oct`, `36dB/Oct`, `42dB/Oct`, `48dB/Oct` |
| 0 | 7 | `"OFF"` (`0x7bc81c`) |
| 0 | other | empty |
| 1 | 0 / 1 | `12dB/Oct` / `24dB/Oct` |
| 1 | other | empty |

**Bank loader (`FUN_004b3db0`)**: this function fills the 8-byte filter value structure from the two filter objects using `FUN_004794b0` (freq), `FUN_00478610` (type), `FUN_00478650` (slope) for HPF then LPF; it does not clamp. `FUN_004b3be0` writes the result to r32 at `0x81dae8`/`0x81daec` (`+0x100` and `+0x104` freq, `+0x102/+0x106` type, `+0x103/+0x107` slope) and requests record type 4 / sub-id `0x20` via `FUN_0043fc80`.

**Clamping — important correction:**
- Setter functions `0x479fe0` (type) and `0x479b80` (slope) **do not clamp or validate**; they store the arbitrary 32-bit parameter. Values greater than the enum simply remain in the object; formatters return empty strings for invalid values, and bank bytes store the low byte.
- The only post-processing/sanitize routine is `FUN_0043f870` (decompiled in `t5_out_clamp.txt`), which loops the 8 channels and for active channels (`(byte)(&DAT_0081cd62)[ch]-1 < 0x13`) does:
  ```c
  if (hpFreq < 1000) hpFreq = 1000;                 // +0x100
  if (lpFreq < hpFreq) lpFreq = 20000;              // +0x104, strict '<'
  if (hpSlope == 7) hpSlope = 6;                    // +0x103 ONLY
  ```
  It does **not** clamp `type`, does **not** clamp LPF frequency to 20000 if equal (strict `<`), and does **not** clamp LPF slope (`+0x107`) — LPF slope 7 is intentionally left as "OFF". Thus the `7 -> 6` clamp applies to **HPF slope only**; for LPF, 7 is a valid OFF value. No type >2 clamp exists in the executable code examined.
- Note: `FUN_0043f870` is a separate sanitize/save step called from `0x450b79` / `0x45e0e7` (thunk `0x4041dd`), not inside the per-field setters.

### Confidence / unverified
- **High** for enum-to-string tables, getter/setter addresses, bank offsets, and the exact HPF-only `7→6` clamp.
- **High** that setters accept arbitrary 32-bit values; **not verified**: behavior of downstream DSP/protocol parsing when type>2 or LPF slope>7 is sent over hardware (offline only).
- The wording "LPF=20000 if <=HPF" in prior notes is slightly off: code tests `lpFreq < hpFreq` (strict), not `<=`.

---

## Q3. Dialog 108 (`CH1..CH8 Limiter &&Compression`) — message map `0x7BE970` and storage of threshold/ratio/attack/release/source/noise-gate

### Message map
`0x7be970` contains **127** 24-byte entries (`<IIIIII>`): `msg=0x111` (WM_COMMAND), notification code, control-id range `idLo-idHi`, signature, and handler thunk pointer. Parsed copies: `t5_msgmap108.txt`, `t5_mapresolve.txt`.

### Control → handler → field mapping (8 channels, ch = 0..7)
Dialog 108 has two edit/spin columns per channel group:
- Left column (3 parameter values, rows y48/y100/y126 in the template):
  - **Level** control ids `5620+ch` (edit) / `5650+ch` (spin) → wrapper → leaf **`FUN_0043a500`** → getter threshold `4b1860`, setter Level **`FUN_004b0540`** → object **`+0x1e6e`** (u16), 296 bank **r35[0] at +0x118**.
  - **At.Time** `5630+ch` / `5660+ch` → leaf **`FUN_0043a910`** → setter **`FUN_004b05c0`** → object **`+0x1e70`** (u16), bank **r35[1] at +0x11A**.
  - **Re.Time** `5700+ch` / `5710+ch` → leaf **`FUN_0043ac80`** → setter **`FUN_004b0640(control - 0x32)`** (subtract 50) → object **`+0x1e72`** (u16), bank **r35[2] at +0x11C**.
- Right column (4 parameter values, rows y48/y74/y100/y126):
  - Row y48 ("Level" row, compressor threshold): `9500+ch` / `9540+ch` → leaf **`FUN_0043b8c0`** → getter `4b19a0` (current Level `+0x1e6e`), clamps value **≤ Level**, then setter **`FUN_004b0370`** → object **`+0x1e76`** (u16), bank **r34[0] at +0x110**.
  - Row y74 (**Ratio**): `9510+ch` / `9550+ch` → leaf **`FUN_0043be40`** → setter **`FUN_004b03f0`** → object **`+0x1e78`** (u16), bank **r34[1] at +0x112**.
  - Row y100 (**At.Time** of compressor): `9520+ch` / `9560+ch` → leaf **`FUN_0043c2e0`** → setter **`FUN_004b0460(control - 0x32)`** → object **`+0x1e7a`** (u16), bank **r34[2] at +0x114**.
  - Row y126 (**Re.Time** of compressor): `9530+ch` / `9570+ch` → leaf **`FUN_0043c790`** → setter **`FUN_004b04d0`** (byte store) → object **`+0x1e7c`** (low byte), bank **r34[3] at +0x116** (upper byte `0x1e7d` is padding/zero).
- `FUN_004b4320` is the record-save wrapper called after edits; it invokes `FUN_004b41f0` (writes r34 `0x81daf8 + ch*0x128`, from object `0x1e76..0x1e7d`) and `FUN_004b3f60` (writes r35 `0x81db00 + ch*0x128`, from object `0x1e6e/70/72`, optional notify id `0x23`), plus the filter writer `0x4b3be0`.

Semantics mapping (dialog title names both sections; template has row labels `Level`, `Ratio`, `At.Time`, `Re.Time`; only the right column has a Ratio row):
- **r35 = 3-value section (limiter)**: Level / At.Time / Re.Time. Defaults object ctor (`FUN_004af390`) and bank reset: `[420, 56, 100]` + 2 zero pad.
  - Level formatter `FUN_004b4990`: `raw*0.1 - 30.0` dBu (`%0.1fdBu`); 420 → **12.0 dBu**.
  - At.Time formatter `FUN_004b4a80`: `<7` → `(raw+3)*0.1` ms; `>=7` → `raw-6` ms integer (`%dms` at `0x7c2c64`); 56 → **50 ms**; boundary 6→0.9ms, 7→1.0ms (continuous).
  - Re.Time formatter `FUN_004b4bc0`: reads `+0x1e72`; values 0..5 format `Atk * 2`..`Atk * 32`; values >5 (including default 100) leave the result string **empty** (observed decompile switch with no default). This is inconsistent with the "Re.Time" template label; treat the 0x1e72 semantic name as **unresolved** (see unverified). The handler `0x43ac80` subtracts 50 from the spin control value before storing, so control range 50..55 maps to 0..5.
- **r34 = 4-value section (compressor)**: [Threshold/Level, Ratio, At.Time, Re.Time]. Defaults `[300, 56, 100, 1]`.
  - Threshold `r34[0]`: raw u16, default 300; constrained ≤ r35[0] (=420) by handler `0x43b8c0`. No formatter for r34 fields was found in the exe; scale not confirmed (likely dBu offset, but **do not assume**).
  - Ratio `r34[1]`: raw u16, default 56; no formatter/scale found.
  - At.Time `r34[2]`: raw u16, default 100; handler subtracts 50 from spin control (`0x43c2e0` -> `0x4b0460(ctrl-50)`); no formatter found.
  - Re.Time `r34[3]`: default 1; stored as byte; no formatter found.
- Storage is therefore **not a separate SndLimiter bank**: both 3- and 4-value parameter sets live in the **same 296-byte bank** in record r34 (`+0x110`) and r35 (`+0x118`), indexed per channel via `obj+0x1eb0` in writers `0x4b41f0` / `0x4b3f60`.
- **Source** and **Noise Gate** are top-level controls:
  - **Source** combo id `2063` (`0x80f`): its only message-map handler **`FUN_0043a420` is a no-op** (prologue/`rep stos` only, `ret` at `0x43a443`). Dialog ctor wraps combo at `this+0x8e00`, but no other code reads that member after DDX_Control registration. **No storage for Source was found; it is not persisted in the 296/288 banks by any located code.** This is an explicit "not found" (likely dead/unwired UI in this build).
  - **Noise Gate** edit id `2059` (`0x80b`) + spin id `2060` (`0x80c`): dialog init (`0x439607` region) sets spin buddy/range `0..100`. Handler **`FUN_0043a450`**: obtains `CPtrArray` element 0 from manager array at `manager+0x1ecc` (`FUN_004ae050(0)` -> `CPtrArray::GetAt` at `0x60cc52`), reads spin value via vtable `+0xd0`, and calls **`FUN_004d3d60`** (InData setter), which stores a 32-bit value at **InData object `+0x1e7c`** and marks dirty at `+0x1e9c`. The InData bank save function (`0x4d58a0`) writes the low byte to **288-byte bank at block(i)*0x120 + `0x108`** (`0x81d430` for block 0): this is record **r33 byte 0** of the 288 bank. Only array element 0 is used by the handler, so static code only updates the block corresponding to InData[0] (channel index from `obj+0x1ea4`); no loop over other channels was found.
  - NoiseGate range: UI spin 0..100; stored raw byte (32-bit store then byte serialized); no scaling/conversion code found.

### Confidence / unverified
- **High:** message-map structure, control-ID families, leaf handler addresses, setter/getter addresses, object offsets, 296-bank offsets for r34/r35, Source handler empty, NoiseGate path to 288+0x108.
- **Medium:** naming of the two 3/4-value columns as limiter vs compressor (inferred from row labels and presence of Ratio only in the 4-value column; template has no explicit column header text).
- **Not resolved:** scale/units and allowed ranges for r34[0..3] (other than threshold ≤ Level and UI control values); why `0x1e72` Re.Time formatter prints `Atk * N` and blank for default 100; whether InData block 0 is the only noise-gate block or whether other code copies it to all channels.

---

## Q4. App-side consumers/readers of r34/r35 (296 bank +0x110 / +0x118) and UI

### Answer
- **Writers (app → bank):**
  - `FUN_004b41f0` / internal block at `0x4b3ec0` writes **r34** to `0x81daf8 + ch*0x128` (`+0x110`), copying 8 bytes from object `0x1e76..0x1e7d`, then optional dirty-notify `0x4b3ec0` tail (`FUN_0043fc80(4, ch, 0x22)`).
  - `FUN_004b3f60` writes **r35** to `0x81db00 + ch*0x128` (`+0x118`) from object `0x1e6e/1e70/1e72` (3×u16 + zero pad), optional notify id `0x23`.
  - `FUN_004b4320` batches these record writers and is called from save points (`0x45cc14`, `0x45cdba`, `0x460df2`, `0x460f53`, `0x46a44f`, `0x4ad9f8`, etc.).
- **Readers in the app:** the code uses the **in-memory object fields**, via getters:
  - r34: `0x4b1860` (threshold `1e76`, field access at `0x4b1880`), `0x4b18a0` (ratio `1e78`, access at `0x4b18c0`), `0x4b18e0` (`1e7a`, access at `0x4b1900`), `0x4b1920` (release/`1e7c` byte, access at `0x4b1940`).
  - r35: `0x4b19a0` (level `1e6e`), `0x4b19e0` (At.Time `1e70`), `0x4b1a20` (`1e72`).
  - UI consumers: **only dialog 108** (`CH1..CH8 Limiter &&Compression`) was found using these via handlers `0x43a500`, `0x43a910`, `0x43ac80`, `0x43b8c0`, `0x43be40`, `0x43c2e0`, `0x43c790`. Display formatters `0x4b4990` (Level), `0x4b4a80` (At.Time), `0x4b4bc0` (`1e72`) read the object fields (for r35); no formatter functions reading r34 fields were found.
- **Direct literal references to bank addresses** (`0x81daf8`, `0x81db00`, etc.) are only initialization/zeroing, the two writers above, and the save-chain copy code (`0x4b3efd`, `0x4b4200`, `0x4b4420`). **No code was found that loads r34/r35 back from the 296 bank into the UI/object**; the bank appears to be an output/serialization buffer (DSP/export) rather than a UI source. State explicitly: bank-to-object reader **not found** in the executable’s literal references.

Confidence: High for writer addresses/offsets and dialog-108 consumer; Medium for claim "no other consumer" (negative search based on direct absolute-address references; possible indirect pointer arithmetic not caught).

---

## Q5. POL and Mute handling: r31[0], r31[6], r31[7]

### Exact r31 layout (296 bank, block offset 0xF8..0xFF)
| r31 byte | bank offset | object field | default | meaning / evidence |
|---|---|---|---|---|
| [0] | +0xF8 | `+0x1e61` byte | 1 | **On/Off enable (Mute state)**; formatter `FUN_004b4750`: 1 → `"On"` (`0x7c66e8`), 0 → `"OFF"` (`0x7bc81c`). |
| [1] | +0xF9 | `+0x1e60` byte | 0 | **Polarity (POL)**: 0 → `"Pol+"` / 正相 (`0x7c66c8/0x7c66d8`), 1 → `"Pol-"` / 反相 (`0x7c66d0/0x7c66e0`); formatter `FUN_004b4620`. |
| [2..3] | +0xFA | `+0x1e62` u16 | 600 | gain raw (`raw*0.1 - 60.0 dB`), written by `FUN_004af8e0`; not requested but adjacent in same writer. |
| [4..5] | +0xFC | `+0x1e68` u16 | 0 | time alignment (Q1). |
| [6] | +0xFE | `+0x1e6a` byte | 1 | **EQ on/off**; getter `0x4afbb0`, setter `0x4afaf0` sets field and propagates to 31 EQ band objects via `0x60cc52`/`0x47a4c0`. |
| [7] | +0xFF | `+0x1e6b` byte | 0 | **EQ preset index** (0..; table routine `0x4afe70`); getter `0x4b17e0` (access at `0x4b1800`), setters `0x4afcc0`, `0x4afe20` etc. ZAC's `r31[7]=6` is preset 6, **not a constant**; DCP default is 0 and writable. |

### Getters/setters and UI controls
- **Enable/On (r31[0], obj+0x1e61):**
  - getter `FUN_004b1760` (body reads `[eax+0x1e61]` at `0x4b1782`); setter `FUN_004afa30`.
  - formatter `FUN_004b4750` reads `+0x1e61`.
  - UI: control family `0xbf4+ch`; handler `FUN_004c4aa0` computes toggled boolean (`0x411330`, invert) and calls setter `0x4afa30`; related handlers `FUN_004c3d70`/`0x4c4470` also set enable during gain/mute transitions. (State after setter is propagated by `FUN_004b0150`/`004b38e0` into r31[0].)
- **Polarity (r31[1], obj+0x1e60):**
  - getter `0x4b17a0` (`[eax+0x1e60]` at `0x4b17c2`); setter `FUN_004afa80` (`mov BYTE PTR [eax+0x1e60],cl` at `0x4afaa3`).
  - formatter `FUN_004b4620` chooses `Pol+`/`Pol-` or Chinese labels from `+0x1e60`.
  - UI: control family **`0xbfe+ch`**; handler `FUN_004c4e30` toggles (`0x411330`, invert) and calls `0x4afa80`; also called from `FUN_004f2556` path. `POL` label string at `0x7bfe98` is an export header, not the control label; actual UI labels include `Pol+`/`Pol-` (0x7c66c8/d0).
- **EQ on/off (r31[6], obj+0x1e6a):**
  - getter `0x4afbb0`; setter `0x4afaf0` writes `+0x1e6a` and loops 31 bands calling `FUN_0060cc52(c)` then `FUN_0047a4c0(mode)`; writer `FUN_004b38e0` copies to bank +0xFE; bank default 1.
- **EQ preset (r31[7], obj+0x1e6b):**
  - getter `0x4b17e0` (body reads `1e6b` at `0x4b1800`); setters `0x4afcc0` (stores byte then calls `FUN_004afe70(preset)`), `0x4afe20` (stores byte, sets state), etc.; writer `0x4b38e0` copies to bank +0xFF. Constructor initializes 0; reset path `0x43efxx` zeroes it.
- **What is the "constant" byte?** No r31 byte is hardcoded constant in DCP680. In ZAC-009, `r31[7]=6` reflects preset index 6; DCP writes default 0 at construction and can change it. r31[0]=1 and r31[6]=1 are defaults, not constants (writable via UI/setters). The only fixed bytes in bank r31 are padding/no direct field writes; `r31[4:6]` are time, `r31[2:4]` gain.

### Confidence / unverified
- **High** for field offsets, getter/setter addresses, formatter strings, UI control ID families `0xbf4+ch` / `0xbfe+ch` and their handlers.
- **Medium** for exact UI button cap labels/mnemonics (resource 108/other dialogs not fully mapped for generic name "Mute"; `0xbe0+ch` handler `FUN_004c3d70` sets gain via `0x4af8e0` and may be a gain/mute preset button rather than the enable checkbox).
- **Not verified:** interpretation of `0xbe0+ch` control label; whether ZAC r31[7]=6 is preserved in DCP presets (no dcp preset file available for comparison); full setter list for obj+0x1e6b beyond the identified four functions.

---

## Q6. Dynamic differential analysis feasibility (offline)

### Answer
- **Not feasible in this environment as-is:** no Wine installation is present, no DCP680 preset/patch/capture sample was provided, and the task forbids installing Wine/connecting hardware/exploiting firmware. The executable is a Windows PE32 MFC app; static analysis only was performed. **No dynamic results were produced or fabricated.**
- Static baseline definitions prepared for a future differential (on a Windows VM or with Wine if later available):
  1. **296-byte bank**: `0x81d9e8`, 8 blocks stride `0x128`. Fields:
     - r31 `+0xF8`: [0] `+1e61` enable, [1] `+1e60` POL, [2:4] `+1e62` gain u16, [4:6] `+1e68` time u16, [6] `+1e6a` EQ on, [7] `+1e6b` EQ preset.
     - r32 `+0x100`: HPF freq u16 (`+0`), type u8 (`+2`), slope u8 (`+3`); LPF freq u16 (`+4`), type u8 (`+6`), slope u8 (`+7`).
     - r34 `+0x110`: `[threshold/level, ratio, At.Time, Re.Time]` u16 defaults `[300,56,100,1]` (4th byte only used).
     - r35 `+0x118`: `[Level, At.Time, Re.Time]` u16 defaults `[420,56,100]` + 2 zero pad.
     - r36 `+0x120`: char[8] name.
  2. **288-byte bank**: `0x81d328`, 6 blocks stride `0x120`. NoiseGate byte at block offset `0x108` (`r33[0]`), set via InData obj `+0x1e7c` (handler 2060/2059 → `0x4d3d60` → save `0x4d58a0`); block index comes from `obj+0x1ea4`.
  3. **Hook/observe points** for differential: setters `0x4af9d0` (time), `0x4afa30` (enable), `0x4afa80` (POL), `0x4afaf0` (EQ on), `0x4afcc0` (EQ preset), `0x4b0370/03f0/0460/04d0` (r34), `0x4b0540/05c0/0640` (r35), `0x479fe0/0x479b80` (filter type/slope), writers `0x4b38e0` (r31), `0x4b3be0` (r32), `0x4b41f0`/`0x4b3f60` (r34/r35), sanitize `0x43f870`, and dialog handler map at `0x7be970`.
  4. **Expected test invariants**: raw time 99→9.9 ms, 100→10.0 ms; Level display raw420→12.0 dBu; At.Time raw56→50 ms; HPF slope 7→6; LPF slope 7→"OFF"; invalid filter type → empty label; threshold ≤ Level.
  5. **Missing for actual run**: a Windows runtime (Wine/VM), a saved preset/backup sample to load, and UI automation for dialog 108 controls (no runtime here). These are listed as unverified rather than faked.

---

## Consolidated unresolved / not-found list
- No ms→raw text parser found for time alignment (only raw-step/unit-adaptive UI increments).
- No type or LPF-slope clamp found; only HPF slope `7→6` in `FUN_0043f870`.
- r34[0..3] display scales/formatters not located; semantic names inferred from dialog row layout/limits (confidence medium).
- `0x1e72` formatter `0x4b4bc0` outputs `Atk * N` for 0..5 and blank for default 100 — semantic mismatch with template "Re.Time" unresolved.
- Source combo 2063 is a no-op handler; no storage found.
- NoiseGate writes only InData array element 0 in handler `0x43a450`; whether other blocks are updated elsewhere/propagated is unverified.
- No 296-bank reader of r34/r35 found (only writers/init); bank may be output-only in DCP680.
- Dynamic differential not performed (no Wine, no preset sample, offline constraint).

## Files / helper scripts
- Report: `/home/xdien/.hermes/cache/scratch/zac009/dcp680-task5-report.md`
- Verification helper: `/home/xdien/.hermes/cache/scratch/zac009/t5_verify_facts.py`
- Supporting static outputs already in scratch: `t5_out_filter.txt`, `t5_out_chanobj.txt`, `t5_out_handlers.txt`, `t5_out_dlgaux.txt`, `t5_out_dialogs31.txt`, `t5_dialog108.txt`, `t5_msgmap108.txt`, `t5_mapresolve.txt`, `t5_out_clamp.txt`, `t5_out_r31r7.txt`, `t5_out_288w.txt`, `t5_out_dlgdata.txt`, etc.
