# ZAC-009 Time Alignment — Track A evidence: static DCP680 v2.04 Windows reverse engineering

- **Task:** `t_e3a1c6da` (tenant `agora-ankhanh-qt`, motion `t_64759b3e`, action item 2/6).
- **Scope:** **strictly static, offline.** no hardware access and no runtime
  execution; no USB/HID,
  UART or COM traffic was generated. No `A1` command was sent, no EEPROM was
  written, no firmware was flashed, no UART/GPIO injection and no blind fuzzing
  was performed, no preset was modified, and no runtime confirmation of any Time
  Alignment field exists. Every hardware question below is a `PENDING ITEMS`
  entry, not an experiment. Static validation: **NOT EXECUTED**.
- **Peer-semantics scope:** every DCP680 finding is scoped to `DCP680_HOST_APP`
  (the Windows host application). None of it is asserted to execute on ZAC-009
  firmware; firmware behavior belongs to Track B.
- **Citations:** every factual claim in this report carries a bracketed A-prefixed
  citation id that maps 1:1 to a row in
  `python-zac009/docs/time-alignment-track-a-citations.csv` (9-column schema).
  Citation kinds used: `pe`, `str`, `sha` only.
- **Write boundaries respected:** no edits to `python-zac009/docs/protocol-reference.md`,
  `parameter-map.json`, `parameter-map.md`, `reference-index*`, existing verifiers,
  `verified-run/*`, or anything under `/home/xdien/zac-chs-re-ghidra/`
  (read-only). Contradicting facts are in the append-only `## ERRATA (append-only)`
  section below.

## 0. Artifact pins

Preflight pins are re-hashed by the Track A citation rows themselves and by the
verifier contract (`time-alignment-citation-contract.md` §2). Track A citations
pin the executable, the disassembly and the extracts it relies on.

| Pin | Artifact | Pinned fact |
|---|---|---|
| [A-PIN-01] | `/home/xdien/zac-chs-re-ghidra/DCP680.exe` | sha256 `b5aead0e6ddb2e84e63ea9a4abeeaa9a2862ca1dd1bb285b364b3313efa92f29`, 39,510,065 bytes, PE32 magic `0x10b`, ImageBase `0x400000` |
| [A-PIN-02] | `/home/xdien/zac-chs-re-ghidra/out/full_disasm.txt` | sha256 `80da44cbe110b1d0a0d7fe37c2e9fdc5ffda23e9727e1d421bc2946c3235ac2b`, 59,391,747 bytes, 1,333,073 lines |
| [A-PIN-03] | `dcp_delay_fmt.txt` | decompiled NumEdit/time/distance formatters (`FUN_004d9d00`, `FUN_004da180`, `FUN_004db410`) |
| [A-PIN-04] | `dcp_bank296.txt` | decompiled `FUN_004b37b0`, `FUN_004b3ec0`, `FUN_0043fc80` |
| [A-PIN-05] | `dcp_bank296_funcs2.txt` | second extract of `FUN_0043fc80` frame-builder context |
| [A-PIN-06] | `t5_out_timeui.txt` | decompiled per-channel time UI handlers and step helpers |
| [A-PIN-07] | `t5_out_time.txt` | decompiled getter/setter/writer |
| [A-PIN-08] | `dcp_leveldelay_obj.txt` | decompiled r34/r35 setter objects |
| [A-PIN-09] | `t5_out_step.txt` | decompiled `FUN_00441760` / `FUN_00441b50` |
| [A-PIN-10] | `dcp_report_fn.txt` | decompiled report header builder `FUN_00443360` |
| [A-PIN-11] | `dcp_rtstrings.json` | legacy resource-string dump (see errata on id shift) |
| [A-PIN-12] | `t5_out_handlers.txt` | decompiled dialog-108 leaf handlers |
| [A-PIN-13] | `t5_out_wrappers.txt` | decompiled dialog-108 control wrappers |
| [A-PIN-14] | `dcp_108_handlers.txt` | dialog-108 handler extract |
| [A-PIN-15] | `dcp_296fields_writers.txt` | decompiled r31/r34/r35 bank writers |

`pe` code rows carry the raw bytes from the executable and the whitespace-normalized
objdump instruction text at the same VA, plus the enclosing symbol resolved from the
pinned repo extracts (see §1.2).

## 1. Method and pin conventions

### 1.1 How the executable was read

- All instruction facts come from re-deriving byte ranges from the pinned PE file
  at the cited VA (section table mapping, PE32 ImageBase `0x400000`) and comparing
  them with the matching line of the pinned `out/full_disasm.txt`
  [A-PIN-01] [A-PIN-02].
- All static string facts come from either PE data bytes (`.rdata`/`.data`
  string literals, cited as `pe` data rows) or `RT_STRING` resource entries of
  type 6 (cited as `str` rows that walk the PE resource tree and decode
  UTF-16LE) [A-PIN-01].
- The extracts listed in §0 are used as corroboration and pinned by sha; the
  executable and its disassembly remain authoritative.

### 1.2 Symbol-index caveat

The pinned extracts (`t5_out_*.txt`, `t5_scan_fields.txt`, `dcp_*.txt`) do not
contain a separate function header for every routine. Notably the frame
finalizer that starts at `0x43fb30` has no extract header; the pinned
symbol-index lookup therefore resolves addresses in `0x43fb30..0x43fc3b` to the
nearest preceding extract header, `FUN_0043f870` [A-PIN-04] [A-PIN-05]. The
`enclosing_function` column for rows `A-PKT-12`..`A-PKT-18` records that
mechanical result and the notes mark the gap explicitly. This is an extract
index limitation, not a binary ambiguity: the instruction bytes at the cited
VAs are directly re-derived from `DCP680.exe` and match `out/full_disasm.txt`.

