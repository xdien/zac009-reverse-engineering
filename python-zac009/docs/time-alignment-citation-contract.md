# ZAC-009 Phase-1 Time Alignment — pinned shared citation / verifier contract

**Status:** PINNED before Track A / Track B launch.
**Owner:** `code-reviewer` (task `t_811d0271`, action item 1/6 of motion `t_64759b3e`).
**Binding on:** Track A (`t_e3a1c6da`), Track B (`t_bb5bd6a7`), Track C synthesis
(`t_e427f895`), verifier implementation (`t_6dd477b7`), independent review
(`t_c05066ed`).
**Task file:** `/home/xdien/workspaces/zac009-time-alignment-task.md` (authoritative
for scope and deliverables; this document pins the shared machine contract).

---

## 0. Static constraints and write boundaries

Phase 1 is **strictly static**. Every worker must obey:

* Never connect to the amplifier, USB/HID, UART or any hardware; never send `A1`
  or any other command.
* No EEPROM writes, no firmware flashing, no UART/GPIO injection, no blind
  fuzzing, no preset modification, no hardware experiments.
* No runtime confirmation of any Time Alignment field. Any hardware question is
  a `PENDING ITEMS` entry, not an experiment.
* Do not assume Bank 03 is Time Alignment because its semantics are unknown.
* Keep DCP680/host-app semantics explicitly scoped to `DCP680_HOST_APP` unless a
  ZAC-009 firmware path is proven. Source names remain provisional/unverified.
* PXE-DSP APP AV1.08 is absent as of preparation: do not invent PXE analysis;
  keep it `PENDING/BLOCKED` until the operator supplies the binary. Do not stall
  Track B or synthesis waiting for PXE.
* Do not edit existing verified conclusions, existing verifiers,
  `verified-run/*` inputs/evidence, `python-zac009/docs/protocol-reference.md`,
  `parameter-map.json`, `parameter-map.md`, `reference-index*`, or anything
  under `/home/xdien/zac-chs-re-ghidra/` (read-only). Contradicting facts go into
  an **append-only errata** section of the new track/synthesis evidence, never
  by editing the old artifact.
* Commit locally only. Do not push until the merged verifier and the full
  unittest suite pass. No `.sh` scripts; Python 3 stdlib only.

### 0.1 File ownership (disjoint write targets)

| Track / role | Only files it may create/commit |
|---|---|
| Track A (`coder-opencode`) | `python-zac009/docs/time-alignment-track-a-evidence.md`, `python-zac009/docs/time-alignment-track-a-citations.csv` |
| Track B (`coder-claude`) | `python-zac009/docs/time-alignment-track-b-evidence.md`, `python-zac009/docs/time-alignment-track-b-citations.csv` |
| Track C synthesis (`coder-claude`) | `python-zac009/docs/time-alignment-citations.csv`, `python-zac009/docs/time-alignment-analysis.md`, `python-zac009/docs/time-alignment-candidates.csv`, `python-zac009/docs/time-alignment-address-evidence.md`, `python-zac009/docs/time-alignment-sdk-proposal.md`, `python-zac009/docs/time-alignment-hardware-validation-plan.md` |
| Verifier (`coder-opencode`) | `python-zac009/tools/verify_time_alignment_citations.py` (plus optional new test file under `python-zac009/tests/`); must not edit Track C's committed synthesis CSV unless `--emit` reproduces it byte-identically (see §6) |
| Reviewer (`code-reviewer`) | `python-zac009/docs/time-alignment-review.md` |

Track A and Track B run in parallel from disjoint read trees: Track A reads
`/home/xdien/zac-chs-re-ghidra` plus in-repo `dcp680-*`, `dcp_*`, `t5_*`
extracts; Track B reads `verified-run/*`, `r3x`/`bank03` reports and
`reference-index*`. Neither waits for the other.

---

## 1. CSV schema

### 1.1 Per-track CSV header — unchanged 9 columns

Both per-track CSVs use this exact header, in this exact order, with no `track`
column:

```text
cite_id,claim_id,kind,source,locator,enclosing_function,expected,refs_or_note,label
```

* Files: `python-zac009/docs/time-alignment-track-a-citations.csv` and
  `python-zac009/docs/time-alignment-track-b-citations.csv`.
