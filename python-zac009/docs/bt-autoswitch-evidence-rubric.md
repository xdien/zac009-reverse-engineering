# BT Auto-Switch Static Investigation — Evidence Classification Rubric and Locus Exclusion Criteria

**Version:** 1.0 (final)
**Adopted for:** Agora motion `t_5f5e311a`, action item 2/6 — tenant `agora-zac009-bt-autoswitch`
**Owner:** code-reviewer (independent review gate)
**Applies to:** Catalogue A (`t_8a86d8ca`), Catalogue B (`t_e4fcc22d`), synthesis report
`python-zac009/docs/bt-autoswitch-analysis.md`, and the independent review.
**Method:** static-only. No hardware, USB, UART, HID, flashing, EEPROM write, reset,
preset change, or blind command fuzzing was performed for this rubric.

This document is normative. `MUST`, `MUST NOT`, `REQUIRED`, and `FORBIDDEN` are
acceptance criteria. The reviewer rejects (`request_changes`) any claim that does
not satisfy the contract for its label, and any locus conclusion that does not
satisfy §7.

---

## 0. Scope and boundary

The rubric classifies **mechanism claims** about the ZAC-009 / MLPH-EV1.03 image and
its interfaces. Exactly three mechanism labels exist:

| Label | Use |
|---|---|
| `VERIFIED_STATIC` | The cited bytes/instructions/control edge are exactly present in the pinned static evidence and prove exactly the stated mechanical fact. |
| `INFERRED` | An interpretation built from ≥2 verified static sites, with a stated assumption and a concrete falsifier. |
| `UNKNOWN` | The bytes/behaviour are absent from the pinned evidence set; it MUST NOT be named as a mechanism. |

`BENCH_REPORTED` is **not** a mechanism label. It is the input phenomenon only:
the owner's bench report (BT connect alone does not interrupt RCA; BT playback
overrides RCA at zero volume; pause restores RCA after ~15–30 s; resume overrides
again immediately; BT stays connected). It is the *target to explain*, never
evidence for a firmware mechanism. A report that uses `BENCH_REPORTED` as proof of
a code path fails review.

`VERIFIED_STATIC` about peer-app code (DCP680) is allowed **only** with
`scope = DCP680_HOST_APP`; it is never `VERIFIED_STATIC` evidence of DSP runtime,
ATS2825 firmware, or ZAC MCU behaviour.

**Two axes are never interchangeable:** output routing (r33 matrix, Bank 04
per-output records) and input-source selection/arbitration (G0[0]/mode path,
USART2 `09/r*`, external module). A claim that infers source selection from r33 is
rejected regardless of label.

---

## 1. Pinned evidence base (single source of truth)

All `VERIFIED_STATIC` claims MUST resolve against these files only.

| Artifact | sha256 | Scope / note |
|---|---|---|
| `verified-run/input/flash_64k.bin` | `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386` | 65,536 B, base VA `0x08000000`. The STM32 image only. Contains no ATS2825 firmware and no DSP runtime firmware. |
| `verified-run/evidence/listing.tsv` | `1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819` | 15,706 lines including header (`address`, `function`, `instruction`, `references`). Authoritative disassembly. |
| `verified-run/evidence/ghidra_functions.csv` | `3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297` | Function metadata; not a substitute for listing rows. |
| `verified-run/evidence/decompiled/*.c` | directory manifest `2b7c9395514b985e01d9f550d3324cb68cac7220f2afa76b8affe7a7d0845118` (341 files; manifest = sha256 over sorted `sha256sum` output) | Ghidra pseudo-C matching the pinned listing run. |
| Peer-app artifacts (DCP680 host PE32 decompilation: `dcp680-*.md`, `dcp_*.txt`, `dcp_*.out`, `dcp_*.json`, `dcp680-mock/`) | scope-limited | Static facts **about the host configuration app**, `scope = DCP680_HOST_APP`. Not DSP runtime and not ATS2825. |