## 2. Answers at a glance

| Question | Track A answer (DCP680 host only) | Confidence | Citations |
|---|---|---|---|
| Where is the per-channel speaker delay/time value stored in DCP680? | 296-byte bank, block base `0x81d9e8` + channel*`0x128`, r31 block offset `+0xF8`, time u16 at `+0xFC` (`0x81dae4 + ch*0x128`); mirrored at object `+0x1e68` | `VERIFIED_STATIC` | [A-R31-01] [A-R31-02] [A-R31-03] [A-R31-03a] [A-R31-03b] [A-R31-04] |
| How is it read/written in the host object? | getter `FUN_004b1720` (body `0x4b1740`), setter `FUN_004af9d0` (store at `0x4af9f4`), bank writer `FUN_004b38e0` | `VERIFIED_STATIC` | [A-R31-01] [A-R31-02] [A-R31-03] [A-R31-04] |
| Is there a clamp on edits? | UI paths clamp raw to `[0, 0x3c0]` (0..960); the setter itself has no clamp | `VERIFIED_STATIC` | [A-R31-16] [A-R31-17] [A-R31-18] [A-R31-19] [A-R31-20] |
| How is the raw value displayed by DCP680? | raw < 100: `raw * 0.1` ms; raw >= 100: `(raw - 100) + 10.0` ms; format `"%0.1fms"`; boundary 99 -> 9.9 ms, 100 -> 10.0 ms | `VERIFIED_STATIC` | [A-R31-07] [A-R31-08] [A-R31-09] [A-R31-10] [A-R31-11] [A-R31-12] [A-R31-13] [A-R31-14] [A-DAT-01] [A-DAT-02] [A-DAT-10] |
| How does it reach the serial/HID frame? | writer calls `FUN_0043fc80(4, ch, 0x1f)`; frame carries header `68 68 68 EE A1 01 00 04 ch 1f 00 08 00`, 8-byte r31 payload (time at payload bytes 4..5, LE), XOR checksum and `0xAA` tail | `VERIFIED_STATIC` for code path; transport send layer not re-traced | [A-R31-05] [A-R31-06] [A-SAVE-01] [A-SAVE-02] [A-SAVE-03] [A-PKT-19] [A-PKT-20] [A-PKT-21] [A-PKT-22] [A-PKT-01] [A-PKT-02] [A-PKT-03] [A-PKT-04] [A-PKT-05] [A-PKT-06] [A-PKT-06a] [A-PKT-07] [A-PKT-08] [A-PKT-09] [A-PKT-12] [A-PKT-13] [A-PKT-14] [A-PKT-15] [A-PKT-16] [A-PKT-17] [A-PKT-18] [A-PKT-10] [A-PKT-11] [A-DAT-21] |
| Does DCP680 agree internally on the raw unit of this field? | **No.** The display formatter uses 0.1 ms / 1 ms encoding; the UI step helpers treat the same raw field as 48 kHz sample counts (raw * 1/48 ms, max 20.0 ms at 960) and even derive printed distance in cm/inch | `VERIFIED_STATIC` for both code paths; physical meaning `UNKNOWN` | [A-R31-21] [A-R31-22] [A-R31-23] [A-R31-24] [A-R31-25] [A-R31-26] [A-R31-27] [A-R31-28] [A-R31-29] [A-R31-30] [A-R31-31] [A-R31-32] [A-R31-33] [A-R31-34] [A-R31-35] [A-DAT-03] [A-DAT-04] [A-DAT-06] [A-DAT-07] [A-DAT-08] [A-DAT-09] [A-DAT-26] [A-DAT-27] [A-DAT-28] |
| Are dialog-108 `At.Time`/`Re.Time` controls the same field? | **No.** They write `obj+0x1e70/+0x1e78/+0x1e7a/+0x1e7c` -> r35/r34 bytes, not r31[4:6] | `VERIFIED_STATIC` for wiring; column semantics `HYPOTHESIS` | [A-T108-M02] [A-T108-M06] [A-T108-M07] [A-T108-W02] [A-T108-W06] [A-T108-W07] [A-T108-S02] [A-T108-S04] [A-T108-S05] [A-T108-B04] [A-T108-B06] [A-T108-B07] |
| Does a resources string for Chinese delay/distance/time-alignment exist in DCP680? | **No** RT_STRING hit for `延时|延迟|距离|时间校准` (count 0) or English delay/distance (count 0); the only `time` hit is the MFC date/time prompt | `VERIFIED_STATIC` | [A-STR-01] [A-STR-02] [A-STR-03] [A-STR-04] [A-STR-05] [A-STR-06] |
| Is `PXE-DSP APP AV1.08` analyzed here? | **No — PENDING/BLOCKED**: the binary is absent; no PXE analysis was invented | `BLOCKED` | see §9 |

## 3. r31[4:6] — channel delay/time field in the 296-byte bank

### 3.1 Storage layout

- The 296-byte record bank uses base `0x81d9e8`, channel stride `0x128`
  (`imul eax,eax,0x128` in the writer) and per-block record offset `r*8`
  [A-R31-03a] [A-R31-03b] [A-PKT-06a].
- r31 occupies block offset `0xF8` (`sub-id 0x1f` in the packet builder call);
  the time field is the 16-bit little-endian value at `+0xFC` relative to the
  block start, i.e. absolute `0x81dae4 + ch*0x128` [A-R31-04] [A-R31-05]
  [A-R31-06].