* Encoding UTF-8; standard CSV quoting; one row per re-derivable claim; no
  duplicate `cite_id` within a track.
* `cite_id` namespaces: Track A ids MUST match `^A-[A-Za-z0-9._-]+$`; Track B ids
  MUST match `^B-[A-Za-z0-9._-]+$`. They are globally collision-free by prefix.
* `label` MUST be exactly one of: `VERIFIED_STATIC`, `HYPOTHESIS`, `UNKNOWN`.
  `HYPOTHESIS`/`UNKNOWN` rows are permitted only when the row still records a
  machine-re-derivable static fact/absence; the label records the semantic
  limit.
* All fields are read with outer whitespace stripped, as in
  `verify_analysis_citations.py`. `expected` for `str` must not rely on leading
  or trailing whitespace (use escapes, §4.3).

### 1.2 Merged synthesis CSV — 10 columns, `track` last

`python-zac009/docs/time-alignment-citations.csv` uses exactly:

```text
cite_id,claim_id,kind,source,locator,enclosing_function,expected,refs_or_note,label,track
```

* `track` is appended as the 10th column and is the **only** added column.
* `track` values: `A` (from Track A CSV), `B` (from Track B CSV), or `C`
  (optional synthesis-only closure row; `cite_id` must match
  `^C-[A-Za-z0-9._-]+$`).
* Merge algorithm (deterministic, byte-level):
  1. copy every row of the Track A CSV, in its file order, all 9 columns
     unchanged, `track=A`;
  2. append every row of the Track B CSV, in its file order, all 9 columns
     unchanged, `track=B`;
  3. append any synthesis-only C rows in file order, `track=C`.
  Every track row MUST appear exactly once; no row may be dropped, edited or
  duplicated. Row order is pinned so Track C and the verifier compose the same
  file.
* Byte format for the synthesis CSV: UTF-8, header first, `\n` line terminator,
  written with Python `csv.DictWriter(..., fieldnames=SYNTH_COLS,
  lineterminator="\n")`, minimal quoting. Field values are copied from the
  per-track CSVs as parsed strings.
* The 9-column values (`cite_id` through `label`) in synthesis rows with
  `track=A`/`track=B` MUST equal the corresponding per-track row exactly.

---

## 2. Pinned artifacts (out-of-repo, fail-closed)

The verifier MUST hardcode this table as `PINNED_OUT_OF_REPO`; it MUST NOT read
the pins from a CSV or from this markdown at runtime. Paths are exact.

| Key (exact absolute path) | sha256 | bytes | pinned lines | PE facts |
|---|---|---:|---:|---|
| `/home/xdien/zac-chs-re-ghidra/DCP680.exe` | `b5aead0e6ddb2e84e63ea9a4abeeaa9a2862ca1dd1bb285b364b3313efa92f29` | 39,510,065 | — | PE32 magic `0x10b`, ImageBase `0x400000` |
| `/home/xdien/zac-chs-re-ghidra/out/full_disasm.txt` | `80da44cbe110b1d0a0d7fe37c2e9fdc5ffda23e9727e1d421bc2946c3235ac2b` | 59,391,747 | 1,333,073 | GNU objdump text disassembly |

`pinned lines` is `data.count(b"\n")` (matches `wc -l`).

```python
PINNED_OUT_OF_REPO = {
    "/home/xdien/zac-chs-re-ghidra/DCP680.exe": {
        "sha256": "b5aead0e6ddb2e84e63ea9a4abeeaa9a2862ca1dd1bb285b364b3313efa92f29",
        "bytes": 39510065,
        "lines": None,
        "image_base": 0x400000,
        "pe_magic": 0x10b,
    },
    "/home/xdien/zac-chs-re-ghidra/out/full_disasm.txt": {
        "sha256": "80da44cbe110b1d0a0d7fe37c2e9fdc5ffda23e9727e1d421bc2946c3235ac2b",
        "bytes": 59391747,
        "lines": 1333073,
    },
}
```

Existing in-repo provenance pins reused unchanged (relative to repo root):

| Repo-relative artifact | sha256 |
|---|---|
| `verified-run/evidence/listing.tsv` | `1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819` |
| `verified-run/input/flash_64k.bin` | `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386` |
| `verified-run/evidence/ghidra_functions.csv` | `3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297` |

