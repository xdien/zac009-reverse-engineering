# ZAC-009 Time Alignment Phase-1 — independent final review

- **Current verdict (after re-review, §7): PASS** — F1 and F2 fixed in
  `7f7f36c` and independently re-verified; the original CHANGES REQUIRED
  record (§1–§6) is retained below as history.
- **Task:** `t_c34fb0d0` (original review) and `t_3d9720d3` (re-review)
  (tenant `agora-zac009-time-alignment`).
- **Reviewer role:** `code-reviewer` (independent).
- **Reviewed tree:** `python-zac009` repository at `HEAD`
  `2765e2e4db4bd9ca9841fa773522b3439623c6e3` (`2765e2e`, after the Track B
  rework commits `e36fb9e` and `c23f350`), read on `2026-12-25T16:55:58+07:00`.
- **Authority read:** `/home/xdien/workspaces/zac009-time-alignment-task.md` and
  `python-zac009/docs/time-alignment-citation-contract.md` (commit `5c16c0e`).
- **Scope:** strictly static review. No hardware, USB/HID, UART, EEPROM, GPIO,
  firmware flashing, preset modification, A1 command or fuzzing was performed
  and none was available to be performed. The only file written/committed by
  this review is this report.

## 1. Verdict (original review — retained as history; superseded by §7 PASS)

**CHANGES REQUIRED (at commit `2765e2e`) — approval was not granted.**

The static evidence and citation tools are substantively sound and every
substantive candidate claim re-derived correctly from the pinned binary and
MCU evidence. One checklist defect remains in the candidate matrix:
`python-zac009/docs/time-alignment-candidates.csv` does **not** carry a
per-candidate `falsifier` field (and has no explicit `status` column; its
`disposition` column is a status-like field), while the review requirements
require every candidate to have addresses, citations, status, rank and
falsifier. Its `confidence` cells are also composite phrases rather than one
exact value from the required `VERIFIED_STATIC` / `HYPOTHESIS` / `UNKNOWN`
vocabulary. Concrete required fixes are in §5.

Static conclusions in this tree remain static evidence only: they are **not**
runtime confirmation, and **no field is promoted to confirmed Time
Alignment**.

## 2. Commands run and exact key results

All commands were run from
`/home/xdien/workspaces/zac009-core-sdk/python-zac009` unless stated otherwise.

| Command | Exact result |
|---|---|
| `git status --short` (repo root) | `?? AGENTS.md` only (pre-existing untracked; no tracked changes) |
| `git diff --name-only 5c16c0e..HEAD` | 12 expected paths only: the six synthesis/support docs, two track evidence docs, two per-track citation CSVs, the shared verifier and its test file |
| `python3 tools/verify_time_alignment_citations.py --check` | `OK: 471 citations verified` (exit 0) |
| `python3 tools/verify_time_alignment_citations.py` (default) | `OK: 471 citations verified` (exit 0) |
| `python3 tools/verify_time_alignment_citations.py --check-doc` | `OK --check-doc` then `OK: 471 citations verified` (exit 0) |
| `python3 tools/verify_time_alignment_citations.py --audit-tracks A,B` | `TRACK A: OK: 167 citations verified`, `TRACK B: OK: 304 citations verified`, `OK: 471 citations verified` (exit 0) |
| `python3 tools/verify_time_alignment_citations.py --audit-tracks all` | `TRACK A: OK: 167 citations verified`, `TRACK B: OK: 304 citations verified`, `TRACK C: OK: 0 citations verified`, `OK: 471 citations verified` (exit 0) |
| `python3 tools/verify_time_alignment_citations.py --emit` | `wrote python-zac009/docs/time-alignment-citations.csv (471 rows)`; file bytes unchanged and `git status` still showed only untracked `AGENTS.md` |
| `python3 -m unittest discover -s tests -p 'test_time_alignment_verifier.py' -v` | `Ran 29 tests in 7.195s` — `OK` |
| `python3 -m unittest discover tests` | `Ran 215 tests in 15.931s` — `OK (skipped=2)`; reference-index check printed `OK --check: 7 generated outputs match on-disk bytes` |
| `python3 -m py_compile tools/verify_time_alignment_citations.py tests/test_time_alignment_verifier.py` | passed (`compile ok`) |