- The same value lives in the channel object at `+0x1e68`; the bank writer loads
  it as a 16-bit quantity (`mov dx, WORD PTR [ecx+0x1e68]`) and stores it at
  `0x81dae4` [A-R31-03] [A-R31-04]. The formatter reads it as a signed 16-bit
  value (`movsx`), while the setter stores the raw u16 unchanged
  [A-R31-07] [A-R31-10] [A-R31-02].

### 3.2 Accessors and write path

- Getter `FUN_004b1720` body reads `WORD PTR [eax+0x1e68]` [A-R31-01]; setter
  `FUN_004af9d0` stores its u16 argument at `[eax+0x1e68]` with no compare or
  clamp in the setter itself [A-R31-02].
- Bank writer `FUN_004b38e0` writes the complete r31 block (`+0xF8..+0xFF`),
  including the time u16 at `+0xFC` [A-R31-03] [A-R31-04], then when its second
  argument is nonzero pushes sub-id `0x1f` and calls the packet builder entry at
  thunk `0x404a70` -> `FUN_0043fc80` [A-R31-05] [A-R31-06].
- The save-scan entry `FUN_004ada40` invokes predicate `FUN_004b1f30`, then
  `FUN_004b1380`, then the r31 writer `FUN_004b38e0` at `0x4addb2`
  [A-SAVE-01] [A-SAVE-02] [A-SAVE-03].

## 4. DCP680 display formatter — raw to ms

- `FUN_004b4830` loads the signed 16-bit field (`movsx ecx, WORD PTR [eax+0x1e68]`),
  compares it with `0x64` (100) and selects two branches [A-R31-07] [A-R31-08].
- Below 100: `ms = raw * 0.1`, where the multiplier is the double at
  `0x7c2c78 = 0x9a9999999999b93f` (= 0.1) [A-R31-09] [A-DAT-01].
- At/above 100: reloads the signed field, subtracts `0x64`, adds the double at
  `0x7be310 = 0x0000000000002440` (= 10.0), i.e.
  `ms = (raw - 100) + 10.0` [A-R31-10] [A-R31-11] [A-R31-12] [A-DAT-02].
- Both branches format with `"%0.1fms"` at `0x7c66ec` [A-R31-13] [A-R31-14]
  [A-DAT-10]. Consequently raw 99 -> 9.9 ms and raw 100 -> 10.0 ms are
  continuous; at raw 960 (the UI clamp) this formula gives 870.0 ms
  [A-R31-18].
- A UI/report cell routine `FUN_00446190` calls the formatter thunk `0x403855`
  at `0x448544` [A-R31-15].

## 5. UI edit handler and step helpers — conflicting unit interpretations

### 5.1 Per-channel edit handler `FUN_004f1cd0`

- Entry calls the getter through thunk `0x4039ae` at `0x4f1d05` [A-R31-16].
- Key code `0xfad` selects a direct raw delta branch (`cmp DWORD PTR [ebp-0x10], 0xfad`)
  [A-R31-17]; the handler then clamps the value to `0x3c0` (960) and `0`
  [A-R31-18] [A-R31-19], and calls the setter thunk `0x404ead` -> `FUN_004af9d0`
  at `0x4f1d9a` only when the value differs [A-R31-20].
- A related raw-disassembly dispatch routine at `0x4f1df0` (not separately
  symbol-indexed in the pinned extracts; not cited as a code row) passes
  per-channel indices into `FUN_004f1cd0`; no dialog control-ID binding for
  these handlers was proven in the present static evidence.
- Two step helpers are invoked for the other key codes: `FUN_00441760` and
  `FUN_00441b50` [A-PIN-09] [A-PIN-06].

### 5.2 What the step helpers actually do with the same raw field

- Both helpers branch on `raw == 0x3c0` (960), treating 960 as a special maximum
  [A-R31-21] [A-R31-25].
- `FUN_00441760` multiplies the raw integer by the double at
  `0x8047a0 = 0x555555555555953f` (= 0.0208333... = 1/48), i.e. it treats raw as
  a 48 kHz sample count and converts it to milliseconds [A-R31-22] [A-DAT-03].
- It then forms `(0.6 * T + 331.0) / 1000.0` and multiplies by that time and by
  `100.0` (metres to centimetres) using doubles at `0x7bfc60 = 0.6`,
  `0x7bfc50 = 331.0`, `0x7bfc40 = 1000.0`, `0x7be2a8 = 100.0`
  [A-R31-29] [A-R31-30] [A-R31-31] [A-R31-32] [A-DAT-06] [A-DAT-07] [A-DAT-08]
  [A-DAT-09]. This is a speed-of-sound distance computation.
- `FUN_00441b50` uses `0x7bfc90 = 331.4`, `0x7bfc80 = 3.2808` (m -> ft) and
  `0x7bd8d8 = 12.0` (ft -> in), producing an inch-unit distance
  [A-R31-33] [A-R31-34] [A-R31-35] [A-DAT-26] [A-DAT-27] [A-DAT-28].
- Inside the step search both helpers divide by the 1/48 constant
  (`fdiv QWORD PTR ds:0x8047a0`) and clamp the result to `[0, 0x3c0]`
  [A-R31-23] [A-R31-24] [A-R31-27] [A-R31-28]. The step output is a raw integer
  in `0..960` [A-R31-22].