### 2.1 Fail-closed rules

1. **Preflight on every verifier invocation** (any mode): for every entry of
   `PINNED_OUT_OF_REPO`, assert the file exists and is readable, sha256 equals
   the pinned value, byte size equals the pinned size, and (when non-null) newline
   count equals the pinned line count. Any failure prints `FAIL: pinned artifact
   ...` and exits non-zero **before** row checks. There is no skip, warning,
   fallback path, environment override or alternate mirror.
2. `pe`/`str` rows use the exact absolute path
   `/home/xdien/zac-chs-re-ghidra/DCP680.exe` as `source`. `pe` locators may
   name only `out/full_disasm.txt` as disasm cross-check (the only hash-pinned
   disasm extract; other `out/*.txt` files are unpinned reading aids and cannot
   be cited as machine evidence).
3. For `sha` rows, a `source` beginning with `/` MUST be an exact key of
   `PINNED_OUT_OF_REPO`; any other absolute source FAILs immediately. A row's
   `expected` hash, the pinned hash and the recomputed hash must all agree.
4. In-repo sources (all non-absolute paths) must resolve under the repository
   root (`REPO = Path(__file__).resolve().parents[2]`), must exist, and must not
   escape the repo (`..` segments rejected). Missing file = FAIL.
5. Missing/mismatched out-of-repo artifacts are global hard failures, even if no
   selected row cites them.

---

## 3. Kinds reused unchanged (Track B, and Track C closure rows)

The verifier re-derives these from raw repo artifacts with the same semantics
as `python-zac009/tools/verify_analysis_citations.py` (do not edit that file or
any existing verifier):

| kind | required `source` | `locator` grammar | `expected` | re-derivation |
|---|---|---|---|---|
| `instr` | `verified-run/evidence/listing.tsv` | `line <n>; addr <8hex>` | exact instruction text from listing col 3 (whitespace-normalized) | listing row at addr must be line `n`; instruction col matches; `refs_or_note` may contain `addr:TYPE` tokens that must appear in the refs cell; `refs_or_note` may state `listing fn col=<8hex>\|(blank)` to assert the listing function column |
| `lit` | `verified-run/input/flash_64k.bin` | `offset 0x<hex>; addr 0x<VA>` (addr optional/asserted) | `0x<8hex>` u32 LE value | `addr == 0x08000000 + offset`; read 4 bytes LE |
| `bytes` | `verified-run/input/flash_64k.bin` | `offset 0x<hex>; len <dec>[; addr 0x<VA>]` | contiguous lowercase hex bytes | read `len` bytes at offset; compare hex |
| `decomp` | `verified-run/evidence/decompiled/<file>.c` | `line <n>` | exact substring (whitespace-normalized) | substring occurs in line `n` of that decompiled file |
| `xref` | `verified-run/evidence/listing.tsv` | `xref <hex>` (or `contains <hex>`) | comma/space-separated sorted addresses | exact set of listing rows whose refs cell contains the token; sorted unique set must equal expected |
| `absent_refs` | `verified-run/evidence/listing.tsv` | `refs regex <python-regex>` | integer count | count listing rows whose refs cell matches regex; must equal expected |
| `strings_absent` | `verified-run/input/flash_64k.bin` | `bytes regex <alt1>\|alt2\|...` | integer count | case-insensitive raw byte search of the whole image; sum occurrences of each alternative; must equal expected |
| `ghidra` | `verified-run/evidence/ghidra_functions.csv` | `entry <8hex>; field <column>` | exact cell value (`EMPTY` means empty) | compare CSV cell at that entry/header column |
| `ghidra_absent` | `verified-run/evidence/ghidra_functions.csv` | `entries <8hex> ...` | integer count | count entries present in CSV; expected count (0 for absence) |

`enclosing_function` for these kinds follows existing convention (listing fn /
decompiled function, or empty where not applicable; see existing verifiers).

---

## 4. New kinds

### 4.1 `pe` — DCP680 PE instruction/data byte citation

