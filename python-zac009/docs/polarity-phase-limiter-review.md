# ZAC-009 Polarity, Phase and Limiter — Independent Review

- **Review date:** 2026-12-25
- **Reviewer:** independent reviewer (code-reviewer role), static/offline only
- **Repository:** `/home/xdien/workspaces/zac009-core-sdk`, branch `main`
- **Reviewed commits:** `1f5ba11` (Track A), `3400ff5` (Track B), `4b59636` (Track C); base `4cfeb4b`
- **Brief:** `/home/xdien/workspaces/zac009-polarity-phase-limiter-task.md`
- **Review verdict:** **CHANGES REQUIRED** (three corrections in Track B listed in §6; all other checked claims are supported at the stated confidence)

## 1. Scope and constraints

This review independently re-derived the key claims from the original DCP680 PE/disassembly and the pinned ZAC-009 MLPH-EV1.03 firmware listing/dumps, rather than trusting the delivery reports or their citation CSVs. It checked Track A (polarity/phase), Track B (limiter), Track C (signals, plan, checklist, SDK proposal), the candidate matrices, offline verifiers/tests, GUI-to-packet traces, firmware addresses, data types/scaling, DSP serialization, persistence and side effects, alternatives, H9/H10 independence, absence of a limiter enable/disable claim, polarity `r31[1]` candidate status, P2 deferral, exact signal properties, and the limiter threshold estimator.

No hardware, amplifier, A1/A2 command, EEPROM write, firmware flash, UART/GPIO injection, preset change, oscilloscope, speaker, or production system was accessed. The reviewer modified no repository file other than this review report. No existing Phase 1 Time Alignment or SDK file was altered in the reviewed commits.

## 2. Commands and evidence re-run

### 2.1 Git state and deliverables

```text
$ git log --oneline -5
4b59636 Track C polarity/phase/limiter: tín hiệu WAV, script đo ngưỡng, kế hoạch kiểm chứng và checklist vận hành
3400ff5 Track B limiter: phân tích tĩnh DCP680 CH1-CH8 + Bank04/r34/r35 ZAC-009, citations CSV và verifier offline
1f5ba11 Track A polarity/phase: DCP680 polarity chain + ZAC raw r31[1] candidate and offline verifier
4cfeb4b Phase 2 preparation: safe r31[4:6] validation tool, 500ms burst WAV, worksheet, static verification doc, offline tests
a0f6342 Re-review F1/F2 fix: update time-alignment-review.md verdict to PASS with append-only addendum (t_3d9720d3)

$ git status --short
?? AGENTS.md
```

All required deliverables exist at the exact brief paths: Track A `polarity-phase-analysis.md`, `polarity-phase-candidates.csv` (plus `polarity-phase-citations.csv` and verifier); Track B `limiter-analysis.md`, `limiter-candidates.csv`, `limiter-citations.csv`, verifier and tests; Track C `hardware-validation-plan.md`, `polarity-phase-limiter-operator-checklist.md`, `polarity-phase-limiter-sdk-proposal.md`, four WAVs, blank worksheet CSV, generator, plotter and tests. Commit stats show only new files in these paths; `python-zac009/zac009_sdk/` and existing Time Alignment files were not modified.

### 2.2 Offline verifiers and tests (exact outputs)

```text
$ python3 python-zac009/tools/verify_polarity_phase_citations.py
OK: 223 citation rows verified from pinned artifacts
OK: 11 candidate rows valid (schema + ranks + status)
OK: analysis doc citation/candidate reference & guard checks (polarity-phase-analysis.md)
EXIT:0

$ python3 python-zac009/tools/verify_limiter_citations.py --check
OK: 162 limiter citation checks + 36 candidate rows + 10 pinned artifacts + doc consistency verified
EXIT:0

$ python3 -m unittest python-zac009/tests/test_limiter_verifier.py python-zac009/tests/test_polarity_phase_limiter.py -v
Ran 18 tests in 14.810s
OK
```