- **Conflict:** the display formatter maps raw 0..99 to 0.0..9.9 ms and raw
  100..960 to 10..870 ms [A-R31-07]..[A-R31-14], whereas the edit helpers map
  raw 0..960 to 0..20.0 ms at 1/48 ms per unit and print centimetres/inches
  [A-R31-21]..[A-R31-35]. Both code paths read/write the same object field
  `+0x1e68` and the same bank bytes [A-R31-01] [A-R31-02] [A-R31-04]. This
  unresolved contradiction is carried to synthesis; no single physical scale
  is asserted here.

## 6. Packet construction and serialization (`FUN_0043fc80`)

### 6.1 Builder body

- Header: `mov BYTE PTR ds:0x81ce04,0xa1` sets the `A1` command byte [A-PKT-01];
  the next byte `0x81ce05` receives the byte at `0x8047ac` (= `0x01`, a
  one-byte static data cell) [A-PKT-02] [A-DAT-21].
- The record/channel/sub-id arguments are stored at frame bytes `0x81ce07`,
  `0x81ce08`, `0x81ce09` [A-PKT-03] [A-PKT-04] [A-PKT-05].
- The payload loop computes `ch*0x128 + i` (`imul ecx,ecx,0x128`) and reads
  `BYTE PTR [edx + eax*8 + 0x81d9e8]`, where `eax` is the sub-id argument
  [A-PKT-06a] [A-PKT-06]. For sub-id `0x1f` this is `0x81d9e8 + ch*0x128 + 0xF8
  + i`, i.e. the 8 r31 bytes; each byte is copied to `0x81ce0e + i`
  [A-PKT-07] [A-R31-05] [A-R31-06].
- The payload length word at `0x81ce0c` is read by the finalizer as a signed
  word [A-PKT-14]; for this builder path the buffer length used is 8 bytes
  (r31) and the builder pushes `0x18` (24) as the final frame size [A-PKT-08].
- The builder then calls `FUN_0043fb30(buffer, 0x18)` via thunk `0x403896`
  (`call 0x403896` at `0x43ff08`) [A-PKT-09], then calls the routines reached
  through thunks `0x4019a1` -> `FUN_00500790` and `0x4027ac` -> `FUN_00500800`
  [A-PKT-10] [A-PKT-11]. The lower transport layer (COM/HID send) is not
  re-traced in this track; the frame bytes are the last verified static stage.

### 6.2 Frame finalizer at `0x43fb30` (symbol-index gap; enclosing column = `FUN_0043f870`)

- Initializes accumulator byte `0x81cdf9` to 0 [A-PKT-12].
- Copies the 14-byte header from `0x81ce00 + i` [A-PKT-13]; the prefix bytes at
  `0x81ce00..0x81ce03` are initialized to `68 68 68 EE` by `FUN_0043eed0`
  [A-PKT-19] [A-PKT-20] [A-PKT-21] [A-PKT-22].
- Copies payload bytes from `0x81ce0e + i`, bounded by the word at `0x81ce0c`
  [A-PKT-14] [A-PKT-15].
- XORs frame bytes from index 4 onward into `0x81cdf9` [A-PKT-16], writes the
  checksum at `frame[size-2]` [A-PKT-17] and `0xAA` at `frame[size-1]`
  [A-PKT-18].

Resulting 24-byte frame for the r31 update (DCP680 host):

| Byte index | Value | Meaning | Citations |
|---:|---|---|---|
| 0..3 | `68 68 68 EE` | prefix from init routine | [A-PKT-19] [A-PKT-20] [A-PKT-21] [A-PKT-22] |
| 4 | `A1` | command | [A-PKT-01] |
| 5 | `01` | byte `0x8047ac` | [A-PKT-02] [A-DAT-21] |
| 6 | `00` | zero stored by builder | [A-PKT-23] |
| 7 | `04` | record number = 4 for the 296-bank copy call | [A-PKT-03] [A-R31-06] |
| 8 | channel `ch` | channel argument | [A-PKT-04] |
| 9 | `1F` | sub-id 0x1f = block offset 0xF8 = r31 | [A-PKT-05] [A-R31-05] |
| 10 | computed byte | initialized 0 then overwritten from `FUN_0043fab0(ch)` in record-4 path (decompile: channel-flag byte) | [A-PKT-24] [A-PKT-25] [A-PIN-04] |
| 11 | not written | no write to `0x81ce0b` found in the inspected builder; value not asserted | [A-PIN-04] (no `pe` row issued) |
| 12..13 | `08 00` | payload length 8 (LE u16 at `0x81ce0c`; the 9-byte store at `0x43fd63` is wrapped over two objdump lines, so the write is corroborated by the decompile extract and the finalizer read) | [A-PKT-14] [A-PIN-04] [A-PIN-05] |
| 14..21 | r31 block bytes 0..7 | `[enable, Pol, gain_lo, gain_hi, time_lo, time_hi, eq_on, eq_preset]` | [A-PKT-15] [A-PKT-06] [A-R31-04] |
| 22 | XOR | XOR of frame bytes 4..21 | [A-PKT-16] [A-PKT-17] |
| 23 | `AA` | frame terminator | [A-PKT-18] |

With this layout the r31 time u16 occupies payload bytes 4..5, i.e. frame bytes
18..19, low byte first [A-R31-04] [A-PKT-06] [A-PKT-15]. Note the `0x81ce0a`
flag and `0x81ce0b` padding are filled by `FUN_0043fc80`/static buffer state as
summarized from the pinned decompile extract (not individually code-cited here);
the byte-length row at `0x43fd63` was intentionally not issued as a `pe` code row
because objdump wraps that 9-byte instruction over two disassembly lines (see
§11 errata on method).

## 7. Other time/delay/distance-labelled code — do not conflate with r31[4:6]