* **source:** exact absolute path `/home/xdien/zac-chs-re-ghidra/DCP680.exe`.
* **locator grammar:**
  `va 0x<VA>; len <N>` optionally followed by `; disasm out/full_disasm.txt`.
  Regex: `^va 0x([0-9a-fA-F]{4,8}); len (\d+)(; disasm out/full_disasm\.txt)?$`.
* **expected grammar:**
  * With `; disasm out/full_disasm.txt` (required for executable-section VAs):
    `<lowercase-contiguous-hex-bytes> :: <instruction text>`
    where the byte run length is `2*N` hex chars and `<instruction text>` is the
    objdump instruction column at that VA, whitespace-normalized (collapse
    `\s+` to one space and strip). Example:
    `668b80681e0000 :: mov ax,WORD PTR [eax+0x1e68]`.
  * Without `; disasm` (data constants only): `<lowercase-contiguous-hex-bytes>`
    only, and the VA section MUST NOT have `IMAGE_SCN_MEM_EXECUTE` (`0x20000000`).
    `enclosing_function` MUST be empty for data rows.
* **`enclosing_function`:** required non-empty for code rows; must match
  `^[A-Za-z_][A-Za-z0-9_]*$`.
* **PE derivation (must be implemented from the executable itself):**
  1. read DOS `e_lfanew` at file offset `0x3c`; assert `PE\0\0`; assert optional
     header magic `0x10b` (PE32) and ImageBase at optional-header offset `+28`
     equals `0x400000`;
  2. parse the section table at `pe + 24 + SizeOfOptionalHeader`; each entry
     supplies `VirtualAddress`, `VirtualSize`, `PointerToRawData`,
     `SizeOfRawData`, `Characteristics`;
  3. `RVA = VA - 0x400000`; find the unique section with
     `VirtualAddress <= RVA < VirtualAddress + max(VirtualSize, SizeOfRawData)`;
     require `RVA - VirtualAddress < SizeOfRawData`; `file_off =
     PointerToRawData + (RVA - VirtualAddress)`; require
     `file_off + N <= len(file)`; read exactly `N` bytes; lowercase hex must
     equal expected bytes;
  4. if `; disasm out/full_disasm.txt` is present: scan the pinned
     `out/full_disasm.txt` for a line whose first tab-field (stripped) is
     `<8-digit-lowercase-VA>:`; require exactly one such line; split by tabs into
     `[addr, bytes_col, instruction_col]`; strip whitespace from the byte column,
     lowercase and remove separators; assert it equals the computed bytes hex;
     normalize whitespace in `instruction_col` and assert exact equality with
     the `<instruction text>` part of `expected`. The section MUST be executable;
     if no disasm line exists → FAIL;
  5. if `; disasm` is absent: require the section is not executable; no disasm
     lookup.
* **Enclosing Ghidra symbol check:**
  * Build a symbol index from existing in-repo Ghidra extracts only:
    repo-root files matching `t5_out_*.txt`, `t5_scan_fields.txt`, `dcp_*.txt`.
    Parse headers `^=+ FUNCTION (\S+) @ ([0-9a-fA-F]{8})` (the trailing
    ` (addr)` variant is allowed) and instruction annotations
    `\[([A-Za-z_][A-Za-z0-9_]*)@([0-9a-fA-F]{8})\]`.
  * For a code row, let `S` be the greatest parsed symbol start `<= VA`. Require
    `S` exists, `enclosing_function` is among the names parsed at `S`, and no
    other parsed symbol start lies in `(S, VA]`. If `t5_scan_fields.txt` has an
    exact instruction annotation at `VA`, its name MUST also equal
    `enclosing_function`. Missing symbol index / missing symbol / mismatch =
    FAIL (do not synthesize `FUN_<VA>` from the address).
* **Canonical test vectors (must verify OK):**
  * `va 0x4b1740; len 7; disasm out/full_disasm.txt` →
    `668b80681e0000 :: mov ax,WORD PTR [eax+0x1e68]`, enclosing
    `FUN_004b1720`.
  * `va 0x7be310; len 8` (data, `.rdata`, no disasm) → `0000000000002440`
    (double `10.0`).
  * Tampering any byte, instruction text, VA, length, or enclosing symbol must
    FAIL.

### 4.2 `str` — UTF-16LE resource string citation