The verifiers re-hash their pinned artifacts and re-derive row bytes/instructions; the limiter verifier tests include tamper, unknown-citation and `VERIFIED_RUNTIME` rejection. A limitation observed during this review: these checks validate that cited line/instruction/bytes exist and that document wiring is consistent, but they do **not** prove that a prose claim matches the cited instruction's semantic path. The Track B defects in §5 passed the verifier.

Pinned SHA-256 values independently confirmed with `sha256sum` during review:

- `DCP680.exe`: `b5aead0e6ddb2e84e63ea9a4abeeaa9a2862ca1dd1bb285b364b3313efa92f29`
- `out/full_disasm.txt`: `80da44cbe110b1d0a0d7fe37c2e9fdc5ffda23e9727e1d421bc2946c3235ac2b`
- `verified-run/input/flash_64k.bin`: `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386`
- `verified-run/evidence/listing.tsv`: `1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819`
- `verified-run/evidence/ghidra_functions.csv`: `3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297`
- `python-zac009/export-01/bank-04.bin`: `f11f8713d85faef971c1391476781f3b3a81c2d93cea28926f92a12c0b61ad72`
- `python-zac009/export-01/bank-03.bin`: `52dbd4365b026555e3382c056240376d3aa319c7e46c1aa7c38caa4883570517`
- `preset-mode4/bank-04.bin`: `7f615bd046db2df4b8924eb261c8304f2520ea84a137afb828f38d9df1571a0e`
- `verified-run/evidence/decompiled/080098ec.c`: `3584d07ac088a0d30158c722c271a087667e79ba1e69f4c786ec36069254bc5d`
- `verified-run/evidence/decompiled/0800a1a0.c`: `20dc340fead410a484db78c8887d8b9f63482ab709fc5cf57e3601877dfcea6a`

### 2.3 Independent original-binary / firmware checks

