# Q1 — H1 formal real-device validation runbook (read-only)

Status: **tooling ready and mock-tested offline; hardware run AUTHORIZED
(read-only) by the owner directive 2026-12-31 — 0/15 captured, pending
device attachment.** This runbook prepares
(but does not execute) the formal 15-block read-only H1 capture against the
real ZAC-009. H1 never writes: every outgoing frame is an `A2` query, and
the capture fails closed (nonzero exit, `audit_passed:false`) if any
non-`A2`/write-kind (`A1`) frame is attempted. H2 remains `NOT_REQUESTED`
and is not part of this run.

Device availability note: at preparation time the physical ZAC-009 was not
attached and no `/dev/hidraw*` node was opened. Execute the steps below
only after the owner attaches the device and explicitly starts the run.

## What this proves (and what it does not)

- Proves: one coherent read-only read of the verified 15 blocks (group
  `0x03` x5 at 288 B, group `0x04` x10 at 296 B, slot 0), raw hex +
  per-block SHA-256, decoded channel values, firmware `MLPH-EV1.03`, and
  an application-layer audit showing every outgoing frame was `A2`
  (zero `A1` attempted, zero reports refused).
- Does **not** prove ACK, measured DSP/audio effect, or EEPROM
  persistence. Those remain distinct, unverified states
  (`ack_verified`/`dsp_effect_verified`/`persisted_verified` stay
  `false`; `ram_readback_verified` is true only for a `complete` export).

## Prerequisites (Gentoo)

1. Stable DSP power; USB cable connected; device enumerated:

   ```bash
   lsusb -d 0483:5750            # discovery only; opens nothing
   ls -l /dev/hidraw*
   ```

2. Least-privilege udev for `0483:5750` (see
   [`q1-gentoo-acceptance.md`](q1-gentoo-acceptance.md) §2) applied, then:

   ```bash
   udevadm info -a -n /dev/hidrawX | grep -E 'idVendor|idProduct|bcdDevice|product|bInterfaceNumber'
   stat -c '%A %U:%G %n' /dev/hidrawX
   ```

   Expected: VID `0483`, PID `5750`, interface `0`, 64-byte reports.
   Exactly one matching device must exist; the capture tool refuses
   zero or multiple matches and never guesses.

3. `/usr/bin/strace` present (Gentoo base install). Verify:

   ```bash
   command -v strace && strace -V | head -1
   ```

## Build

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release -p zac009-qtbridge --bin zac_h1_real_capture --bin zac_h1_export
# binaries: target/release/zac_h1_real_capture, target/release/zac_h1_export
```

Offline sanity before touching hardware (simulator, opens nothing):

```bash
cargo run -p zac009-qtbridge --bin zac_h1_export -- /tmp/h1-simulator-check.json
# expect: schema zac009-h1-export-v1, 15/15 blocks ok, mode "simulator"
```

## Formal run (owner attached the device; explicit go)

Run A — plain capture. Outputs land in the current directory (use an
empty, dated evidence directory):

```bash
mkdir -p ~/h1-evidence-$(date +%Y%m%d)
cd ~/h1-evidence-$(date +%Y%m%d)
strace -f -e trace=write -s 200 -xx \
  ~/workspaces/zac009/target/release/zac_h1_real_capture \
  ./h1-real-export.json \
  --audit ./h1-real-audit.json \
  2> strace.log
echo "exit=$?"
```

`zac_h1_export --real` is equivalent if you prefer the combined CLI:

```bash
strace -f -e trace=write -s 200 -xx \
  ~/workspaces/zac009/target/release/zac_h1_export --real \
  ./h1-real-export.json --audit ./h1-real-audit.json \
  2> strace.log
```

Exit code contract: `0` only when the export is `complete` (15/15) **and**
the audit passed with zero `A1`. Any other outcome (enumeration failure,
firmware gate failure, partial capture, audit refusal) exits nonzero and
must be treated as a failed/absent validation — the files are still
evidence of what happened; never edit them into a “pass”.

## Verify the capture (15/15 completeness + hashes)

```bash
sha256sum h1-real-export.json h1-real-audit.json strace.log