### 7.1 Dialog 108 `At.Time` / `Re.Time` / `Ratio` controls (r34/r35, not r31)

`FUN_0043fc80` also serializes r34/r35 (record 4, sub-ids 0x22/0x23)
[A-R31-06] [A-PIN-04]. The control-to-field wiring from the dialog-108 message
map at `0x7be970`, through the one-channel wrappers, to the object setters and
the r34/r35 bank writers is:

| Control IDs (edit / spin) | Map entry | Wrapper -> thunk -> leaf | Setter store | Object field | Bank write | Citations |
|---|---|---|---|---|---|---|
| 5620-5627 / 5650-5657 | entry 5620 pfn `0x401271` | `FUN_0043a690` -> `0x4042f0` | `0x4b0573` (`+0x1e6e`) | `FUN_004b0540` | r35[0] at `0x81db00 + ch*0x128` | [A-T108-M01] [A-T108-W01] [A-T108-S01] [A-T108-B05] |
| 5630-5637 / 5660-5667 | entry 5630 pfn `0x402df1` | `FUN_0043aa00` -> `0x4022a2` -> `FUN_0043a910` | `0x4b05f3` (`+0x1e70`) | `FUN_004b05c0` | r35[1] at `0x81db02 + ch*0x128` | [A-T108-M02] [A-T108-W02] [A-T108-S02] [A-T108-B06] |
| 5700-5707 / 5710-5717 | entry 5700 pfn `0x402f5e` | `FUN_0043ad70` -> `0x401bbd` -> `FUN_0043ac80` | `0x4b0673` (`+0x1e72`) | `FUN_004b0640` | r35[2] at `0x81db04 + ch*0x128` | [A-T108-M03] [A-T108-W03] [A-T108-S03] [A-T108-B07] |
| 9500-9507 / 9540-9547 | entry 9500 pfn `0x4046a6` | `FUN_0043bbc0` -> `0x403f53` -> `FUN_0043b8c0` | `0x4b03a3` (`+0x1e76`) | `FUN_004b0370` | r34[0] at `0x81daf8 + ch*0x128` | [A-T108-M04] [A-T108-W04] [A-T108-S07] [A-T108-B03] [A-T108-B01] |
| 9510-9517 / 9550-9557 | entry 9510 pfn `0x40517d` | `FUN_0043ca20` -> `0x404e76` -> `FUN_0043c790` | `0x4b04f3` (`+0x1e7c` byte) | `FUN_004b04d0` | r34[3] at `0x81dafe` (byte) | [A-T108-M05] [A-T108-W05] [A-T108-S06] [A-T108-B02] [A-T108-B04] |
| 9520-9527 / 9560-9567 | entry 9520 pfn `0x404575` | `FUN_0043c060` -> `0x404b47` -> `FUN_0043be40` | `0x4b0414` (`+0x1e78`) | `FUN_004b03f0` | r34[1] at `0x81dafa` | [A-T108-M06] [A-T108-W06] [A-T108-S04] [A-T108-B01] [A-T108-B03] |
| 9530-9537 / 9570-9577 | entry 9530 pfn `0x404395` | `FUN_0043c510` -> `0x405592` -> `FUN_0043c2e0` | `0x4b0484` (`+0x1e7a`) | `FUN_004b0460` | r34[2] at `0x81dafc` | [A-T108-M07] [A-T108-W07] [A-T108-S05] [A-T108-B02] [A-T108-B04] |

`FUN_004b4100` loads the two dwords `[+0x1e76]` and `[+0x1e7a]` and writes
`[ebx]` and `[ebx+4]` at `0x81daf8 + ch*0x128`; this is what covers r34[0..3]
at `+0x110..+0x116` [A-T108-B01] [A-T108-B02] [A-T108-B03] [A-T108-B04].
r35 gets the three u16 stores `+0x1e6e/70/72` at `0x81db00/02/04 + ch*0x128`
(r35 is at `+0x118`) [A-T108-B05] [A-T108-B06] [A-T108-B07].

**Semantics:** `At.Time`/`Re.Time` are time-like labels in the dialog-108
template of prior extracts [A-PIN-14] [A-PIN-13]; this track maps their data
path to r34/r35 but does **not** equate them with the per-channel speaker delay
r31[4:6] [A-R31-04]. Column-to-limiter/compressor naming remains `HYPOTHESIS`
based on template row labels, not proven by any string in code (see `str`
absence rows [A-STR-01]..[A-STR-06]). These fields are listed in this track only
to prevent conflation; they are not promoted as Time Alignment candidates.

### 7.2 `FUN_004d9d00`, `FUN_004da180`, `FUN_004db410` — NumEdit/time/distance helpers (different object class)

These routines operate on a different object layout with int32 fields
`+0x150` (value), `+0x158` (minimum/default), `+0x15c` (maximum), `+0x178`
(temperature-like term). No path was found from these fields to the 296-byte
bank or to `FUN_0043fc80` in the inspected code; the claim that they are a
generic NumEdit display class is `HYPOTHESIS`.

- `FUN_004d9d00` reads `+0x150` [A-NUM-01], compares it with `+0x158`
  [A-NUM-02]; if equal returns 20.0, otherwise multiplies the int32 by 1/48
  [A-NUM-03] [A-DAT-03]; formats with `"%0.3fMS"` at `0x7c8880` or
  `"%0.3f毫秒"` at `0x7c888c` [A-NUM-04] [A-NUM-05] [A-DAT-12] [A-DAT-13]. The
  `20.0` value is corroborated by the pinned `0x7bfb90` double [A-DAT-04]
  [A-PIN-03].