The two suite skips are existing environment skips: `pinned workspace flash
not distributed with package` (`test_inspector`) and `optional original
firmware is not distributed with library` (`test_zac009`).

The synthesis citation CSV contains 471 rows: Track A 167, Track B 304,
synthesis-only Track C 0. All 471 labels are `VERIFIED_STATIC`; kinds are
`sha` 28, `pe` 142, `str` 10, `lit` 24, `instr` 175, `bytes` 78, `absent_refs`
7, `strings_absent` 2, `xref` 1, `decomp` 4.

## 3. Independent verification against original artifacts

These checks were recomputed directly from the raw files, not by trusting the
verifier or prose.

### 3.1 Pins and PE structure

- `/home/xdien/zac-chs-re-ghidra/DCP680.exe`: 39,510,065 bytes, sha256
  `b5aead0e6ddb2e84e63ea9a4abeeaa9a2862ca1dd1bb285b364b3313efa92f29`.
- `/home/xdien/zac-chs-re-ghidra/out/full_disasm.txt`: 59,391,747 bytes,
  1,333,073 lines, sha256
  `80da44cbe110b1d0a0d7fe37c2e9fdc5ffda23e9727e1d421bc2946c3235ac2b`.
- `verified-run/evidence/listing.tsv`: sha256
  `1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819`.
- `verified-run/input/flash_64k.bin`: 65,536 bytes, sha256
  `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386`.
- `verified-run/evidence/ghidra_functions.csv`: sha256
  `3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297`.
- PE header re-parsed: magic `0x10b`, ImageBase `0x400000`, 6 sections;
  `.text` at VA `0x1000` is executable, `.rdata` at VA `0x3bc000` is not.
- Canonical vectors re-derived independently:
  - VA `0x4b1740`, 7 bytes `668b80681e0000`, matches disasm line
    `4b1740: 66 8b 80 68 1e 00 00   mov ax,WORD PTR [eax+0x1e68]`.
  - VA `0x7be310`, 8 data bytes `0000000000002440` = IEEE-754 double `10.0`
    in non-executable `.rdata`.

### 3.2 Candidate claims re-derived from listing/binary

- **CAND-01 (`r31+2..3`, `B+0xFA`):** independent scan of the 15,705-row
  `listing.tsv` found **8** rows referencing effective addresses for `B+0xFA`
  across the 10 live blocks: lines 13469 (`0800ab7a ldrh.w r3,[r2,#0xfa]`),
  13474 (`0800ab88 strh.w r3,[r2,#0xfa]`), 13540 (`0800ac2e`), 13555
  (`0800ac86`), 13649 (`0800adac`), plus block 4/5 refs at lines 13882
  (`0800b04a ldrh.w r0,[r0,#0x59a]`, effective `0x20001340`), 14114
  (`0800b342`, effective `0x20001340`) and 14115 (`0800b346`, effective
  `0x20001468`). This matches `B-063` exactly (`20000ea0|...|20001908` count
  8). The clamp immediate `0x258` (600) is at `0800ab80`; the UART1 readback
  division by `0xA` is at `0800adaa`-`0800adb0`; direct-set computes
  `byte*5` then `*2` at `0800ac7a`-`0800ac86`. The claim is verified static
  for the MCU path; physical unit remains unknown.
- **CAND-02 (`r31[4:6]`, `+0xFC..+0xFE`):** independent scan found **0** refs
  at `B+0xFC..B+0xFE` or aliases; `B-064` regex count is **0**. Verified.
- **CAND-03..CAND-06 (`r32..r35`, `+0x100..+0x11F`):** independent scan found
  **0** refs for each of `+0x100..+0x107`, `+0x108..+0x10F`,
  `+0x110..+0x117`, `+0x118..+0x11F`; `B-066`-`B-069` each count 0. Verified.
