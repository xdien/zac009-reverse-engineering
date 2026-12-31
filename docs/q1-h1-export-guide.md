# Q1 — H1 read-only export guide (15 blocks)

Status: **audited real-capture tooling implemented and mock-tested
offline; real-device run AUTHORIZED (read-only) by the owner directive
2026-12-31, awaiting device attachment and capture execution.** H1 is a
*read-only* interrogation of the ZAC-009. It never writes, synthesises,
or “completes” missing data. The owner directive
`Q1_Finalization__Q2_Readi.txt` authorizes the formal 15-block read-only
export when the device is available; nothing in this guide authorizes
writes, firmware actions, or H2.

## What H1 is

One coherent read of the verified block list, slot 0 (evidence:
`python-zac009/zac009/export.py::export_banks` over
`zac009.client.BANKS`; tracked manifest `python-zac009/export-01/manifest.json`):

| Group | Blocks | Size each | Live base |
|---|---|---|---|
| `0x03` (Bank03) | 0–4 (5 blocks) | 288 B | `0x20000806` |
| `0x04` (Bank04 = H1–H10 channels) | 0–9 (10 blocks) | 296 B | `0x20000DA6` |

Total: **15 blocks**. Semantics mirror `export_banks`: one version read,
blocks read in order, first failure stops the sweep, remaining blocks are
`not_attempted`, nothing is synthesised.

## How to run it (offline/simulator — verified paths)

GUI (packaged app): connect the **Simulator**, open **Presets / Backup**
(or **Diagnostics**) → save the H1 export. The file is written locally;
loading presets/exports never writes to hardware.

CLI helper (same read-only session over embedded fixtures):

```bash
cargo run -p zac009-qtbridge --bin zac_h1_export -- /tmp/h1.json
# or from a built workspace: zac_h1_export [output.json]

# Formal real-device capture (owner-authorized; see runbook):
cargo run --release -p zac009-qtbridge --bin zac_h1_real_capture -- ./h1-real-export.json --audit ./h1-real-audit.json
# equivalent: zac_h1_export --real ./h1-real-export.json --audit ./h1-real-audit.json
```

Bridge API: `zac_q1_export_h1_json()` (alias `zac_q0_export_h1_json()`);
Rust: `zac009_qtbridge::export01::{verified_export_blocks, read_verified_export, export_document}`
(see [`architecture/q1-01-audit-response.md`](architecture/q1-01-audit-response.md) §4).

## Document schema (`zac009-h1-export-v1`, schema 1)

Top level: `export_schema_version`, `schema`, `kind:"read_only_h1_export"`,
`status` (`complete` | `partial` | `invalid`), `complete`, `mode`,
`simulated`, `source`, `firmware`, `firmware_version_ascii`,
`version_read`, `slot:0`, `snapshot_generation`, `started_utc` /
`finished_utc` (+ unix-ms), `blocks_total`, `blocks_ok`,
`read_only:true`, `write_policy:"read_only"`, `evidence` block, `notes[]`.

Per block: `bank_group` (`"03"`|`"04"`), `bank`, `index`, `block`,
`expected_size`, `live_ram_address`, `channel` (`"Hn"`|`null`),
`actual_size`, `sha256`, `hex`, `status`
(`ok`|`failed`|`not_attempted`), `error?`, `reason?`.
Plus `channels`: decoded H1–H10 including the nominal response view.

Status rules: `complete` ⇔ all 15 blocks read ok; `partial` ⇔ ≥1 ok then
a failure; `invalid` ⇔ nothing read (e.g. disconnected ⇒ all
`not_attempted`).

Evidence honesty (always in the document):

```jsonc
"evidence": {
  "ack_verified": false,
  "ram_readback_verified": false,   // true only when complete
  "dsp_effect_verified": false,
  "persisted_verified": false
}
```

ACK ≠ RAM readback ≠ measured audio effect ≠ verified EEPROM persistence;
only `ram_readback_verified` can ever become true from an export, and only
for that read.

## What is compared (owner H1 run)

1. **Raw vs decoded:** per-block SHA-256 + hex in the export vs the decoded
   channel values the GUI shows (Tuning view, same snapshot generation).
2. **GUI vs CLI:** export saved from the GUI and from the CLI over the same
   coherent snapshot must agree block-for-block (generation + hashes). If
   captures are from different snapshots, differences are expected and
   must be labelled non-coherent — never “merged” into a fake whole.
3. **Channel identity:** H9, H10 and at least one main channel (H1–H8):
   raw block → decoded PEQ/crossover/gain → plotted nominal traces. This
   resolves whether real-device graphs legitimately match (as the tracked
   fixture’s H9≡H10 does) or differ.
4. **Coherence:** all blocks carry the same `snapshot_generation`;
   truncated/partial files are rejected as evidence.

## Partial / invalid handling

- First read failure stops the sweep; the failing block is `failed` with
  its error, the rest are `not_attempted` — preserved verbatim.
- `partial`/`invalid` exports are still valid *evidence of what happened*;
  they are not complete captures and must not be presented as such.
- Missing blocks are never filled from fixtures, presets, or other reads.

## Real-device H1 (read-only; owner-authorized by 2026-12-31 directive)

Headless formal capture (preferred for the validation record):
`zac_h1_real_capture` (or `zac_h1_export --real`) enumerates exactly one
`0483:5750` Linux hidraw device, opens it read-only
(`WritePolicy::ReadOnly`), requires firmware `MLPH-EV1.03`, audits every
outgoing frame at the application layer (non-`A2` frames are refused
before forwarding; any attempt fails the run nonzero), exports the same
15 blocks in the unchanged schema above, and writes a companion
`zac009-h1-outbound-audit-v1` JSON proving zero `A1` frames. There is no
simulator fallback. Full Gentoo runbook (build, `strace`, `sha256sum`,
15/15 + raw-vs-decoded verification): [`q1-h1-real-validation-runbook.md`](q1-h1-real-validation-runbook.md).
Default CLI behaviour without `--real` remains offline simulator-only.

Prerequisites: stable DSP power, least-privilege udev for `0483:5750`
([`q1-gentoo-acceptance.md`](q1-gentoo-acceptance.md) §2), and the
owner's read-only authorization (provided by
`Q1_Finalization__Q2_Readi.txt`, 2026-12-31, for the formal 15-block
H1 export when the device is available). Then: select REAL in the app,
confirm firmware `MLPH-EV1.03`, save the H1 export, and run the
comparisons above. Stop and unplug on any unexpected behaviour. No
configuration write is part of H1; H2 remains `NOT_REQUESTED`
(`E_H2_NOT_REQUESTED`).

Current status line: **H1 real-device: AUTHORIZED (read-only) · 0/15
captured** (device not attached at the 2026-12-31 checks; audited
real-capture tooling ready and mock-tested offline; simulator export
complete and tested offline; real-device evidence pending).