* **source:** exact absolute path `/home/xdien/zac-chs-re-ghidra/DCP680.exe`.
* **locator grammar (two forms):**
  1. `resid <id>; encoding utf-16le[; lang <lcid>]`
     — `id` is decimal or `0x`-hex string id; `lcid` is decimal (e.g. `2052`,
     `1033`).
  2. `search <python-regex>; encoding utf-16le`
     — absence/presence search across all RT_STRING entries; `expected` is the
     decimal matching-entry count.
* **RT_STRING derivation (must be implemented from the PE resource tree):**
  1. parse the PE data directory index 2 (`Resource Table`) from the optional
     header; map its RVA to file offset via the section table; walk the resource
     directory tree levels: type → name/ID → language; leaf entries are
     `IMAGE_RESOURCE_DATA_ENTRY` whose first u32 is `OffsetToData` (RVA) and
     second u32 is `Size`; map `OffsetToData` through the section table to the
     raw bytes.
  2. RT_STRING type id is `6`. For a string id `sid`: `block_id = sid // 16 + 1`,
     `index = sid % 16` (equivalently `sid = (block_id - 1)*16 + index`; standard
     PE/RC convention). Resolve type 6 → block_id → language leaf. If `lang`
     is given, select that exact language; if omitted, require exactly one
     language leaf — multiple languages without `lang` is a FAIL. Missing
     type/block/language is a FAIL.
  3. In the block blob parse up to 16 entries: u16 LE `length`, then `length`
     UTF-16LE code units. Select `index`; missing index or an empty string is a
     FAIL for `resid` form.
  4. `expected` is the exact decoded Unicode string with escapes: `\\` → `\`,
     `\n` → LF, `\r` → CR, `\t` → TAB. Unescape then compare exact code points.
  5. Note: legacy `dcp_rtstrings.json` / `dcp_strings.py` used
     `sid = block*16 + idx` and is shifted by 16; it is **not** authoritative.
     Use `(block_id - 1)*16 + index`.
* **`search` form:** decode every RT_STRING entry across all type-6 blocks and
  languages, ordered by `(block_id, lcid, index)`; count entries where Python
  `re.search(pattern, text)` is true (case-sensitive unless the regex says
  otherwise); `expected` must equal that integer count.
* **`enclosing_function`:** empty string (resource strings are not code).
* **Canonical test vectors (must verify OK):**
  * `resid 6113; encoding utf-16le; lang 2052` → `帮助(&F)` (block 383, index 1).
  * `resid 6112; encoding utf-16le` → `English` (block 383, index 0; single
    language 2052).
  * `search 延时|延迟|距离|时间校准; encoding utf-16le` → `0` (exact UTF-16LE
    resource text absent; no claim may invent such a resource string).
  * Tampering the id, language, encoding, expected text, or count must FAIL.

### 4.3 `sha` — provenance pin, including fail-closed out-of-repo pins

* **source:** repo-relative path (in-repo artifact) or an exact key of
  `PINNED_OUT_OF_REPO` (absolute path). No other absolute path is allowed.
* **locator grammar:** `sha256` or `sha256; lines`.
* **expected grammar:** `<64-lowercase-hex-sha256>` optionally followed by
  ` lines=<N>` when locator has `; lines`.
* **derivation:** recompute sha256 of the file bytes; require existence and
  exact match. For out-of-repo sources also require the source to be a pinned
  key and the expected hash to equal the pinned hash. With `; lines` also require
  `data.count(b"\n") == N` (e.g. `out/full_disasm.txt` must assert
  `80da...ac2b lines=1333073`). `enclosing_function` is empty for `sha`.
* A missing file, hash mismatch, unpinned absolute source, or wrong line count
  is FAIL; never skipped.

---

## 5. Partitioning and allowed kinds

| Partition | CSV / selection | `cite_id` prefix | allowed `kind`s | source restriction |
|---|---|---|---|---|
| **A** (Track A) | rows of `time-alignment-track-a-citations.csv` | `A-` | `pe`, `str`, `sha` | `pe`/`str` exact DCP680 path; `sha` in-repo relative or exact pinned absolute |
| **B** (Track B) | rows of `time-alignment-track-b-citations.csv` | `B-` | `instr`, `lit`, `bytes`, `decomp`, `xref`, `sha`, `absent_refs`, `strings_absent`, `ghidra`, `ghidra_absent` | repo-relative under `verified-run/` (or in-repo extract) only; no absolute sources |
| **C** (synthesis-only, optional) | synthesis CSV rows with `track=C` | `C-` | `absent_refs`, `strings_absent`, `xref`, `ghidra`, `ghidra_absent`, `sha` | repo-relative only; no `pe`/`str` |

Any row whose kind is outside its partition's allowed set is a failure even if
the row would otherwise re-derive. A row in the Track A CSV with a non-`A-` id
(or B with non-`B-`, C with non-`C-`) is a failure. Synthesis rows with `track`
`A`/`B` must match the corresponding per-track row's 9 columns exactly and every
track row must appear once.

---

## 6. Verifier contract (`verify_time_alignment_citations.py`)

New standalone stdlib-only tool:
`python-zac009/tools/verify_time_alignment_citations.py`.
Must not edit any existing verifier, report, or verified artifact. Runnable
offline as `python3 python-zac009/tools/verify_time_alignment_citations.py ...`.

### 6.1 Composition (`GROUPS`) and synthesis CSV

* The verifier composes synthesis rows from the per-track CSVs using an explicit
  ordered `GROUPS` table in the style of `verify_analysis_citations.py`:
  `GROUPS: list[tuple[str, list[tuple[str, str]]]]`, where each member is
  `(track, cite_id)`. It must reference only existing track ids, cover every
  per-track row exactly once, and flatten in the pinned merge order (A rows then
  B rows; optional synthesis-only C rows form a suffix after B). Composition
  preserves the 9 source columns and appends `track`.
* `--emit`: build the synthesis CSV from the per-track CSVs per §1.2 and write
  `python-zac009/docs/time-alignment-citations.csv` only if the resulting bytes
  are deterministic per §1.2. If the file already exists with different bytes,
  print `FAIL: ...` and exit 1 **without overwriting**. Success prints
  `wrote python-zac009/docs/time-alignment-citations.csv (<N> rows)`.
* Track C owns the first committed synthesis CSV in this wave; the verifier
  validates it and must not silently replace it.

### 6.2 Modes

* **default / `--check`:** preflight §2.1; require the synthesis CSV; compose
  the A+B rows from both per-track CSVs and require the synthesis CSV to equal
  those rows in order, followed by zero or more valid `track=C` suffix rows
  (exact equal `track` column, per-partition kinds/source rules); re-derive
  every synthesis row from raw artifacts. On success the final stdout line is exactly
  `OK: <N> citations verified` (`N` = synthesis rows). Any error prints one or
  more `FAIL: ...` lines and exits 1.
* **`--check-doc`:** implies row verification, plus validates
  `python-zac009/docs/time-alignment-analysis.md`:
  * file exists; every synthesis `cite_id` appears as `[<cite_id>]` in the
    report, and every bracketed token matching `^\[[ABC]-[A-Za-z0-9._-]+\]$`
    must be an existing synthesis `cite_id`;
  * ranked hypotheses: at least three sections matching `^### H(\d+)\b` with
    contiguous numbering starting at `H1`; each section contains the fields
    `Rank`, `Rationale`, `Falsifier`, `Confidence`, at least one hex address
    `0x[0-9a-fA-F]{4,8}`, at least one `[cite_id]`, and its `Confidence` line
    contains one of `VERIFIED_STATIC`, `HYPOTHESIS`, `UNKNOWN`;
  * report contains `VERIFIED_STATIC`, `HYPOTHESIS`, `UNKNOWN`, a
    `PENDING ITEMS` section, an `ERRATA` header marked `append-only`, the
    strings `PXE-DSP`, `AV1.08`, and `PENDING/BLOCKED`, and the static
    constraint statement (`no hardware` / `static` statement plus
    `NOT EXECUTED`);
  * `python-zac009/docs/time-alignment-hardware-validation-plan.md` exists and
    contains both `NOT EXECUTED` and `PENDING OPERATOR APPROVAL`;
  * provisional/source-name guard: forbidden unqualified tokens
    `bluetooth`, `rca`, `ats2825`, `esp32`, `esp8266`, `wifi`, `wi-fi`,
    `spdif` (case-insensitive) fail unless the same line carries a qualifier
    (`provisional`, `unverified`, `unknown`, `pending`, `hypothesis`,
    `hypothetical`, `do not assume`, `not confirmed`, `not statically`,
    `name-guard`); explicit assertion patterns such as
    `(r31|r32|r33|r34|r35|bank 03|G0[...]|field|source) is/=/means
    Bluetooth|RCA|ATS2825|ESP32|Wi-Fi|SPDIF` fail outright;
  * Bank 03 / Time Alignment guard: affirmative `Bank 03 ... is/=/equals
    Time Alignment|TA` fails unless the line carries a qualifier (`not`,
    `never`, `unknown`, `unverified`, `hypothesis`, `pending`,
    `do not assume`, `cannot`, `no evidence`); no claim may label any field
    `confirmed Time Alignment`/`confirmed TA` without `not`/`pending`/
    `no runtime`/`unverified`;
  * `--check-doc` success still ends with `OK: <N> citations verified`
    (optionally after a `OK --check-doc` line).