**Non-authoritative duplicates:** `report/evidence/listing.tsv` (`42e5ef86…`) and
`report/evidence2/listing.tsv` (`2f2f7b1a…`) differ from the pinned listing. They
MUST NOT be cited. Any claim copied from a legacy root document (`*.md`, `report/`)
MUST be re-derived against the pinned `verified-run/` artifacts before it receives
a `VERIFIED_STATIC` label.

**Absent artifacts (search and say so; do not invent):**

- no ATS2825 (or any BT-module) firmware, ROM, register map, or schematic;
- no DSP runtime firmware image, register map, or audio-path schematic (the
  DCP680 host app is not the DSP runtime);
- no logic-analyzer / UART / USART2 capture from a live unit;
- no live EEPROM or RAM dump from the unit under test.

Claims depending on these artifacts are `UNKNOWN` unless they satisfy the
`INFERRED` contract (§4) using only pinned evidence.

---

## 2. Label decision order (mandatory)

1. If the claim asserts that a byte sequence, instruction, pointer target, vector
   entry, or exhaustive xref result is present in the pinned evidence, test
   against §3. If all four required elements are present and scope matches →
   `VERIFIED_STATIC`. If any element is missing → do not label it `VERIFIED_STATIC`.
2. Otherwise, if the claim is an interpretation supported by ≥2 `VERIFIED_STATIC`
   sites and carries an explicit assumption and falsifier → `INFERRED`.
3. Otherwise → `UNKNOWN`.
4. Repeating a statement, citing the peer app as if it were the DSP, or citing a
   bench symptom as proof never upgrades a label. Missing required element
   downgrades the claim. Conflicting `VERIFIED_STATIC` sites MUST be reported as
   a contradiction, not resolved by prose.

---

## 3. `VERIFIED_STATIC` acceptance contract

Every `VERIFIED_STATIC` claim MUST carry **all five** of the following (four
evidence elements plus scope):

### V1 — Address / locator

- Instruction: virtual address (even instruction address; the Thumb bit is only
  in vector entries) + enclosing function + `listing.tsv` line number.
- Literal / pointer: VA of the pointer word (e.g. `0x08007a54`) + value.
- Byte run or string: flash file offset + VA (`base + offset`) + length.
- Vector entry: table base (`0x08000000` or `0x08005000`) + byte offset/index +
  IRQ/system-exception number + raw entry + handler VA.
- Closure / negative claim: the query over all rows of the pinned listing + the
  complete result set (or explicit empty set).
- Peer-app fact: file + symbol/VA + scope `DCP680_HOST_APP`.

### V2 — Listing/decompiled line, verbatim

Cite `verified-run/evidence/listing.tsv:<line>` with the verbatim `instruction`
and `references` cells, and/or `verified-run/evidence/decompiled/<file>.c:<line>`
with the verbatim source line. Whitespace normalization is allowed; paraphrase
or partial quote is not.

### V3 — Re-runnable command

The record MUST include an exact read-only command that runs from the repository
root and reproduces the cited bytes/line. The command must use a pinned path, be
deterministic, and contain no writes, network, or hardware access. Expected
output line/bytes and expected count MUST be stated.

Valid forms (examples):

```sh
grep -n '^08009cf6' verified-run/evidence/listing.tsv
grep -n '08009c82.*tst r0,#0x30' verified-run/evidence/listing.tsv
sed -n '13p' verified-run/evidence/decompiled/08009cd8.c
xxd -s 0x50d4 -l 12 verified-run/input/flash_64k.bin
python3 python-zac009/tools/verify_bt_rubric_anchors.py
```

A `grep -r` over the repository is acceptable only as a candidate search; the
`VERIFIED_STATIC` record still needs the exact pinned locator and result. An
`xref` closure command MUST report the total row count and list every matching
address (or state count 0 with the exact pattern and reference field scope).

### V4 — Resolved pointer

Every pointer, literal-pool word, base register, vector entry, or `DAT_` used by
the claim MUST be resolved: pointer word VA → little-endian u32 → target
VA/RAM address → semantic name if and only if separately evidenced. Vector
entries MUST be resolved via the governing table and index:
`handler = entry & ~1`. Unresolved `DAT_*`/`PTR_*` symbols make a claim
incomplete. If no pointer is involved, state `pointer_resolution: N/A (direct
instruction)`.