- **DCP680 dialog 522:** independent DIALOGEX parse found 163 items, including eight `Button`/`ORD:128` controls with ids `3070..3077`, style `0x50010000`, at `y=297`, `x=321,384,447,510,572,635,697,760`, empty titles. The message map at `0x7c6d40` contains eight matching entries (`msg=0x111`, `code=0`, `idLo=idHi=3070+i`, `sig=0xc`); channel-0 `pfn=0x4014bf` is a thunk to `0x4c4fa0`, which calls the common handler thunk `0x405367 -> jmp 0x4c4e30`.
- **DCP680 dialog 108:** independent parse found 153 items: 57 edits (`2059`, `5620..5627`, `5630..5637`, `5700..5707`, `9500..9537`), 57 spin controls, 13 combos (`5640..5645`, `9130..9135`, `2063`), 18 statics, 8 buttons/group boxes, **zero combobox-style checkbox controls** and zero checkbox items. This independently confirms Track B's inventory and absence of an enable/disable checkbox.
- **DCP680 constants/scaling:** raw PE reads at `0x7c2c78 = 0.1` and `0x7c6708 = 30.0`; `0x4b49e8..0x4b49fa` computes `raw*0.1-30.0` with `%0.1fdBu`; `0x4b4ad2` compares `<=6` and computes `(raw+3)*0.1` with `%0.1fms`; `0x4b4c15` jump table (`0x4b4cbe`) maps raw `0..5` to `Atk * 2` etc.; constructor writes `[0x12c,0x38,0x64,0x1]` at `+0x1e76..+0x1e7c` and `[0x1a4,0x38,0x64]` at `+0x1e6e..+0x1e72`. Confirms Track B §1.3/§1.2 and candidate rows 23–25, 28.
- **DCP680 polarity objects:** `0x4afa80` writes `[+0x1e60]`; `0x4b38e0` copies `this+0x1e60` to `0x81dae1 + ch*0x128` and calls `0x43fc80(4,ch,0x1f)`; `0x4b4676..0x4b4694` selects `0x7c66e0` (`反相`) for nonzero and `0x7c66d8` (`正相`) for zero. Raw PE strings `Pol+`/`Pol-`/`正相`/`反相` are present at `0x7c66c8/0x7c66d0/0x7c66d8/0x7c66e0`; `Phase`/`phase`/`Polarity`/`degree`/`Reverse` raw counts are 0; the only two `Invert` hits are GDI import names `InvertRect` (`VA 0x83257a`) and `InvertRgn` (`VA 0x832f4e`). Confirms Track A §3.1–3.2.
- **DCP680 frame:** `0x43f489..0x43f49e` writes `68 68 68 EE` at `0x81ce00`; `0x43fd2a` writes mode `A1`; `0x43fd31` loads `ds:0x8047ac = 0x01`; group/channel/record are written at `0x81ce07/08/09`; `0x43fd63` writes word `8` at `0x81ce0c`; `0x43fe8c` reads bank bytes; `0x43ff21` pushes length `0x18`; `0x43f4a5` writes `AA` at `0x81cf3b`. Confirms Track A §3.4 frame map and that `r31[1]` is frame byte 15 (payload byte 1).
- **ZAC Bank04 refs:** independent scan of all 15,706 listing rows found 0 occurrences of each effective address `0x20000da6 + b*0x128 + off` for `off` in `0xF8,0xF9,0xFB..0xFF`, 8 occurrences for `off=0xFA` (all in `FUN_0800aaa4` UART1 paths, blocks 0/4/5 at `0x20000ea0/0x20001340/0x20001468`), and 0 occurrences for Bank03 r31 `0xF8..0xFF`. Base token counts: `20000da6:PARAM` 5 rows, `20000806:PARAM` 2 rows. Confirms Track A §4.2/4.5.
- **ZAC A1 group4 (`FUN_0800a1a0`):** `0x0800a368 cmp r6,#0xa` / `bhi return` accepts block `0..10`; `0x0800a36e cmp r7,#0x24` / `bhi return` accepts record `0..0x24`; raw payload copy at `0x0800a402..0x0800a410`; `0x0800a412 cmp r7,#0x24; beq 0x0800a3a2` skips serialization for record `0x24` after the bytes are written; EEPROM path at `0x0800a382..0x0800a398` uses `slot*0x1120 + block*0x128 + 0x9a0`, length `0x128`. This is the source of deficiency D1 below.
- **ZAC A2 group4 (`FUN_0800802c`):** selector `0x77` copies the 296-byte block raw from `0x20000DA6 + block*0x128` (and slot EEPROM `0x9a0 + slot*0x1120 + block*0x128`) with no byte transform; the inspected path has no explicit block/record gate. Confirms Track A §4.3 raw-read claim, with a precision caveat on out-of-range blocks.
- **ZAC USART2 serializer (`FUN_080098ec`):** groups 1/2/3 return without a DSP payload; group 4 computes `0x20000DA6 + block*0x128 + record*8`, reads 8 raw bytes, emits a frame headed `5A 5A 5A EE 51 01 03 ...` with length `08`, payload, block/record echo, XOR checksum and `AA`, through byte-out `0x08009a4c -> 0x08009e64`. This confirms Track A §4.4 and contradicts Track B §2.2's `55 55 55 DD` sentence (D2).
- **Signal bytes:** independently read with Python `wave`/`struct`: P1 is 48 kHz, stereo, 16-bit, 96,000 frames (2.0 s), identical L/R, peak 3277 (-20 dBFS); L1 is 592,800 frames (12.35 s), identical L/R, measured stable-step peaks `-39.991, -30.002, -24.002, -18.0, -12.0, -9.0, -6.0, -3.0 dBFS`; L2 is 130,752 frames (2.724 s), peak 16,422 (-6 dBFS); L3 is 96,768 frames (2.016 s), peak 16,422. No `p2*` file exists. All WAVs are stereo-identical.
- **Generator determinism:** regenerated all signals to a scratch directory; all four SHA-256 hashes matched the committed files exactly (e.g. P1 `6d92ebb1…5eed`, L1 `48047c77…7b72`, L2 `0fb959fe…f5c2`, L3 `dcbb66ed…d989`).
- **Plotter:** blank worksheet CLI exits 2 with `row 2: output_dbfs_limiter_disabled is blank — fill measurements before plotting`; synthetic transfer data (`-40..-3` input, limiter clamping at -12) produced `threshold_status: ESTIMATED`, `threshold_first_observed_input_dbfs: -9.0`, interpolated `threshold_input_dbfs: -11.69`, `max_gain_reduction_db: 9.0`, and a valid SVG. This is the documented behavior of the chosen 0.5 dB divergence rule, not a measurement.