- `FUN_004da180` reads `+0x178` [A-DIST-01], computes
  `((0.6*term + 331.0)/1000.0) * time * 100.0` [A-DIST-02] [A-DIST-03]
  [A-DIST-04] [A-DIST-05] using doubles `0.6`, `331.0`, `1000.0`, `100.0`
  [A-DAT-06] [A-DAT-07] [A-DAT-08] [A-DAT-09], and formats with `"%0.0f厘米"`
  / `"%0.0fCM"` at `0x7c88bc`/`0x7c88b0` [A-DIST-06] [A-DIST-07] [A-DAT-15]
  [A-DAT-16] (and imperial `%0.0fINCH` string exists at `0x7c8898`
  [A-DAT-14]). This is a delay-time-to-distance style conversion
  (`HYPOTHESIS`); it is not the r31[4:6] formatter.
- `FUN_004db410` references the debug source path
  `F:\M680_3\Audio\NumEdit.cpp` (`0x8054b4`) [A-EDIT-01] [A-DAT-22], asserts the
  range relationship between `+0x150`, `+0x158`, `+0x15c` [A-EDIT-01] [A-PIN-03],
  and formats `raw` as `(raw + 3) * 0.1 ms` when `< 7` or `raw - 6 ms` otherwise
  [A-EDIT-02] [A-EDIT-03] [A-EDIT-04] [A-EDIT-05] [A-DAT-01] [A-DAT-11]. Only
  these two string constants are cited; the decimal string `%dms` is at
  `0x7c2c64` [A-DAT-11]. This class is distinct from the 296-bank records
  (`HYPOTHESIS` that it is a shared numeric-edit control helper).
- A separate `"延时(秒)=%f "` literal exists at `0x7ccc6c` [A-DAT-20] (GBK
  encoded, so it is a `pe` data row, not an RT_STRING `str` row). Its call site
  is in an unindexed extract function and no bank mapping was established; it is
  recorded as `UNKNOWN`/`HYPOTHESIS` and not treated as the r31 value formatter.

### 7.3 Report/label strings and the `Delay` report header

- The report header builder `FUN_00443360` pushes ASCII `"Delay"` at `0x7bfe90`
  [A-HDR-01] [A-DAT-19], as well as the Chinese labels at `0x7c047c` and
  `0x7c0470` [A-HDR-02] [A-HDR-03] [A-DAT-24] [A-DAT-25]. The `Delay` literal
  sits next to other report headers (prior extract dcp680-gui-handlers notes
  the neighbouring fields); this track does not rely on that prose.
- The `Delay` header's cell formatter may be the r31 formatter call in
  `FUN_00446190` [A-R31-15]; this link is `HYPOTHESIS` because the header
  builder and the cell routine are separate functions and no table index was
  established from one to the other.
- A debug source-path literal `F:\M680_3\Audio\Level_Delay_Dlg.cpp` exists at
  `0x805290` [A-DAT-23]. It is a compiler assert/source path, not a UI label or
  a control ID; no function-level binding to a Delay dialog was proven here.
  Similarly the bare literals `"INCH"` (`0x7cac9c`) and `"CM"` (`0x7caca4`)
  exist in `.rdata` [A-DAT-17] [A-DAT-18] alongside the format strings used by
  the NumEdit class (§7.2).
- `RT_STRING` resource searches return no Chinese or English delay/distance
  strings and no `毫秒/厘米` strings [A-STR-01] [A-STR-02] [A-STR-03] [A-STR-04];
  the single `time` match is the MFC prompt `"Please enter a date and/or time."`
  at resource id 61720 [A-STR-05] [A-STR-06]. Resource string anchors work as
  expected: 6112 -> `English`, 6113 -> `帮助(&F)`, 6114 -> `关于(&A)...`,
  6130 -> `Firmware Update` [A-STR-07] [A-STR-08] [A-STR-09] [A-STR-10].

## 8. Ranked candidate hypotheses (for Track C synthesis)

### H1 — r31[4:6] is DCP680's per-channel speaker delay/time parameter (host scope only)

- **Rank:** 1
- **Rationale:** storage and access path are fully wired: getter/setter at
  `obj+0x1e68`, writer at `0x81dae4`, packet sub-id `0x1f` with record 4; the
  formatter prints `ms`, and the UI edit helpers compute distance from the same
  raw value [A-R31-01] [A-R31-02] [A-R31-04] [A-R31-05] [A-R31-06] [A-R31-13]
  [A-R31-22] [A-R31-30].
- **Falsifier:** an instruction path where `0x81dae4`/`obj+0x1e68` is written
  or read as a different quantity, or the builder not actually sending the r31
  payload at sub-id 0x1f (would require contradicting `0x43fe8c`, `0x43fd5e`,
  and `0x4b39ef`).
- **Confidence:** `VERIFIED_STATIC` for the storage/wire path; the physical unit
  is `UNKNOWN` because of the internal conflict in §5.
- **Citations:** [A-R31-01]..[A-R31-06], [A-R31-21]..[A-R31-35], [A-PKT-01]..[A-PKT-22].

### H2 — The two conflicting interpretations are one host bug / legacy unit mismatch

- **Rank:** 2
- **Rationale:** same object field `+0x1e68` and same clamp `0x3c0` are used with
  two incompatible scales: formatter = 0.1 ms then 1 ms steps (§4); step
  helpers = 48 kHz samples, 20 ms max, with distance output (§5). `0x3c0` is
  exactly 20 ms at 48 kHz and also the formatter's raw clamp, which is
  suspicious [A-R31-18] [A-R31-22] [A-R31-24].