- **CAND-07 (Bank03 mirror):** live base `0x20000806`; A2 stride computation
  at `08008082`-`0800808c` (`add.w r0,r4,r4,lsl #3` then
  `add.w r7,r1,r0,lsl #5`) yields `block*9*32 = block*0x120`, matching
  `B-122`/`B-123`; A1 has the same `0x120` geometry (`B-137`, `B-138`,
  `B-164`). A1 group3 block bound is `cmp r6,#5` (`B-134`, line 12594),
  `G0[0]` compare is `B-140`/`B-141`, and the group3 serializer call is
  `B-142`. The serializer starts at `080098ec`; `cmp r4,#3` / `beq
  0x080099ec` (`08009904`-`08009906`) returns at `080099ec` (`pop.w
  {r4,...,pc}`) before any USART2 byte write. Bank03 dirty mask is `1 <<
  block` (`0800a2be mov.w r8,#1`, `0800a2c2 lsl.w r8,r8,r6`, `0800a31a orr`,
  `0800a31e strh`; `B-270`, `B-144`, `B-271`, `B-145`). Verified static for
  the no-op send path and `0x120` stride; Bank03 semantics remain `UNKNOWN`
  and are **not** assumed Time Alignment.
- **CAND-08 (whole-image string absence):** independent raw-byte
  case-insensitive search of `flash_64k.bin` gave **0** hits for
  `delay|phase|distance|compressor|limiter|threshold|attack|release|ratio|time`
  (`B-079`) and **0** hits for `cm|ms|db` (`B-080`). Additional reviewer probe
  for `mm`, `sec`, `sample(s)`, `inch`, `khz` also returned 0 meaningful hits
  (incidental `us`/`hz` byte matches were not unit strings). Verified static
  for absence.

### 3.3 Synthesis/report checks

- `time-alignment-analysis.md` contains ranked hypotheses `### H1`, `### H2`,
  `### H3` with `Rank`, `Rationale`, `Falsifier`, `Confidence`, hex addresses
  and `[B-...]`/`[A-...]` citations; H1 confidence is
  `HYPOTHESIS (instructions VERIFIED_STATIC; physical unit UNKNOWN)`, H2
  `HYPOTHESIS`, H3 `UNKNOWN`. H1–H3 claims match the independently re-derived
  facts above.
- Synthesis report explicitly states no field is labelled confirmed Time
  Alignment and no runtime confirmation exists; source/pin names are stated
  provisional/unverified; PXE-DSP APP AV1.08 is explicitly absent and marked
  `PENDING/BLOCKED`; `PENDING ITEMS` and append-only `ERRATA` sections are
  present; static/no-hardware scope and `NOT EXECUTED` are stated.
- `time-alignment-hardware-validation-plan.md` is marked `NOT EXECUTED —
  PENDING OPERATOR APPROVAL` and includes: dual-channel oscilloscope scope,
  explicitly only one probe currently available, two RCA line-level outputs,
  repeatable pulse/burst source, suggested `0 ms`, `1 ms`, `2 ms`, `5 ms`
  and restore-original steps, relative-delay measurement from reference to
  modified channel, backup/readback/restore and stop conditions.
- `time-alignment-sdk-proposal.md` defaults unverified fields to read-only,
  carries `confidence` and `validation_boundary: "static_only; hardware NOT
  EXECUTED"`, keeps Bank03 `UNKNOWN`, and explicitly excludes PXE-DSP AV1.08
  (`PENDING/BLOCKED`).
- Task constraints: `git diff --name-only 5c16c0e..HEAD` shows only the 12
  expected Phase-1 docs/tools/tests paths; no `verified-run/*`, preset,
  `protocol-reference.md`, `parameter-map*`, `reference-index*` or existing
  verifier files were modified. The new verifier imports stdlib only
  (`argparse,csv,glob,hashlib,io,re,struct,sys,pathlib`) and only writes the
  synthesis CSV in `--emit` (and refuses to overwrite differing bytes). No
  hardware, A1, EEPROM, flashing, UART, GPIO, preset-change or fuzzing action
  exists in the deliverables.

## 4. Findings

### F1 (blocking) — candidate CSV is missing per-candidate falsifier and normalized status/confidence fields