## 3. Per-claim verdicts

| # | Claim / artifact | Verdict | Independent basis / notes |
|---|---|---|---|
| 1 | DCP680 binary polarity chain: dialog 522 controls 3070..3077 → handler `0x4c4e30` → setter `0x4afa80` → writer `0x4b38e0` → group 4 record `0x1f`, payload byte 1 | **VERIFIED_STATIC** (host path) | Re-derived resources, message map, thunks, setter/writer instructions, formatter strings, and 24-byte frame builder. Transport below finalizer was not traced (stated scope). |
| 2 | DCP680 continuous phase (degrees) absent from host application | **VERIFIED_STATIC** (host absence); DSP side **UNKNOWN** | Whole-file raw counts are 0 for Phase/polarity/degree/degree-symbol/Chinese phase terms; only GDI `Invert*` false positives. |
| 3 | DCP680 alternatives: `r31[0]` on/off, `r31[2:3]` gain, `r31[4:5]` time, `r31[6]` EQ propagation, `r31[7]` preset-like, `r33` routing lanes | **VERIFIED_STATIC** for DCP680 object mapping / labels; ZAC semantics **UNKNOWN** | Object offsets and writer stores independently align; observed ZAC distributions match report (export r31[1] is 0 in all 10/10; r31[0] 5/5; r31[6] 9/1; r31[7] all 6; mode4 r31[1] all 0). |
| 4 | ZAC Bank04 `r31[1]` (`B+0xF9`, record `0x1F`) is a raw host-accessible polarity candidate; ZAC MCU does not interpret it | **VERIFIED_STATIC** for storage/A1/A2/group4 serialization; ZAC audio semantics **HYPOTHESIS** (rank 1) | A1 raw copy, A2 `0x77` raw read, serializer raw byte loop, EEPROM raw save, and zero fixed-offset MCU references for `+0xF9` all independently checked. No runtime evidence; no observed `1` value. |
| 5 | ZAC `r31` fixed-offset consumer scan and Bank03 no-DSP-carrier conclusion | **VERIFIED_STATIC** for fixed-address absence and group3 no-TX | Independent scan confirms 0 refs for r31 bytes `+0xF8/+0xF9/+0xFB..+0xFF`; only `+0xFA` has UART1 panel refs. Alias-only pointer consumers remain unexcluded by definition. Bank03 group3 serializer returns before TX. |
| 6 | ZAC A1 group 4 raw Bank04 write, EEPROM persistence and send gating | **VERIFIED_STATIC** for raw write/EEPROM/serialization; **Track B gate wording is wrong** (D1) | Actual gate: block `0..10`, record `0..0x24`; record `0x24` is written/EEPROM-saved but skip-send; `0x22/0x23` are accepted and serialized. Track A's candidate path is not invalidated; Track A's "other paths" caveat is imprecise (see §5.4). |
| 7 | ZAC USART2 group 4 serialization sends 8 raw payload bytes with header/XOR/terminator | **VERIFIED_STATIC** | Header is `5A 5A 5A EE 51 01 03 ... AA`; group 4 address is `0x20000DA6 + block*0x128 + record*8`; no transform. Track A §4.4 correct; Track B §2.2 header sentence is wrong (D2). |
| 8 | DCP680 Dialog 108 CH1–CH8 limiter/compressor UI inventory, zero checkbox, handler/control mapping, r34/r35 writer path, defaults | **VERIFIED_STATIC** for inspected host binary; enable/disable existence **UNKNOWN** | Independent DIALOGEX parse confirms 153/57/57/13/18/8 counts and zero checkboxes; defaults and formatters re-read from disassembly/PE constants; r34/r35 writers at `0x4b3ec0`/`0x4b3f60` store the stated words into `0x81daf8`/`0x81db00` and notify with records `0x22`/`0x23`. No enable bit claim is made. |
| 9 | DCP680 limiter labels/scaling must not be transferred to ZAC; ZAC `r34`/`r35` raw storage/serialization only | **VERIFIED_STATIC** for mismatch/raw paths; ZAC limiter semantics and enable **HYPOTHESIS/UNKNOWN** | DCP680 `[300,56,100,1]` / `[420,56,100]` vs ZAC observed `[1..6,56,500,1]` / `[420,56,500,0,0]`; no fixed-address MCU consumers (0 refs for all 80 r34/r35 bytes); no enable bit in Dialog 108; DSP peer absent. |
| 10 | H9/H10 independence | **VERIFIED_STATIC** for storage geometry; audio/processing independence **HYPOTHESIS** | Ten 0x128 blocks in RAM/template/exports/EEPROM layout; observed H9/H10 byte differences in mode dumps; Track B and Track C both limit the claim to storage and require measurement for audio independence. |
| 11 | PXE-DSP APP AV1.08 absent; P2 continuous-phase deferred, no fabricated analysis | **PENDING/BLOCKED / UNKNOWN** (properly documented) | Artifact absent in reviewed workspace; no PXE analysis or predicted phase degrees were fabricated. P2 manifest `DEFERRED_NOT_PREPARED`; no P2 WAV generated. |
| 12 | Track C signals P1/L1/L2/L3 exact properties and deterministic regeneration | **VERIFIED_STATIC** (offline artifacts) | Independent WAV inspection confirmed sample rate/channels/width, durations, identical L/R, exact L1 steps (within rounding), P1 -20 dBFS, no P2 files; regenerated hashes match all committed files. |
| 13 | Plotter transfer curve and threshold estimate behavior | **VERIFIED_STATIC** (offline code behavior) | Blank row rejection, SVG/JSON output, 0.5 dB divergence selection, linear interpolation and slope/max-reduction fields tested independently. Minor non-blocking JSON row-key inconsistency noted in §5.4. |
| 14 | Hardware validation plan, operator checklist and SDK proposal safety | **VERIFIED compliant** | All hardware steps marked NOT EXECUTED/PENDING OPERATOR APPROVAL; RCA line-level only, no speakers initially, BTL ground warning, full Bank04 backup/SHA-256, per-write approval, no auto-continue/retry/rollback, restoration with full-block equality, P2 deferred, no enable/disable bit invented, proposal read-only/dry-run and units left unknown. |
| 15 | No candidate is marked `VERIFIED_RUNTIME` | **VERIFIED** | No deliverable promotes any polarity, continuous-phase or limiter field to runtime-confirmed; all runtime questions remain pending physical measurement. |