* **`--audit-tracks [SPEC]`:** partition audit of per-track citation sets
  (read-only; never rewrites CSVs):
  * `SPEC` is optional; bare `--audit-tracks` means `A,B`. Accepted values:
    comma-separated subset of `A`, `B`, `C`, plus `all` = `A,B,C` (whitespace
    around labels ignored; unknown label = usage error exit 2).
  * Partition by **where the row lives**, not by guessing from content:
    partition `A` reads `time-alignment-track-a-citations.csv`, partition `B`
    reads `time-alignment-track-b-citations.csv`, partition `C` reads the
    synthesis CSV rows with `track=C`. A requested track CSV that is missing is
    a FAIL; missing synthesis CSV fails `C` (and fails synthesis cross-check for
    `A`/`B` only when synthesis file is present—see below).
  * For each selected partition, enforce §5 header/prefix/allowed-kind/source
    rules and re-derive every row from raw artifacts. If the synthesis CSV
    exists, also cross-check every synthesis row of that track against the
    per-track CSV (exact 9 columns, one-to-one coverage, order per §1.2).
  * Success prints per-partition counts and final line
    `OK: <N> citations verified` (`N` = total rows audited across selected
    partitions). Any failure prints `FAIL: ...` and exits 1.

Exit codes: `0` all requested checks pass; `1` verification failure; `2` usage
error. No hardware, USB, UART, network, EEPROM, firmware, or preset access; no
writes outside repo (only `--emit` writes the synthesis CSV per §6.1).