`python-zac009/docs/time-alignment-candidates.csv` is now a real CSV (8 data
rows, header + 8 columns, all cells non-empty, parsed by `csv.DictReader`),
with valid evidence IDs that all resolve in the synthesis CSV, ranks 1–8, and
addresses/offsets for every row. However its header is:

```text
candidate_id,rank,field,address_space,offset,disposition,confidence,evidence
```

- There is **no `falsifier` field** in any candidate row. The ranked
  hypotheses `H1`–`H3` in `time-alignment-analysis.md` each carry a
  report-level `Falsifier`, but the review requirement applies to every
  candidate, and `CAND-01`..`CAND-08` do not individually carry one; `CAND-07`
  and `CAND-08` have no direct hypothesis falsifier mapping by row.
- There is no column literally named `status`; `disposition` is the only
  status-like field. (If `disposition` is intended as status, it should be
  documented or renamed/add an explicit `status`.)
- `confidence` cells are composite phrases, not one exact vocabulary token per
  row: `HYPOTHESIS (instructions VERIFIED_STATIC)` (CAND-01), `VERIFIED_STATIC
  for absence; meaning UNKNOWN` (CAND-02..CAND-06), `UNKNOWN` (CAND-07),
  `VERIFIED_STATIC for absence` (CAND-08). The three words appear, but the
  required confidence vocabulary is not machine-normalized per row.

The verifier and `--check-doc` do not validate the candidates CSV at all, so
this gap is not caught by the 471-row citation checks.

### F2 (non-blocking observation) — under-cited no-op serializer sentence in H3

`time-alignment-analysis.md` H3 states the Bank03 serializer path is a no-op /
empty return and cites `[B-134] [B-140] [B-142]` in that sentence, while the
actual serializer early-return evidence is `B-012`-`B-015` (Track B evidence
cites those correctly). The statement is true and covered by the Track B
evidence; this is a citation-locality note only, not a false claim.

## 5. Concrete required fixes (for CHANGES REQUIRED)

1. Update `python-zac009/docs/time-alignment-candidates.csv` so every
   `CAND-*` row carries, explicitly:
   - addresses (`address_space` + `offset`),
   - citation IDs (`evidence`),
   - an explicit status field (`status`, or keep `disposition` only if the
     report explicitly equates it to status),
   - `rank`,
   - a non-empty, concrete `falsifier` column with an observation that would
     disprove the candidate claim (e.g. for `CAND-01`: a second
     fixed-displacement MCU consumer/formatter of `B+0xFA` across the live
     blocks, or runtime/DSP evidence contradicting the 0..600 raw/10 display
     path; for `CAND-02`: any fixed-displacement MCU reference to `B+0xFC..B+0xFE`
     across the 10 live blocks; similarly for `CAND-03`..`CAND-06` using their
     respective `+0x100..+0x11F` ranges; for `CAND-07`: any static proof that
     Bank03 group3 emits or transforms a field through USART2/A1; for
     `CAND-08`: any raw-byte hit for `delay|phase|distance|time` or unit
     strings `cm|ms|db` in `flash_64k.bin`).
   - Normalize `confidence` to exactly one of `VERIFIED_STATIC`,
     `HYPOTHESIS`, or `UNKNOWN` per row (move the instruction-absence /
     meaning nuance into `status`, `disposition`, or a separate notes field).
   Preserve valid CSV quoting; the verifier contract does not pin a candidate
   CSV schema, so adding columns is safe.
2. Re-run after that edit: `python3 tools/verify_time_alignment_citations.py
   --check`, `--check-doc`, `--audit-tracks A,B`, `--audit-tracks all`, and
   `python3 -m unittest discover tests`; commit locally only (no push). Do not
   alter existing verified conclusions or citation artifacts.
3. Keep the static-only limitation explicit: no hardware was used, static
   conclusions are not runtime confirmation, no field is promoted to confirmed
   Time Alignment, and the hardware plan remains `NOT EXECUTED — PENDING
   OPERATOR APPROVAL`.