## 4. Alternative interpretations and independence checks

- **Polarity:** `r31[1]` is the only candidate with a complete DCP680 host chain (binary `Pol+`/`Pol-`). Alternatives `r31[0]` (On/OFF), `r31[6]` (EQ-propagation-like), `r31[7]` (constant `0x06`), `r31[2:3]` (panel level), `r31[4:5]` (time/delay) and `r33` routing lanes are correctly separated and not promoted. Continuous phase is absent from host evidence and has no ZAC MCU consumer; the only remaining possibility would be inside the absent DSP peer (`UNKNOWN`).
- **Limiter:** DCP680 left column maps statically to r35 and right/ratio column to r34 in the host binary, but the ZAC r34/r35 records are stored and sent as raw 8-byte blocks with zero fixed-offset MCU consumers; label/unit transfer is correctly rejected. Dialog 108 has no enable checkbox and no bypass bit was found; `ZAC-LIMITER-ENABLE` and `DCP-ENABLE-DISABLE` remain `UNKNOWN`, with no invented bit. H9/H10 storage independence is established; audio independence is correctly left as `HYPOTHESIS`. PXE-DSP evidence is correctly recorded as blocked, not fabricated.

## 5. Deficiencies

### 5.1 Blocking — D1: A1 group-4 record/block gate is stated incorrectly

`limiter-analysis.md:205-206` says: “Host A1 handler `0x0800A1A0`: group 4 is written to the Bank04 RAM bank; record gate allows `record <= 0x23` (so r34/r35 accepted, `L-ZAC-21..23`).” `limiter-candidates.csv` rank 14 repeats “accepts records 0..0x23” and “record index <=0x23 gate.”