---

## 7. Track evidence/report requirements checked by review

* **Track A report** `time-alignment-track-a-evidence.md`: static-only preamble;
  pinned hashes; every claim uses `[A-...]`; `## ERRATA (append-only)` section;
  PXE-DSP AV1.08 explicitly `PENDING/BLOCKED` (absent, no invented analysis);
  DCP680 findings scoped `DCP680_HOST_APP`; no edits to
  `protocol-reference.md` or `parameter-map.json`.
* **Track B report** `time-alignment-track-b-evidence.md`: static-only preamble;
  every claim uses `[B-...]`; Bank 03 never assumed Time Alignment; all hardware
  validation questions collected in `PENDING ITEMS`; append-only errata for
  contradictions; no edits to existing reports/verifiers/verified-run.
* **Track C synthesis** `time-alignment-analysis.md` and companion files:
  evidence-tagged report with ranked hypotheses (`### H1`... with Rank,
  Rationale, Falsifier, Confidence, addresses, cites), explicit conflict
  register between Track A/B, `PENDING ITEMS`, append-only errata,
  `PENDING/BLOCKED` for absent PXE-DSP AV1.08, hardware plan marked
  `NOT EXECUTED — PENDING OPERATOR APPROVAL`, and SDK proposal defaulting
  unverified fields to read-only with `confidence` and validation boundary.
* **Verifier tests:** optional new tests may be added under
  `python-zac009/tests/`; existing unittest suite must remain green. Reviewer
  re-runs the verifier (default/`--check`, `--check-doc`, `--audit-tracks`),
  independently re-derives all candidate claims against the original binary and
  listing, and issues PASS or concrete findings in
  `python-zac009/docs/time-alignment-review.md`.