## 6. Residual risks / PENDING ITEMS

- No runtime/hardware confirmation exists for any candidate; `r31+2..3`
  physical unit, `r31[4:6]` DSP meaning, `r32..r35` peer-DSP semantics and
  Bank03 `block == G0[0]` semantics remain UNKNOWN/HYPOTHESIS as recorded in
  the synthesis and Track B evidence.
- PXE-DSP APP AV1.08 is absent and remains `PENDING/BLOCKED`; no PXE analysis
  was invented or required for this closure.
- The hardware validation plan (dual-channel, one probe limitation, RCA,
  pulse/burst, 0/1/2/5 ms, restore, relative delay) is `NOT EXECUTED —
  PENDING OPERATOR APPROVAL`; it is not evidence that any run occurred.
- Until F1 is fixed, the candidate CSV cannot be relied on as a complete
  per-candidate hypothesis register; the synthesis report's H1–H3 falsifiers
  remain the only report-level falsifiers.

## 7. Re-review addendum (`t_3d9720d3`) — F1/F2 fixes verified, verdict PASS

- **Re-review task:** `t_3d9720d3` (tenant `agora-zac009-time-alignment`),
  independent `code-reviewer` pass; fix commits were independently approved
  in `t_3da55b31`.
- **Reviewed tree:** `python-zac009` repository at `HEAD`
  `7f7f36c99a00881e00d9142ed749dbbd92a9a4da` (`7f7f36c`), read on
  `2026-12-25T17:07:00+07:00`. Working tree clean apart from the pre-existing
  untracked `AGENTS.md` (`git status --short` → `?? ../AGENTS.md` only).
- **What changed since the original review (`git diff --name-only 446b83c..HEAD`):**
  `python-zac009/docs/time-alignment-analysis.md`,
  `python-zac009/docs/time-alignment-candidates.csv`,
  `python-zac009/tests/test_time_alignment_verifier.py`. No other path in the
  Phase-1 scope changed; `--check-doc` guards and the citation artifacts are
  byte-identical to those re-verified in §2–§3.
- **Scope:** strictly static. No hardware, USB/HID, UART, EEPROM, GPIO,
  firmware flashing, preset modification, A1 command or fuzzing was performed
  and none was available; the only file written/committed by this re-review is
  this report.

### 7.1 F1 verification — candidate matrix now complete

Independently re-parsed `python-zac009/docs/time-alignment-candidates.csv` with
`csv.DictReader` (not by trusting the new test):

- Header: `candidate_id,rank,field,address_space,offset,status,disposition,confidence,falsifier,evidence,notes`
  (**11 columns**; `status` and `falsifier` now explicit).
- 8 data rows, `CAND-01`..`CAND-08`, ranks `1`..`8`; **zero empty cells**.
- `confidence` is machine-normalized to exactly one token from the required
  vocabulary per row: `HYPOTHESIS` (CAND-01..06), `UNKNOWN` (CAND-07),
  `VERIFIED_STATIC` (CAND-08). The instruction-absence / meaning nuance moved
  to `notes`.
- `status` is present and non-empty for every row: `OPEN`
  (CAND-01..07), `EVIDENCE_ONLY` (CAND-08); `disposition` retained as the
  descriptive field.
- Every row has a concrete, non-empty `falsifier` (138–156 chars) naming an
  observation that would disprove the candidate (second fixed-displacement
  `B+0xFA` consumer or contradicting runtime/DSP evidence for CAND-01; fixed-
  displacement consumer in `B+0xFC..B+0xFE` / `B+0x100..B+0x11F` ranges for
  CAND-02..06; static proof Bank03 group3 emits/transforms through USART2/A1
  for CAND-07; raw-byte hit for the delay/time or unit strings in
  `flash_64k.bin` for CAND-08).
- Every `evidence` ID resolves in `docs/time-alignment-citations.csv` (0
  unresolved).
- A contract test, `test_candidates_matrix_contract_and_h3_locality`, was added
  in the same commit to enforce the 11-column header, CAND/rank ordering,
  non-empty cells, confidence vocabulary, falsifier length, evidence
  resolution and H3 locality.