Original listing evidence (`verified-run/evidence/listing.tsv`):

- `0800a368 cmp r6,#0xa` / `0800a36a bhi.w 0x0800a252` → block `0..10` accepted (block 10 is outside the 10-block `0..9` Bank04 geometry).
- `0800a36e cmp r7,#0x24` / `0800a370 bhi 0x0800a36a` → record `0..0x24` accepted.
- `0800a412 cmp r7,#0x24` / `0800a414 beq 0x0800a3a2` → record `0x24` is stored and EEPROM-persisted, but its serializer send is skipped.
- `0x0800a382..0x0800a398` performs the slot/block EEPROM copy; `0x0800a402..0x0800a410` performs the raw payload copy.

The conclusion that records `0x22`/`0x23` are accepted and serialized is correct; the stated gate and range are wrong, and the side effect (block 10 / record `0x24`) is relevant to write safety.

### 5.2 Blocking — D2: USART2 serialization header is wrong

`limiter-analysis.md:210-213` says the group-4 frame bytes “start with `55 55 55 DD` (from the existing Track C evidence)”. That is the ZAC **host/USART1** request framing, not the DSP-bound USART2 framing. Original pinned `080098ec` decompilation and listing show the USART2 frame prefix `5A 5A 5A EE` and layout `5A 5A 5A EE 51 01 03 <group> <block> <record> <flag> 08 <8 payload bytes> <block> <record> <xor> AA`. Track A §4.4 states this correctly. The existing citations `L-ZAC-19..20` only prove the byte-out call, not the header, so this sentence is also unsupported by its citations.

### 5.3 Blocking — D3: Mislabeled/incorrect citation `L-ZAC-23`

`limiter-citations.csv:161` defines `L-ZAC-23` at `line 12583; addr 0800a1f4`, `beq 0x0800a1ee`, described as “A1 group4 record 4 special case check.” Address `0800a1f4` is reached from the `param_2 == 9` dispatch path (`0800a1e0` onward), not the group-4 path (`0800a2d8 -> 0800a368`), and it compares record `4`, not `0x24`. It is cited as support for the group-4 gate in `limiter-analysis.md:206`, and is included in the evidence lists for candidate rows 14 and 15. Replace it with correct group-4 gate/record-`0x24` citations at `0800a368`, `0800a36e` and `0800a412` (or add correct rows and update references), then keep `limiter-analysis.md`, candidates CSV and verifier/tests consistent.

### 5.4 Non-blocking precision issues (recommended clean-up while applying the fixes)

- **Track A `polarity-phase-analysis.md:283-285`:** the caveat says A1/A2 handlers accept out-of-range block/record values “in other paths.” For A1 group 4 this occurs on the same path (block 10 and record `0x24` accepted; `0x24` persisted but not serialized). Also the inspected A2 group-4 selector `0x77` path has no explicit block/record bound. Reword to make clear that the validation tooling must restrict writes to blocks `0..9` and the intended records and must never fuzz out-of-range indices.
- **Track C `hardware-validation-plan.md:7`:** labels `1f5ba11`/`3400ff5` as “Base repository commit”; base is `4cfeb4b`. Minor metadata wording.
- **Track C `hardware-validation-plan.md:111`:** “DCP680 left limiter maps to ZAC Bank04 r35” should read as a candidate correspondence only (the same document and Track B correctly reject label/unit transfer); consider “schema-corresponding candidate” wording.
- **Plotter `plot_limiter_transfer.py:81-87`:** `gain_reduction_db` is added only to rows up to and including the first threshold crossing, so rows after the crossing lack the key in the JSON `rows` array. The threshold estimate itself is unaffected; add the field to all rows for clean output.
- **Verifier strength:** the citation verifiers validate line/string presence, not semantic path correctness. The D1–D3 issues passed the existing verifier; after fixing, re-run both verifiers and the 18 tests, and include a semantic spot-check of the corrected group-4 and frame-header citations in the re-review.

## 6. Required changes before PASS