### V5 — Scope and semantic discipline

The sentence carrying `VERIFIED_STATIC` MUST state only what the cited
instruction/byte proves. Intended purpose, field names, "means", "selects", or
"arbitrates" go in a separate `INFERRED`/`UNKNOWN` sentence unless a consumer
path is itself cited. A `VERIFIED_STATIC` claim about the MCU MUST NOT be made
from peer-app bytes, and vice versa.

### Negative / closure claims

"Nothing else reads/writes X", "no consumer exists", "no path to Y exists", and
"no timer matches" are `VERIFIED_STATIC` **only** when:

- the exact search covers all 15,705 data rows of the pinned listing (refs field
  and instruction text), with the exact query and the full resulting address set;
- every alias is covered: full VA, pointer-derived base + offset, byte/u16/u32
  width forms, all handlers/callers; omitting an alias invalidates the closure;
- for control-flow absence, every entry point (vectors, callers, poll callers)
  is enumerated and checked;
- the claim reports the exhaustive set equality, not a sample ("grep returned 0"
  alone is insufficient).

If any of these are not met, the negative claim is `INFERRED` (with ≥2 verified
sites + assumption + falsifier) or `UNKNOWN`.

---

## 4. `INFERRED` acceptance contract

Every `INFERRED` claim MUST contain all of:

1. **≥2 distinct `VERIFIED_STATIC` sites** (different addresses/bytes; the same
   line quoted from listing and decompiled is one site; a pointer word and its
   target instruction are one chain unless they are two separate cited rows).
   At least one site MUST be a control-flow/data-flow edge or an exhaustive
   closure that supports the proposed link.
2. **Stated assumption(s):** exactly what is assumed and why it is plausible.
3. **Falsifier:** one concrete static or bench observation that would refute the
   claim, and how to obtain it (e.g. an xref query, a USART2 capture point, a
   logic-analyzer channel).
4. **Confidence:** `low` / `medium` / `high`, plus residual unknowns.

No `INFERRED` claim may contradict a `VERIFIED_STATIC` site. Locus hypotheses
MUST satisfy this contract and §7; a locus conclusion without a falsifier is
rejected.

---

## 5. `UNKNOWN` acceptance contract

`UNKNOWN` is for bytes/behaviour **absent from the pinned evidence set** (or
absent from the defined search scope). Every `UNKNOWN` entry MUST state:

- searched artifacts (pin/sha or explicit scope) and exact re-runnable query;
- observed result count/lines (e.g. zero matches, no artifact exists);
- what artifact or measurement would resolve it.