### 7.2 F2 verification — H3 citation locality fixed

- `time-alignment-analysis.md` H3 now cites `[B-012] [B-013] [B-014] [B-015]`
  directly on the no-op/empty-return serializer sentence (the USART2-emits-no-
  output citations `[B-134] [B-140] [B-142]` remain on the following clause).
- The cited rows resolve in `docs/time-alignment-track-b-citations.csv`:
  `B-012` `cmp r4,#0x1` gate (`080098fc`), `B-013` `cmp r4,#0x3` group3 test
  (`08009904`), `B-014` `beq 0x080099ec` (`08009906`), `B-015` `pop.w {...pc}`
  early return at `080099ec` — `VERIFIED_STATIC`, all before any USART2 byte.

### 7.3 Commands re-run at `7f7f36c` and exact results

Run from `/home/xdien/workspaces/zac009-core-sdk/python-zac009`:

| Command | Exact result |
|---|---|
| `git status --short` (repo root) | `?? ../AGENTS.md` only (pre-existing untracked; no tracked changes) |
| `python3 tools/verify_time_alignment_citations.py --check` | `OK: 471 citations verified` (exit 0) |
| `python3 tools/verify_time_alignment_citations.py --check-doc` | `OK --check-doc` then `OK: 471 citations verified` (exit 0) |
| `python3 tools/verify_time_alignment_citations.py --audit-tracks A,B` | `TRACK A: OK: 167 citations verified`, `TRACK B: OK: 304 citations verified`, `OK: 471 citations verified` (exit 0) |
| `python3 tools/verify_time_alignment_citations.py --audit-tracks all` | `TRACK A: OK: 167 citations verified`, `TRACK B: OK: 304 citations verified`, `TRACK C: OK: 0 citations verified`, `OK: 471 citations verified` (exit 0) |
| `python3 -m unittest discover tests` | `Ran 216 tests in 16.001s` — `OK (skipped=2)`; reference index `OK: 7 generated outputs match on-disk bytes` |
| `python3 -m unittest discover -s tests -p 'test_time_alignment_verifier.py' -v` | `Ran 30 tests in 7.158s` — `OK` |

Test counts rose from 29→30 verifier tests and 215→216 full-suite tests,
matching the single added contract test. The two suite skips remain the
pre-existing environment skips (pinned flash / optional original firmware not
distributed).

### 7.4 Static constraints re-confirmed

- **F1 resolved; F2 resolved.** No new defects were found in `7f7f36c`: the
  change touches only the candidate matrix, the H3 citation sentence and the
  added contract test, and preserves all previously re-derived conclusions
  (§3.1–§3.3).
- **No field is promoted to confirmed Time Alignment.** Every candidate stays
  `OPEN` or `EVIDENCE_ONLY`; confidence remains `HYPOTHESIS`/`UNKNOWN`/
  `VERIFIED_STATIC` — static evidence only, never a confirmed Time Alignment
  field.
- **No runtime confirmation exists.** Static conclusions are unchanged as
  static evidence; no hardware, A1, EEPROM, UART/GUI, flashing or preset
  modification occurs in any deliverable.
- **Hardware validation plan remains `NOT EXECUTED — PENDING OPERATOR
  APPROVAL`** (§3.3, `time-alignment-hardware-validation-plan.md`), unchanged
  since the original review and not evidence that any run occurred.
- The §6 bullet "Until F1 is fixed, the candidate CSV cannot be relied on…"
  is now historical: F1 is fixed and re-verified above. PXE-DSP APP AV1.08
  remains `PENDING/BLOCKED`; no PXE analysis was invented.

### 7.5 Verdict after re-review

**PASS.** The required F1 fix (complete, normalized 11-column candidate
register with explicit status/rank/confidence/falsifier) and the F2 citation-
locality fix are both verified at `HEAD = 7f7f36c`, all verifier modes and the
full unittest suite pass, no regressions were introduced, and the static
limitations and `NOT EXECUTED` hardware plan are intact. The original
CHANGES REQUIRED verdict in §1 is retained above as history only.