1. **Fix Track B A1 group-4 gate text and candidate metadata** (`limiter-analysis.md` §2.2, `limiter-candidates.csv` rank 14): state block gate `0..10` (noting 10 is out of Bank04 `0..9` geometry) and record gate `0..0x24`; state record `0x24` is stored/EEPROM-persisted but does not send; keep the correct conclusion that `0x22/0x23` are accepted and serialized.
2. **Fix Track B USART2 framing text and citation** (`limiter-analysis.md` §2.2): replace `55 55 55 DD` with the actual `5A 5A 5A EE 51 01 03 … AA` layout, and cite the original `080098ec`/listing/decompiled evidence plus Track A's verified serializer section.
3. **Correct/replace `L-ZAC-23`** (`limiter-citations.csv` and candidate evidence references): cite the actual group-4 gate instructions `0800a368`/`0800a36e`/`0800a412`; remove the mislabeled group-9 `0800a1f4` citation from group-4 gate evidence.
4. Re-run `verify_polarity_phase_citations.py`, `verify_limiter_citations.py --check`, and both unit-test modules; ensure the counts/exit codes remain clean. Apply the minor wording fixes in §5.4 if practical; they are not by themselves blockers.

## 7. Residual risks and pending items

- **No runtime validation:** zero physical measurements; no `VERIFIED_RUNTIME` evidence for polarity semantics, limiter behavior, units, thresholds, attack/release, or H9/H10 audio independence.
- **Missing peer artifacts:** PXE-DSP APP AV1.08 is absent → continuous-phase support and DSP interpretation of r31/r34/r35 remain `UNKNOWN`/`PENDING/BLOCKED`. DCP680 device-side STM32/DSP firmware is also absent, so `DCP-DEVICE-DSP-SERIALIZATION` remains `UNKNOWN`.
- **Static-consumer limits:** zero fixed-address MCU references do not exclude alias-only/indexed pointer reads; only static evidence bounds this risk.
- **Write-side side effects:** A1 group 4 accepts out-of-range block 10 and record `0x24`; future validation tooling must enforce blocks `0..9`, intended records, fresh full-block readback, per-write operator approval, explicit restoration and no auto-retry/rollback. Any future writes still require operator approval and hardware-free preparation remains the current state.
- **PP-CAND-01 remains `HYPOTHESIS`:** the only observed `r31[1]` values in pinned dumps are `0x00`; no `0x01` state has been observed on hardware, and ZAC MCU does not interpret the byte.
- **EEPROM persistence timing:** asynchronous flush means immediate RAM readback is not proof of nonvolatile persistence; restoration must be verified by complete block equality and later persistence checks only when hardware work is authorized.

## 8. Final verdict

**CHANGES REQUIRED** due to D1–D3 in Track B (incorrect A1 group-4 gate/range, incorrect USART2 framing header, and mislabeled `L-ZAC-23` citation). The underlying polarity/phase Track A evidence, DCP680 limiter host evidence, ZAC raw storage/serialization conclusions, Track C signals/plan/checklist/SDK proposal, and offline test results otherwise support PASS at the stated static/hypothesis/unknown confidence levels. After those Track B corrections are made and the verifiers/tests are re-run cleanly, the task should be ready for PASS on re-review; no hardware execution is required for that re-review.

## Re-review addendum — 2026-12-25 20:54 +0700

- **Re-review commit:** `a647607` (fix commit on top of prior review commit `8772128`)
- **Re-review verdict:** **PASS**

### Verification of required changes