python3 -I - <<'EOF'
import hashlib, json
doc = json.load(open("h1-real-export.json"))
assert doc["schema"] == "zac009-h1-export-v1", doc.get("schema")
assert doc["mode"] == "real" and doc["simulated"] is False
assert doc["firmware"] == "MLPH-EV1.03"
assert doc["status"] == "complete" and doc["complete"] is True, doc["status"]
assert doc["blocks_total"] == 15 and doc["blocks_ok"] == 15
for b in doc["blocks"]:
    assert b["status"] == "ok", b
    raw = bytes.fromhex(b["hex"])
    assert len(raw) == b["actual_size"] == b["expected_size"]
    assert hashlib.sha256(raw).hexdigest() == b["sha256"], b["index"]
print("15/15 complete; every per-block sha256 matches its hex")
audit = json.load(open("h1-real-audit.json"))
assert audit["zero_a1_asserted"] is True and audit["audit_passed"] is True
assert audit["counts"]["frames_write_a1"] == 0
assert audit["counts"]["reports_refused"] == 0
print("audit: zero A1, zero refused;", audit["counts"])
EOF
```

Expected addresses anchor: block 0 (`03/0`) at `0x20000806`, block 5
(`04/0`, H1) at `0x20000DA6`, block 14 (`04/9`, H10) at `0x2000180E`;
sizes 288 B (group 03) and 296 B (group 04). Any `failed` /
`not_attempted` row means the run is **partial evidence**, not a pass.

## Prove zero `A1` frames

Two independent layers:

1. **Application audit** (`h1-real-audit.json`): every outgoing report is
   classified by frame kind before forwarding; `counts.frames_write_a1`
   must be `0`, `counts.reports_refused` must be `0`, and
   `audit_passed`/`zero_a1_asserted` must be `true`. A refusal means the
   frame never reached the device — and the run fails closed.

2. **Kernel trace** (`strace.log`): every `write(...)` to the hidraw fd
   carries a 64-byte HID report whose byte 4 (after the `77 77 77 ee`
   sync) is the frame kind. All must be `0xa2` (query); none may be
   `0xa1` (write):

   ```bash
   grep -E 'write\([0-9]+,' strace.log | head
   # count kinds: extract byte 5 of each written report
   grep -oE 'write\([0-9]+, "[^"]{0,14}' strace.log | grep -oE '.{2}$' | sort | uniq -c
   # expect only:  a2   (plus, if strace annotates escapes, the same kind byte)
   grep -c '\\xa1' strace.log || true   # expect 0 write-kind reports
   ```

   Notes: `strace -xx` renders non-printable bytes as `\xNN`, so the
   kind byte of a query report appears as `\xa2` immediately after
   `\x77\x77\x77\xee`. Filter to the hidraw fd if other writes (stdout
   JSON, logs) appear in the same trace: match the fd number opened for
   `/dev/hidrawN` (`grep 'openat.*hidraw'`).

## Raw-vs-decoded / GUI cross-check

1. Open the same device in the Q1 app (REAL mode), confirm firmware
   `MLPH-EV1.03`, and compare the decoded Tuning view (gain, PEQ,
   crossover per channel) against `channels[]` in the export — same
   snapshot generation semantics; different snapshots may legitimately
   differ and must be labelled non-coherent, never merged.
2. Confirm channel identity for H1 (a main channel), H9 (Sub) and H10
   (Center): raw block hex → `sha256` → decoded values in the export.
3. Save the GUI H1 export over the same coherent read and compare
   block-for-block (generation + hashes) with this CLI capture.

## Failure handling

- `no matching device` / `multiple matching devices`: re-check USB/udev;
  the tool intentionally offers no selection override and no simulator
  fallback.
- `unsupported firmware`: stop; the device is not `MLPH-EV1.03`. Do not
  retry with other tools.
- `partial` export: preserve the files as evidence of the failure point;
  do not present as H1 PASS. Re-run only after the cause is understood.
- Any unexpected device behaviour: stop and unplug. H1 is read-only by
  construction; unexpected behaviour means something outside this tool.

## Post-run record

Record in the task evidence: date/time, Gentoo host, exact command line,
exit code, `sha256sum` of export/audit/strace files, the 15/15 check
output, the zero-A1 counts (audit + strace), and firmware string. Do not
claim H1 hardware PASS from a partial/invalid export.

Current status line: **H1 real-device: AUTHORIZED (read-only) · 0/15
captured** (owner directive 2026-12-31; audited tooling ready and
mock-tested offline; real 15-block export pending device attachment).