- **Falsifier:** evidence that the step helpers receive a different object's
  field, or that the formatter/helper pair is never reached from the same
  dialog; both would demote this to mere coincidence.
- **Confidence:** `HYPOTHESIS` (unit mismatch is `VERIFIED_STATIC`; cause is
  not).
- **Citations:** [A-R31-07]..[A-R31-14], [A-R31-21]..[A-R31-35], [A-DAT-03],
  [A-DAT-04], [A-DAT-06], [A-DAT-07], [A-DAT-08], [A-DAT-09], [A-DAT-26],
  [A-DAT-27], [A-DAT-28].

### H3 — `Delay` report column is the r31[4:6] formatter output

- **Rank:** 3
- **Rationale:** a report header string `"Delay"` is pushed at `0x4454f0`
  [A-HDR-01], and a separate UI/report cell routine calls the r31 formatter at
  `0x448544` [A-R31-15].
- **Falsifier:** locating the report table filler that binds the header at
  `0x7bfe90` to a different cell formatter, or a table index showing `Delay`
  maps to another object field.
- **Confidence:** `HYPOTHESIS`.
- **Citations:** [A-HDR-01], [A-DAT-19], [A-R31-15], [A-R31-13].

### H4 — Dialog-108 time-labelled controls are dynamics time constants (not speaker delay)

- **Rank:** 4
- **Rationale:** their complete map->wrapper->handler->setter->r34/r35-bank
  chain is disjoint from r31[4:6] (§7.1) [A-T108-M02] [A-T108-M06] [A-T108-M07]
  [A-T108-W02] [A-T108-W06] [A-T108-W07] [A-T108-S02] [A-T108-S04] [A-T108-S05]
  [A-T108-B04] [A-T108-B06] [A-T108-B07]. Template labels use `At.Time` /
  `Re.Time`, and one handler subtracts `0x32` from the spin control (decompile
  extract) [A-PIN-12] [A-PIN-13].
- **Falsifier:** a bank reader that copies r34/r35 into r31 or a DSP-side
  consumer outside DCP680; not found statically here.
- **Confidence:** `VERIFIED_STATIC` for the distinct wiring; `HYPOTHESIS` for
  the limiter/compressor semantic naming.
- **Citations:** §7.1 rows, [A-PIN-12], [A-PIN-13].

### H5 — NumEdit `+0x150` class is a generic delay/distance display helper

- **Rank:** 5
- **Rationale:** `NumEdit.cpp` debug path [A-EDIT-01], time (`MS`/`毫秒`) and
  distance (`CM`/`CM`/`INCH`) formats, speed-of-sound constants, and `1/48`
  scaling [A-NUM-01]..[A-NUM-05], [A-DIST-01]..[A-DIST-07], [A-EDIT-02]..
  [A-EDIT-05], [A-DAT-03], [A-DAT-06]..[A-DAT-09], [A-DAT-12]..[A-DAT-16].
- **Falsifier:** finding a direct mapping from `+0x150` to a 296-bank record or
  the packet builder; none found in this track’s inspected code.
- **Confidence:** `HYPOTHESIS`; no link to r31[4:6] or to any ZAC-009 field.
- **Citations:** §7.2 rows.

## 9. PXE-DSP APP AV1.08 — PENDING/BLOCKED

`PXE-DSP APP AV1.08` is **not present** in the available artifacts (only
`DCP680.exe` exists in the reverse-engineering tree used here; this was checked
by filename before the task). This report therefore contains **no PXE-DSP
analysis**; any PXE statement would be invented. Status: **PENDING/BLOCKED**
until the operator supplies the binary. No delay to Track B or Track C was
introduced for this item.

## 10. PENDING ITEMS (hardware / unresolved — NOT EXECUTED)

1. What does the physical ZAC-009 device do with the DCP680 r31 payload? No
   hardware was connected; no runtime confirmation exists.
2. Which scale is real on the device: formatter (0.1 ms/1 ms, up to 870 ms) or
   step helper (1/48 ms, 0..20 ms, distance cm/inch)? The two DCP680 code paths
   conflict ([A-R31-22], [A-R31-13]); only protocol correlation with the ZAC-009
   firmware and/or a future approved hardware measurement can settle it.
3. Which dialog resource/control ID (if any) drives the per-channel
   `FUN_004f1cd0` handler? The handler and its clamp are verified, but the
   control-ID binding was not established ([A-R31-16]..[A-R31-20]).
4. Is the DCP680 `Delay` report column wired to r31[4:6] or another field?
   (`HYPOTHESIS` only; [A-HDR-01], [A-R31-15]).
5. Does the `延时(秒)=%f ` string at `0x7ccc6c` belong to an unrelated
   UI/time display? (`UNKNOWN`; [A-DAT-20]).
6. Is the DCP680 serial/HID send layer (`FUN_00500790` / `FUN_00500800`)
   reordering or bridging the frame? Only the call sites are cited
   ([A-PKT-10], [A-PKT-11]); no traffic was captured.

## 11. ERRATA (append-only)

Append-only corrections to prior artifacts. No existing file was edited.

### ERRATA-1 — right-column dialog-108 mapping in `dcp680-task5-report.md` Q3 is shifted

The prior report mapped the right-hand edit/spin columns as 9510 -> `FUN_0043be40`
-> `+0x1e78`, 9520 -> `FUN_0043c2e0` -> `+0x1e7a`, 9530 -> `FUN_0043c790` ->
`+0x1e7c`. The pinned message-map entries and the wrapper/leaf/setter chain show
the **rotated** assignment:

- 9510/9550 -> map pfn `0x40517d` -> `FUN_0043ca20` -> `FUN_0043c790` -> setter
  `0x4b04d0` -> `+0x1e7c` (r34[3], byte at `+0x116`) [A-T108-M05] [A-T108-W05]
  [A-T108-S06] [A-T108-B02] [A-T108-B04].
- 9520/9560 -> map pfn `0x404575` -> `FUN_0043c060` -> `FUN_0043be40` -> setter
  `0x4b03f0` -> `+0x1e78` (r34[1] at `+0x112`) [A-T108-M06] [A-T108-W06]
  [A-T108-S04] [A-T108-B01] [A-T108-B03].
- 9530/9570 -> map pfn `0x404395` -> `FUN_0043c510` -> `FUN_0043c2e0` -> setter
  `0x4b0460` -> `+0x1e7a` (r34[2] at `+0x114`) [A-T108-M07] [A-T108-W07]
  [A-T108-S05] [A-T108-B02] [A-T108-B04].

The left column (5620/5630/5700 families) matches the prior report
([A-T108-M01] [A-T108-M02] [A-T108-M03], [A-T108-S01] [A-T108-S02] [A-T108-S03]).
This also changes the semantic guess in that report's Q3 (Ratio/At.Time/Re.Time
column association): the raw wiring is the factual correction; naming remains
`HYPOTHESIS` only.

### ERRATA-2 — legacy `dcp_rtstrings.json` ids are shifted by 16

Per the pinned contract §4.2 and observed behaviour, legacy `rtstrings` ids use
`block*16 + idx`, which is shifted by 16 relative to the real PE block id
`(block_id - 1)*16 + index`. Example: correct `resid 6112` decodes `English`
and `resid 6113` decodes `帮助(&F)` [A-STR-07] [A-STR-08] [A-PIN-11]. Do not
reuse the legacy numbering.

### ERRATA-3 — `dcp680-gui-handlers.md` §4 `Delay` row "no handler found"/"formatter only" needs qualification

- Per-channel editing code **does exist** and operates on `obj+0x1e68`: the
  getter call (`0x4f1d05`), key-dispatch branch (`0x4f1d16`), clamp
  `[0, 0x3c0]` (`0x4f1d66`, `0x4f1d76`) and setter call (`0x4f1d9a`) are
  verified-static [A-R31-16]..[A-R31-20]; step helpers are `FUN_00441760` and
  `FUN_00441b50` [A-R31-21]..[A-R31-35]. The still-missing part is the dialog
  control-ID binding, not the editing code [A-PIN-06].
- The earlier note that `FUN_004d9d00` / `FUN_004da180` are "just formatters on
  another class" is incomplete: `FUN_004da180` implements a speed-of-sound
  distance conversion with `331.0`/`0.6`/`1000.0`/`100.0` [A-DIST-01]..[A-DIST-07],
  and `FUN_004d9d00` uses a special `+0x150 == +0x158 -> 20.0` branch
  [A-NUM-01]..[A-NUM-03]; both remain unrelated to r31[4:6] (§7.2), but they
  are not simple value formatters.

### ERRATA-4 — `dcp680-task5-report.md` Q1 "no ms -> raw conversion found" is too absolute

The step helpers include an inverse conversion path: `fdiv QWORD PTR
ds:0x8047a0` (divide by 1/48, i.e. multiply by 48) with an `fadd` of `0.5` and
integer conversion inside the step search, clamped to `[0, 0x3c0]`
[A-R31-23] [A-R31-24] [A-DAT-05] ([A-DAT-03]). Also Q1 mentions only the
display formatter's 0.1/1 ms branch; the same field is treated as 48 kHz
samples by the step helpers and includes distance maths (§5.2). The two
interpretations are both `VERIFIED_STATIC` as code behaviour; their physical
resolution is `UNKNOWN` and goes to synthesis.

### ERRATA-5 (method) — symbol-index gap for unindexed routines and objdump line wrapping

- The pinned extract symbol index has no separate function header for the frame
  finalizer starting at `0x43fb30` (nor for a few other helper routines such as
  `0x4f1df0`). Rows `A-PKT-12`..`A-PKT-18` therefore carry the index-resolved
  enclosing name `FUN_0043f870` with an explanatory note; the instruction bytes
  and disassembly text are still derived from the executable. This is a
  presentation/extract limitation; no existing extract was edited.
- `out/full_disasm.txt` wraps instructions longer than 7 bytes onto a second
  line (e.g. the 9-byte `mov WORD PTR ds:0x81ce0c,0x8` at `0x43fd63`). Such
  instructions are not cited as `pe` code rows; the payload-length word is
  instead cited from the finalizer's read at `0x43fbb2` [A-PKT-14] and the
  decompile corroboration [A-PIN-04] / [A-PIN-05].

## 12. Explicitly unverified / not claimed

- No runtime confirmation of any field, value, or packet on real hardware.
- No claim about ZAC-009 firmware behavior or Bank 03 semantics from this track;
  Track A only covers DCP680 `DCP680_HOST_APP` artifacts.
- No claim that the dialog-108 limiter/compressor columns are named as such in
  code; that remains a template-layout `HYPOTHESIS`.
- No claim that the `Delay` report column, NumEdit `+0x150` class, or
  `延时(秒)` literal are connected to r31[4:6]; they are kept distinct.
- No PXE-DSP analysis (artifact absent, `PENDING/BLOCKED`).
- No edits to `python-zac009/docs/protocol-reference.md` or
  `parameter-map.json`; any contradiction above is recorded only here.