- **D1 fixed:** `limiter-analysis.md` §2.2 now states the A1 group-4 block gate `<= 0x0A` (`0..10`; block 10 is outside the Bank04 `0..9` geometry) and record gate `<= 0x24` (`0..0x24`); record `0x24` is stored and EEPROM-persisted but its serializer send is skipped; r34/r35 (`0x22`/`0x23`) are accepted and serialized. Table rank 14 and `limiter-candidates.csv` rank 14 match this wording. Independently rechecked `verified-run/evidence/decompiled/0800a1a0.c` (lines 144–219) and the pinned listing (citation line N is the N-th data row after the header, so file line = N+1): `0800a368 cmp r6,#0xa` / `0800a36a bhi`, `0800a36e cmp r7,#0x24` / `0800a370 bhi`, raw store at `0800a402..0800a410`, EEPROM copy at `0800a382..0800a398`, and `0800a412 cmp r7,#0x24` / `0800a414 beq 0x0800a3a2` skipping the serializer block for record `0x24` (`if (param_4 != 0x24)` in decompilation).
- **D2 fixed:** `limiter-analysis.md` §2.2 now describes the DSP-bound USART2 frame as `5A 5A 5A EE 51 01 03 <group> <block> <record> <flag> 08 <8 payload bytes> <block> <record> <xor> AA`, explicitly distinguishing it from host/USART1 request framing `55 55 55 DD ... A5`. Semantically checked `verified-run/evidence/decompiled/080098ec.c` (pinned sha256 `3584d07a…bc5d`): lines 14–20 emit `0x5a,0x5a,0x5a,0xee,0x51,1,3`; lines 21–23 emit group/block/record; line 25 flag; line 26 length `8`; lines 30–46 emit 8 payload bytes; lines 47–50 emit block/record/xor/`0xaa`.
- **D3 fixed:** `limiter-citations.csv` now defines `L-ZAC-23` at listing line 12733 / addr `0800a368` (`cmp r6,#0xa`), with added `L-ZAC-26` (line 12735 / addr `0800a36e`, `cmp r7,#0x24`), `L-ZAC-27` (line 12800 / addr `0800a412`, `cmp r7,#0x24`), and `L-ZAC-28..35` (decompiled `080098ec.c` lines 14–20 and 50). Each of those line/address pairs was independently checked against the pinned listing/decompiled file. No remaining `0800a1f4` group-4 claim exists in deliverables (the only remaining occurrence is this report's historical §5.3 description). No remaining DSP-bound `55 55 55 DD` framing claim exists; remaining occurrences in `limiter-analysis.md` explicitly label it host/USART1 framing.
- **§5.4 clean-ups verified:** Track A `polarity-phase-analysis.md` caveat now describes the same-path bounds and the requirement to restrict writes to blocks `0..9` and intended records with no out-of-range fuzzing; `hardware-validation-plan.md` now names base `4cfeb4b` and uses “schema-corresponding candidate” wording; `plot_limiter_transfer.py` `estimate_threshold` sets `gain_reduction_db` for every row before selecting the first crossing; `test_limiter_verifier.py` expects 172 limiter citation checks.

### Commands re-run (exact results)

```text
$ python3 tools/verify_polarity_phase_citations.py --check
OK: 223 citation rows verified from pinned artifacts
OK: 11 candidate rows valid (schema + ranks + status)
OK: analysis doc citation/candidate reference & guard checks (polarity-phase-analysis.md)
EXIT:0

$ python3 tools/verify_limiter_citations.py --check
OK: 172 limiter citation checks + 36 candidate rows + 10 pinned artifacts + doc consistency verified
EXIT:0

$ python3 -m unittest tests.test_polarity_phase_limiter tests.test_limiter_verifier -v
Ran 18 tests in 15.018s
OK
```

### Residual non-blocking notes

- The citation verifiers still prove line/instruction/byte presence and document wiring, not full semantic path correctness; the semantic spot-checks above are independent reviewer checks. `L-ZAC-27` cites the compare at `0800a412`; the skip-send branch itself is the immediately following `0800a414 beq 0x0800a3a2`, confirmed in the listing/decompilation but not a separate citation row.
- Candidate row 15's evidence list still includes `L-ZAC-23` (now the A1 group-4 block-gate citation); harmless, though not specific to the serializer path. Candidate row 14 has the corrected group-4 citations.
- Scope and prior residual risks are unchanged: static/offline only, no hardware/device/A1/EEPROM/flash/injection/preset access, PXE-DSP APP AV1.08 absent, no runtime evidence fabricated, and no `VERIFIED_RUNTIME` promotion. §7 items (no runtime validation, missing DSP firmware, static-only consumer absence, write-side out-of-range caveat, PP-CAND-01 `HYPOTHESIS`, EEPROM persistence timing) remain as stated.
- Only this review report was modified by the re-review; the fix commit changed only the seven Track A/B/C deliverable files listed in `git show --stat a647607`.