**Forbidden in `UNKNOWN`:** naming a mechanism ("the DSP auto-switches on RC
loss", "ATS2825 priority timer", "TIM2 15–30 s restore loop"), asserting a
locus as fact, or using `UNKNOWN` as support for a locus conclusion. Allowed
phrasing: "not established from pinned artifacts; candidate mechanism would
require <artifact>; falsifier: <observation>."

Crucially, absence from `flash_64k.bin` proves only `UNKNOWN` for external
devices; it is **not** an exclusion proof (§7.2). Likewise, an `UNKNOWN` cannot
be turned into an `INFERRED` without meeting §4.

---

## 6. Pointer, vector-table and duplicate-artifact resolution rules

### 6.1 Two vector tables and VTOR

The image contains two tables with different handlers:

- boot table at flash `0x08000000`, governing the bootloader;
- app table at flash `0x08005000`, governing the application after main relocates
  VTOR.

Verified VTOR sequence for the app:

- app SystemInit `FUN_08009508` writes `0x08000000` to SCB->VTOR (`0xE000ED08`)
  at `0x08009544`;
- app main `FUN_0800c1ec` sets `r1=0x5000`, `r0=0x08000000`, calls
  `FUN_08007a44` at `0x0800c1f4`; `FUN_08007a44` writes
  `(r1 & 0x1FFFFF80) | r0 = 0x08005000` at `0x08007a4c`, using literal
  `0x08007a54 → 0xE000ED08` and mask `0x08007a50 → 0x1FFFFF80`.

Rules:

- A handler claim MUST state table base + index and compute `handlers = entry & ~1`.
- App handler claims MUST resolve through `0x08005000` after application start;
  boot-table entries (`0x080000d4/d8/dc → 0x08002b2d/0x08002b59/0x0800013b`) are
  not app handlers. Never mix the tables.
- Vector entries carry the Thumb bit; instruction addresses are even.

App table anchors used by this investigation (entry index → handler):

| Index | Source | Entry (Thumb) | Handler |
|---:|---|---|---|
| 15 | SysTick | `0x08007ff1` | `0x08007ff0` |
| 22 | EXTI0 | `0x080061e1` | `0x080061e0` |
| 23 | EXTI1 | `0x0800628d` | `0x0800628c` |
| 24 | EXTI2 | `0x08006321` | `0x08006320` |
| 26 | EXTI4 | `0x0800638d` | `0x0800638c` |
| 39 | EXTI9_5 | `0x080063f9` | `0x080063f8` |
| 44 | TIM2 | `0x08009559` | `0x08009558` |
| 53 | USART1 | `0x08009c05` | `0x08009c04` |
| 54 | USART2 | `0x08009c31` | `0x08009c30` |
| 55 | USART3 | `0x08009cd9` | `0x08009cd8` |

### 6.2 Channel map of `FUN_08007d78`

The collector has exactly three call sites in the pinned listing, with three
channel tags:

| Call site | Context | Tag |
|---|---|---:|
| `0x080061b6` in `FUN_08006198` | USB EP1 OUT buffer bytes (64-byte feed) | 0 |
| `0x08009c24` in `FUN_08009c04` (USART1 IRQ) | USART1 RX byte | 2 |
| `0x08009cf8` in `FUN_08009cd8` (USART3 IRQ) | USART3 RX byte | 6 |

A catalogue that lists only USART1/USART3 callers, or omits tag 0, fails the
channel-map requirement. Each channel claim needs its own call-site citation.

### 6.3 Interface naming is not a verified fact

The role assignment `USART1 = panel`, `USART2 = DSP`, `USART3 = BT/ATS2825` is
not named in any pinned artifact. It is an `INFERRED` working label with a
falsifier (schematic / logic-analyzer capture / module pinout). In particular,
AT+ command traffic goes out **USART1** (see §8); therefore "BT is on USART3" and
"AT+ commands are ATS2825" cannot both be assumed without evidence.

---

## 7. Arbitration-locus exclusion criteria (binding)

### 7.1 Locus definitions and required disposition

"Arbitration locus" = the component whose **runtime logic decides** the source
override when BT playback starts and the source restore after ~15–30 s of BT
pause, while BT remains connected. Forwarding frames or exposing a status bit is
**transport**, not arbitration.

Candidates:

1. `STM32` — MCU firmware in `flash_64k.bin` (fully imaged).
2. `ATS2825 / external BT module` — external module; part identity is **not**
   established by pinned artifacts (`ATS2825` is a candidate designation only).
3. `DSP subsystem` — peer audio DSP; runtime firmware is **not** in the repo
   (DCP680 host app is not the DSP runtime).

The report MUST carry a locus disposition block with all three candidates:

- `RULED IN` — label + sites (a locus can be `RULED IN` as `VERIFIED_STATIC`
  only for STM32 where code bytes exist; external loci can at best be `INFERRED`);
- `EXCLUDED` — only with exclusion evidence satisfying §7.2 and the specific
  criteria below;
- `NOT EXCLUDED / UNKNOWN` — when evidence cannot exclude it.

A locus conclusion without all three dispositions is rejected. "Excluded" MUST
name the excluded mechanism precisely, not the whole device in general.

### 7.2 Common exclusion-evidence standard

To write "X is excluded as the arbitration locus", the report MUST supply:

- **E1 Mechanism definition:** the input edge, decision, and output edge X would
  require (or, for an internal-only locus, the externally observable effect of
  its internal decision).
- **E2 Surface enumeration:** every candidate input edge and output edge from
  pinned artifacts, with exact queries and counts.
- **E3 Closure or contrary proof:** either (a) an exhaustive closure showing no
  path from any candidate playback input to any source-actuation output, with all
  aliases and entry points covered, or (b) positive evidence that another locus
  performs the decision.
- **E4 Residual statement:** what remains not excluded (missing artifact,
  internal/analog behaviour, unmeasured hardware).

If E1–E4 cannot be met, the disposition MUST be `NOT EXCLUDED / UNKNOWN`, not
`EXCLUDED`. For an external device with no firmware artifact, **internal-only
behaviour cannot be excluded statically**; only specific MCU-visible control-path
or attributed-mechanism claims can be excluded.

### 7.3 STM32 exclusion criteria (specific)

`STM32` may be marked `EXCLUDED` as the autonomous arbitration locus only if
**all** of these hold:

- **S1 Output-surface closure.** Every path that can change input-source
  selection is enumerated from the pinned listing: at minimum G0/G1/G2 stores
  (`G0` RAM `0x200019d8`, EEPROM `0x390`), all callers of `FUN_0800a0c0`, all
  USART2 group-9 mode frames (`FUN_080098ec` with group 9, records 0/1/2), PB9
  mode output writes, and every other USART1/USART2/USART3/GPIO or AT-command
  path that could command a source or priority change. The set is produced by
  xref/control-flow closure, not sampling. (Output routing r33 is a different
  axis and does not count as source actuation.)
- **S2 Input-surface closure.** Every BT-playback-relevant input available to the
  MCU is enumerated and traced to whether it reaches any S1 actuation:
  USART3 IRQ `app_vector_55` `0x08009cd8 → FUN_08009e5c → FUN_08007d78(tag 6)`
  and any consumer of channel 6; USART1 IRQ tag 2 and USB EP1 tag 0; EXTI
  handlers at entries 22/23/24/26/39; GPIOB IDR poll paths (include
  `0x08006a28`, `0x08006aa4`, `0x08006b08` and all callers); TIM2 ISR
  `0x08009558`; SysTick `0x08007ff0`; RAM tick-delta loops; AT+ workflow
  (`FUN_080087fc → FUN_08007f20 → FUN_08009a24`, USART1).
- **S3 No playback→source edge.** No path from a BT-playback-specific input
  (automatic, without USB/panel/local-key/PB8 user action) reaches an S1
  actuation, and no timer/tick-delta branch triggered by that input produces a
  source change in the 15–30 s window. User-initiated flows must be separated
  explicitly from the automatic observation.
- **S4 Citations.** The closure cites concrete addresses/listing lines and
  reproducible commands/counts for each surface; the channel map includes all
  three call sites (tags 0/2/6), and AT+ strings are treated as candidate
  actuation, not omitted.
- **S5 Wording.** An exclusion statement is scoped: "no autonomous
  BT-playback→source-change path exists in the MLPH-EV1.03 STM32 image." It MUST
  NOT claim "STM32 is not involved" (the MCU may still transport/relay frames).

If S1–S4 fail, STM32 remains `NOT EXCLUDED / UNKNOWN`. If a playback→source path
exists, STM32 MUST be `RULED IN` (at least `INFERRED`, or `VERIFIED_STATIC` if
the complete path and its trigger are cited).

### 7.4 ATS2825 / external BT module exclusion criteria (specific)

- **A1 Identity guard.** No pinned artifact names `ATS2825` or a module part
  number. Any module identity is `UNKNOWN`/`INFERRED` with a falsifier (board
  photo/schematic/part marking capture). "ATS2825 firmware does X" is FORBIDDEN
  as `VERIFIED_STATIC` and is `UNKNOWN` unless a module firmware artifact is
  supplied. Interface roles (USART3 = BT) remain `INFERRED` (§6.3).
- **A2 Digital control-path exclusion.** The module may be marked `EXCLUDED` as
  a locus that acts through the MCU/DSP digital interface only if: (i) every
  outbound control path to the module is enumerated, including the AT+ workflow
  on USART1 (`FUN_080087fc → FUN_08007f20 → FUN_08009a24`, base `0x40013800`) and
  any USART3 transmit writes (`USART3` base `0x40004800`), and no outbound
  command selects source or changes BT priority; and (ii) every inbound module
  path is enumerated and channel-6 frames (`FUN_08007d78` tag 6) have no consumer
  that reaches an S1 source actuation. If proven, state the exclusion only as
  "no MCU/DSP digital command path by which the external module can select the
  source."
- **A3 Residual.** Internal or analog arbitration (e.g. the module gating BT
  audio or asserting a sideband outside listed paths) is NOT excluded by static
  MCU evidence; it stays `NOT EXCLUDED / UNKNOWN` pending schematic/capture.
  The report MUST carry that residual; claiming "ATS2825 excluded" without it is
  rejected.
- **A4 No false absences.** Do not justify exclusion with "the MCU has no
  Bluetooth stack/strings." AT+ strings do exist in the image and are sent on
  USART1 (§8); the correct statement is that their target/identity is unproven,
  not that they are absent. Do not assert `USART3` has no RX path — it does
  (`app_vector_55`, tag 6).
- **A5 Ruling in.** If the external module is the preferred hypothesis, it MUST
  be `INFERRED` (≥2 verified sites: e.g. USART3 RX path + channel-6 collector
  path/forwarding edge) with a stated assumption (module emits playback/pause
  status on that interface; it decides priority) and a falsifier (PB10/PB11
  logic capture during playback start/pause showing no relevant frame or no
  change at the module output). It can never be `VERIFIED_STATIC`.

### 7.5 DSP subsystem exclusion criteria (specific)

- **D1 Peer app is not the DSP runtime.** DCP680 PE32/host decompilation
  establishes host-app protocol/consumers only (`scope = DCP680_HOST_APP`). It
  cannot be cited as evidence of DSP runtime arbitration; "DSP firmware does X"
  without a DSP runtime artifact is `UNKNOWN`.
- **D2 MCU-visible command-path exclusion.** Enumerate all MCU→DSP traffic
  (USART2 base `0x40004400`, serializer `FUN_080098ec` groups 4 and 9, any
  source-change-linked frames) and all DSP→MCU paths (USART2 IRQ `0x08009c30`:
  `payload[14]` `0x200007f8` stored to `0x20000802`; `payload[15]` `0x200007f9`
  stored to `0x20000803` and drives G0[2] bit1; `payload[16]` `0x200007fa`
  stored to `0x20000804`, must be `0x5A` to set peer-ready `0x200001bf`/
  `0x200001c0`). If exhaustive closure shows
  no MCU→DSP command tied to BT playback/pause (only user mode writes/restore)
  and no DSP→MCU message triggers an S1 source actuation, then the DSP's
  *MCU-commanded* source-selection path is `EXCLUDED` with the same evidence
  standard as §7.2. State it exactly as "no MCU-visible command path".
- **D3 Residual / stage 2 exclusion.** Internal DSP arbitration on BT audio or
  another sideband cannot be excluded from the MCU image alone. To mark the DSP
  subsystem `EXCLUDED` outright requires either a DSP runtime firmware artifact
  with exhaustive closure or bench/logic-analyzer evidence. Without one, the
  disposition is `NOT EXCLUDED / UNKNOWN`; claiming "DSP excluded" from
  `flash_64k.bin` alone is rejected.
- **D4 Ruling in.** If the DSP is the preferred hypothesis, it MUST be
  `INFERRED` (≥2 verified sites, e.g. MCU forwards BT-independent mode state in
  USART2 `09/r0` and MCU has no BT-playback→source path), with assumption (DSP
  firmware receives BT audio/status and performs priority arbitration) and
  falsifier (USART2 capture showing no DSP→MCU/DSP source reaction, DSP firmware
  dump lacking the logic, or bench test showing RCA remains gated when USART2 is
  isolated). It can never be `VERIFIED_STATIC` without DSP runtime bytes.

### 7.6 Decision matrix (summary)

| Locus | Can be `VERIFIED_STATIC` ruled in? | Statically excludable? | Exact exclusion test | Residual if excluded |
|---|---|---|---|---|
| STM32 MCU | Yes, if complete code path + trigger cited | Yes, only via §7.3 S1–S5 | exhaustive output closure + input closure + no playback→source path in 15–30 s | may still transport/relay |
| ATS2825 / external module | Never (no module bytes) | Only digital control path via §7.4 A2 | all outbound/inbound module paths enumerated; no source/priority command; no channel-6 consumer to S1 | internal/analog behaviour UNKNOWN |
| DSP subsystem | Never (no DSP runtime bytes) | Only MCU-visible command path via §7.5 D2; whole subsystem only with DSP artifact/bench | exhaustive USART2 TX/RX closure; no playback-triggered command/reaction | internal DSP arbitration UNKNOWN |

The final conclusion MUST name the selected locus with its label and confidence,
state the other two dispositions, and attach the exclusion/closure evidence. If
no locus can be selected on the evidence, the conclusion is `UNKNOWN` with the
ranked `INFERRED` hypotheses and their falsifiers; inventing a confident locus
is rejected.

---

## 8. Calibration anchors and known pitfalls

These are `VERIFIED_STATIC` anchors in the pinned base; `python3
python-zac009/tools/verify_bt_rubric_anchors.py` re-derives them and must print
`OK`.

| # | Fact (label) | Sites / citations |
|---|---|---|
| C1 | App vector entries vs boot table (VERIFIED_STATIC) | flash `0x50d4/d8/dc` → `0x08009c05/0x08009c31/0x08009cd9`; boot `0xd4/d8/dc` → `0x08002b2d/0x08002b59/0x0800013b`. |
| C2 | VTOR app sequence (VERIFIED_STATIC) | `FUN_08009508` writes `0x08000000` at `0x08009544`; main `0x0800c1ec` sets `r1=0x5000`, `r0=0x08000000`, calls `0x08007a44` at `0x0800c1f4`; write at `0x08007a4c` yields `0x08005000`; literals `0x08007a54=0xE000ED08`, `0x08007a50=0x1FFFFF80`. |
| C3 | USART3 RX exists (VERIFIED_STATIC) | vector index 55 → `0x08009cd9` (code `0x08009cd8`); `0x08009cf6` `movs r1,#0x6`; `0x08009cf8` `b.w 0x08007d78`; `verified-run/evidence/decompiled/08009cd8.c:13` `FUN_08007d78(uVar2,6);`. |
| C4 | Collector callers/tags (VERIFIED_STATIC) | exactly three call sites: `0x080061b6` (`FUN_08006198`, USB EP1, tag 0), `0x08009c24` (`FUN_08009c04`, USART1, tag 2), `0x08009cf8` (`FUN_08009cd8`, USART3, tag 6). |
| C5 | G0[2] bit1 peer status path (VERIFIED_STATIC) | `0x08009c82` `tst r0,#0x30`; `0x08009c8c` `orr r1,r1,#0x2`; `0x08009c90` `strb r1,[r0,#0x2]` refs `200019da:WRITE`; clear path `0x08009c96` / `0x08009c9a`. This is the USART2 peer-frame status path, not a BT-playback flag. |
| C6 | AT+ strings exist and leave on USART1 (VERIFIED_STATIC for strings/path; module identity UNKNOWN) | flash strings: `0x08008978` `AT+RELD\n`, `0x08008990` `AT+FASSID\n`, `0x0800899c` `AT+ENTM\n`, `0x080089c0` `AT+FTCPTO=300\n`, `0x080089d0` `AT+FMAXSK=1\n`; `decompiled/080087fc.c:37,44,46,48,56,58,62`; `0x08007f40` `bl 0x08009a24`; `0x08009a26` loads literal `0x08009a48`; literal resolves to `0x40013800` (USART1), whereas `0x08009a6c` resolves to `0x40004400` (USART2) in the adjacent `FUN_08009a4c`. |
| C7 | Peer app is host configuration software (VERIFIED_STATIC, `scope = DCP680_HOST_APP`) | DCP680 PE32 MFC host app (COM/USB HID), `dcp680-focus-report.md` and `dcp_*.txt` — not the DSP runtime audio firmware. |
| C8 | EXTI/vector entries (VERIFIED_STATIC vector map; runtime config of EXTI `IMR/RTSR/FTSR` and NVIC enable must be checked before claiming poll vs IRQ) | app table entries 22/23/24/26/39 above; absence of EXTI `IMR/RTSR` writes is an `INFERRED` poll-loop suggestion, not proof unless the register-write closure is exhaustive. |

**Pitfalls that MUST be flagged in review:**

- "USART3 has no RX" — false (C3).
- "MCU has no Bluetooth/AT command strings" — false (C6); the honest statement
  is that target/module identity and role are unproven.
- "G0[0]=0x02 means Bluetooth source selected" — correlation only
  (`BENCH_REPORTED` + mode byte); name unknown until controlled test.
- "r33 routing matrix selects the input source" — false axis split (§0).
- "DCP680 app proves the DSP arbitrates" — scope error (C7).
- "Boot vector entry is the app USART handler" — false (C1, two tables).
- "Absent from flash means ATS2825/DSP does not do it" — invalid inference
  (§7.2, §5); `UNKNOWN` ≠ exclusion.

---

## 9. Evidence-record format

Markdown catalogue rows MUST carry these fields (or a JSONL record with the same
names):

```
id | label | claim | scope | address | listing_ref | decompiled_ref |
grep_command | pointer_resolution | supports | assumption | falsifier |
confidence | search_scope | unknown_note
```

- `VERIFIED_STATIC`: `id, label, claim, scope, address, listing_ref,
  decompiled_ref, grep_command, pointer_resolution, supports`.
- `INFERRED`: plus `assumption`, `falsifier`, `confidence`, and the ≥2
  `VERIFIED_STATIC` site ids.
- `UNKNOWN`: plus `search_scope`, `grep_command`, result count, and
  `unknown_note` (never a mechanism name).
- `BENCH_REPORTED`: used only in the phenomenon section; never a mechanism row.

---

## 10. Reviewer gate (rejection conditions)

Request changes if any of the following occurs:

1. `VERIFIED_STATIC` missing any of V1–V5 (address, verbatim line, re-runnable
   command, resolved pointer/vector, scope); or citing `report/evidence*`.
2. Mechanism claim labeled `VERIFIED_STATIC` from inference, peer app, bench
   symptom, or missing bytes.
3. `UNKNOWN` named as a mechanism or used as locus evidence; "absent from flash"
   treated as exclusion of an external device.
4. Any locus disposition missing STM32/ATS2825/DSP; any `EXCLUDED` without
   E1–E4 + the specific S/A/D criteria; "DSP excluded" from MCU image alone.
5. USART3 RX path (C3), collector channel map including tag 0 (C4), G0[2] peer
   path (C5), AT+ USART1 path (C6), or two-table/VTOR resolution (C1–C2) omitted
   or misstated.
6. Output routing (r33) conflated with input-source arbitration.
7. Negative/closure claim without exhaustive alias/query coverage and reported
   result set.
8. No ranked hypotheses/falsifiers, or a confident locus conclusion without
   label + confidence + exclusion evidence.

---

## 11. Self-check

```sh
python3 python-zac009/tools/verify_bt_rubric_anchors.py
```

Expected: `OK: ... anchors verified` with the pinned sha256 values. This script
re-derives the calibration anchors C1–C6/C8 from `flash_64k.bin`, `listing.tsv`,
and `verified-run/evidence/decompiled/`; it performs no writes and no hardware
access.
