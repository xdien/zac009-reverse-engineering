# TEST-015 — Aggressive low-threshold limiter validation (W1 executed)

Status: **CLOSED — W2 RESTORED_BASELINE_VERIFIED**. W1 raw100 was
written/readback-verified; operator reports no observable difference at
40/60/80% (qualitative only, no fabricated voltages). W2 restored byte-exact
baseline and was independently audited. No automatic write/retry/rollback.
Firmware `MLPH-EV1.03`. Bench: Optical Left only, 1 kHz sine, CH1 H1
reference RCA, CH2 H3 target RCA, Time Alignment = 0, Polarity = Normal,
speaker power outputs disconnected. Source volume remains **<= 80%**.

Target: H3 Bank04 block2 record `0x23` (**r35**), **word0 only**
(`0x118..0x119`). All enable flags, r31, r34, r35[1..7], H1 block 0 and every
other byte remain unchanged.

## 1. Fresh restored baseline (read-only backup)

- H3 backup `runs/test015-prep-b02-20261227T012727Z` (296 B):
  SHA-256 `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`
  = exact TEST-014 S4 baseline; r31 `0100580200000006`, r34
  `03003800f4010100`, r35 `a4013800f4010001`.
- H1 backup `runs/test015-prep-b00-20261227T012728Z`:
  SHA-256 `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- Both backups read back twice (`readback_verified=true`), firmware
  `MLPH-EV1.03`; copied locally under `zac009-eq-runtime-20261226/`.
- Candidate `64003800f4010001` changes only:
  `0x118 A4→64`, `0x119 01→00`; full-block SHA-256
  `3a67d72c70fe89f28eb3392251cfa64bf98013fba85cac2293ca66d674654930`.

## 2. Candidate range verification (static, scope-limited)

- **`VERIFIED_STATIC` (DCP680 only):** the Level formatter at `0x4b49db`
  reads `movsx ecx, WORD PTR [eax+0x1e6e]`, multiplies by constant
  `0.1` at `0x7c2c78`, subtracts `30.0` at `0x7c6708`, and formats
  `%0.1fdBu` at `0x7c66f8` (citations `L-DCP-65..68`). Raw `100` therefore
  formats as **−20.0 dBu**; `0dBu = 0.775 Vrms` → `0.0775 Vrms` →
  **219.203 mVpp** (sine assumed).
- **`VERIFIED_STATIC` (DCP680 only):** setter `0x4b0540` compares
  `movsx ecx, WORD PTR [eax+0x1e6e]` and stores the 16-bit input at
  `0x4b0573` (`mov WORD PTR [edx+0x1e6e], ax`); no clamp is present in this
  function. Raw `100` is a positive signed-16 value (`0x0064 <= 0x7fff`) and
  is statically accepted by the setter/serializer path.
- **Correction after deeper DCP680 trace
  (`test-015-limiter-enable-investigation.md`):**
  the Level spin range is **[0,420]** (`0x4398a0/0x4398a5`) and the Level
  handler clamps proposed `Level` to be **>= the right-row threshold**
  (`+0x1e76`, default 300) at `0x43a587..0x43a5a3`. The setter itself has no
  clamp, and raw100 is directly representable on ZAC's raw USB transport, but
  DCP680's UI would clamp raw100 upward unless that threshold were <=100.
  This mismatch is one more reason the raw100 experiment is transport-valid
  but not proof of DCP680 UI/semantic equivalence.
- **`UNKNOWN` / not proven:** DCP680 GUI spin/edit bounds beyond the setter,
  and ZAC-009 DSP threshold semantics/units/operating range. On ZAC
  `MLPH-EV1.03`, the MCU has no validated fixed-offset consumer/clamp for r35;
  USB A1 group4 record `0x23` carries raw bytes and USART2 forwards raw group4
  records. `u16` is transport range, not verified hardware operating range.
  Treat `raw100 = −20 dBu = 219 mVpp threshold` as a **conditional hypothesis**.

## 3. Conditional prediction and decision rule

Using the TEST-014 S0 baseline H3 (122 / 375 / 879 mVpp at 40 / 60 / 80%),
a hard threshold at 219.2 mVpp would leave 40% untouched and predict:

| Source volume | Baseline H3 mVpp | Predicted H3 if clamped | Predicted normalized drop vs S0 |
|---|---:|---:|---:|
| 40% | 122 | 122 (below threshold) | ~0.0 dB |
| 60% | 375 | ~219.2 | **≈ −4.66 dB** |
| 80% | 879 | ~219.2 | **≈ −12.06 dB** |

These are conditional illustrative predictions, not calibration claims.
Normalized response = `20 log10((H3/H1)_A / (H3/H1)_S0)`.
- **If limiting appears** at 60/80% (H3 stops rising near ~219 mVpp with the
  predicted normalized drop; 40% unchanged), record A1/A2 and restore.
- **If no observable limiting occurs** at 40/60/80%, restore baseline (W2) and
  prioritize enable-flag, threshold-scaling and signal-processing-path
  investigation. Do not conclude the threshold field is universally disproven.
- Keep H1 as unmodified reference and all enable bits unchanged.

## 4. Exact prepared stages (each needs its own phrase)

| Stage | State transition | Payload (8 B) | Full-block SHA-256 | Exact confirmation phrase |
|---|---|---|---|---|
| W1 | S0→A1 lower word0 420→100 | `64003800f4010001` | `3a67d72c70fe89f28eb3392251cfa64bf98013fba85cac2293ca66d674654930` | `CONFIRM TEST-015 W1 block=2 record=0x23 r35_w0=100` |
| W2 | A1→B restore baseline 100→420 | `a4013800f4010001` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` | `CONFIRM TEST-015 W2 block=2 record=0x23 r35_w0=420` |
| W3 | B→A2 repeat lower 420→100 (optional repeat) | `64003800f4010001` | `3a67d72c70fe89f28eb3392251cfa64bf98013fba85cac2293ca66d674654930` | `CONFIRM TEST-015 W3 block=2 record=0x23 r35_w0=100` |
| W4 | A2→S4 final restore 100→420 | `a4013800f4010001` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` | `CONFIRM TEST-015 W4 block=2 record=0x23 r35_w0=420` |

Minimal stop path: W1 → measure A1 → **W2 restore baseline**; W3/W4 are
prepared for A/B/A repeat only if the operator chooses to repeat. No stage
runs automatically or in batch.

### Exact USB A1 frames and diffs

- **W1** `77 77 77 EE A1 01 00 04 02 23 00 00 08 00 64 00 38 00 F4 01 00 01 25 AA`
  - Diffs: `0x118 A4→64`, `0x119 01→00` (offsets 280,281 only).
- **W2** `77 77 77 EE A1 01 00 04 02 23 00 00 08 00 A4 01 38 00 F4 01 00 01 E4 AA`
  - Diffs: `0x118 64→A4`, `0x119 00→01`; restores byte-exact baseline.
- **W3** same TX frame as W1; diffs `A4→64`, `01→00`.
- **W4** same TX frame as W2; diffs `64→A4`, `00→01`; restores baseline.

Expected ACK for every stage:
`77 77 77 EE 51 01 00 04 02 23 00 00 00 00 75 AA` — type `81`, address 1,
slot 0, group 4, opcode 2, block 2, record/selector 35 (`0x23`), echo `0000`.
After W1/W3 expect readback r35 `64003800f4010001`, r31
`0100580200000006`, H1 SHA unchanged, full block SHA
`3a67d72c...654930`. After W2/W4 expect r35 `a4013800f4010001`, full SHA
`b5bd743a...a9165f`, r31 unchanged, H1 unchanged. `persisted_verified=false`.

## 5. Dry-run and tooling (already completed, no write)

- Script local `/home/xdien/workspaces/zac009-eq-runtime-20261226/test-015-limiter-threshold.py`;
  uploaded to remote `phase2-readonly/test-015-limiter-threshold.py`;
  `py_compile` OK, no TEST-014/raw200 constants left. Four stages offline
  verified (`final_eq_baseline=true`), frame/SHA/diff invariants pass.
- Read-only dry-run `w1 --backup runs/test015-prep-b02-20261227T012727Z`
  against live bench returned `status=dry_run`, `writes_sent=0`,
  `write_attempted=false`, old SHA `b5bd743a...a9165f`, expected new SHA
  `3a67d72c...654930`, frame `... 64 ... 25 AA`, phrase exactly as above.
  **No hardware write performed.**
- Write gates remain: explicit `--execute`, exact typed phrase, predecessor
  SHA/r35/r31 match, H1 baseline check, ACK/readback/SHA verification.
  No retries, scanning, batching or power cycling.

## 6. Operator measurement checklist (after each approved write)

1. Before W1, confirm bench volume ≤80% and amplifier still at baseline;
   do not change volume beyond 80%.
2. After W1 approved/verified, measure H1 and H3 mVpp at **40%, 60%, 80%**
   source volume with 1 kHz Optical Left sine, CH1 H1 RCA, CH2 H3 RCA.
   Record exact Oscilloscope mVpp; do not relabel readings.
3. Always restore with W2 (separate phrase) before any unrelated work.
4. Optionally repeat A2 via W3 and restore via W4 for A/B/A if repeatability
   check is desired; otherwise stop at W2 restored baseline.
5. Archive all values; report whether independent H3 limiting appeared and
   preserve that raw thresholds/scale remain HYPOTHESIS unless observed.

## 7. Execution log

### W1 — S0→A1 verified (2026-12-27 ~01:29Z)

- Pre-write dry-run matched baseline SHA `b5bd743a...a9165f`, r35
  `a4013800f4010001`, `writes_sent=0`.
- Operator phrase: `CONFIRM TEST-015 W1 block=2 record=0x23 r35_w0=100`.
- TX frame: `77 77 77 EE A1 01 00 04 02 23 00 00 08 00 64 00 38 00 F4 01 00 01 25 AA`.
- ACK: type `81`, address 1, slot 0, group 4, opcode 2, block 2,
  record/selector 35 (`0x23`), echo `0000`; `ack_ok=true`.
- Readback: r35 `64003800f4010001`, r31 `0100580200000006`, full block SHA
  `3a67d72c70fe89f28eb3392251cfa64bf98013fba85cac2293ca66d674654930`;
  `readback_verified=true`, `writes_sent=1`, `h1_unchanged=true`,
  `persisted_verified=false`.
- Diffs only `0x118 A4→64`, `0x119 01→00`.
- Post-write backups: `runs/post-t015-w1-b02-20261227T012952Z`,
  `runs/post-t015-w1-b00-20261227T012952Z` (copied local).
- Bench is now **A1 raw100**. Measure H1/H3 mVpp at **40%, 60%, 80%**, then
  restore with W2 using separate phrase. No further write performed.

### W2 — A1→B baseline restore verified (2026-12-27 ~01:41Z)

- Read-only dry-run matched active A1 `64003800f4010001` and expected restore
  baseline `a4013800f4010001`, `writes_sent=0`.
- Operator phrase: `CONFIRM TEST-015 W2 block=2 record=0x23 r35_w0=420`.
- TX frame: `77 77 77 EE A1 01 00 04 02 23 00 00 08 00 A4 01 38 00 F4 01 00 01 E4 AA`.
- ACK: type `81`, address 1, slot 0, group 4, opcode 2, block 2,
  record/selector 35, echo `0000`; `ack_ok=true`.
- Readback: r35 `a4013800f4010001`, r31 `0100580200000006`, full block SHA
  `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`;
  `readback_verified=true`, `writes_sent=1`, `h1_unchanged=true`,
  `persisted_verified=false`.
- Diffs only `0x118 64→A4`, `0x119 00→01`. Post-write backups
  `runs/post-t015-w2-b02-20261227T014147Z` / `b00-20261227T014147Z`;
  independent local audit: `diff=[]` vs S0, SHA matches baseline, H1 unchanged.
- TEST-015 closed at baseline; no W3/W4 repeat executed.
