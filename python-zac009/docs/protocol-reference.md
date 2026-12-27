# ZAC-009 Core SDK v0.1 — Protocol Reference (updated)

This reference describes the protocol surface implemented by the Core SDK v0.1
(`zac009/core.py`, `zac009/client.py`, `zac009/frame.py`, `zac009/hidraw.py`,
`zac009_sdk/`). It supersedes the earlier reconstruction notes only for the
fields and commands listed here; the static evidence files remain the primary
source for firmware addresses:

- `python-zac009/EVIDENCE.md` — pinned firmware evidence for the read-only
  paths, framing, XOR and report padding.
- `report/protocol.md` and `security-deliverables/protocol.md` — static USB HID
  reconstruction (sync, fields, collector, reply builder, `09/04` version).
- `test-001-report.md` … `test-009-report.md` — hardware runs on one bench unit
  (HID `0483:5750`, serial `497521743638`, firmware `MLPH-EV1.03`).
- `python-zac009/docs/experimental-evidence-summary.md` — consolidated evidence
  summary with provenance and limits.
- `python-zac009/docs/field-evidence-matrix.md` — per-field evidence matrix.

Evidence vocabulary (enforced by `zac009.core.EVIDENCE_LEVELS`):

| Level | Meaning |
|---|---|
| `VERIFIED_STATIC` | Proven from the firmware image or the peer application's own code. |
| `VERIFIED_RUNTIME` | Bench-verified on the reference unit, only for the tested values/output/conditions. |
| `INFERRED` | Derived from experiment or data; strong but not exact. |
| `UNKNOWN` | No verified meaning; bytes are preserved and never written by Core SDK v0.1. |

Legacy `zac009_sdk.metadata` confidence values (`verified-static`,
`unverified-data`, `unverified-peer`) are unchanged and never upgraded by the
spec-facing facade.

---

## 1. USB HID transport

| Property | Value |
|---|---|
| VID:PID | `0483:5750` |
| `bcdDevice` | `0x0200` |
| Strings | manufacturer/product `Audio_Equipment`, serial string index 3 |
| Interface | one HID interface, 64-byte interrupt OUT `0x01` and IN `0x82`, interval 1 |
| Report ID | none on the wire (64 data bytes per report) |
| App firmware version | `MLPH-EV1.03` (11 ASCII bytes at `0x08008000`, returned by `A2/09/04`) |

`zac009/hidraw.py` discovers `/sys/class/hidraw` nodes by VID/PID, `bcdDevice`,
string descriptors, interface/endpoint descriptors and the 33-byte report
descriptor, and requires an exact `--serial` match when several devices match.
`zac009_sdk.mock_dsp.MockDsp` + `MockTransport` implement the same transport
protocol in memory for offline tests and examples; the offline suite never
opens `/dev/hidraw*`, UART or any device.

A transaction uses one monotonic deadline for send and receive, allows one
request in flight, validates response type/echo/length/XOR/terminator/padding
and never retries a write after a timeout or malformed reply.

---

## 2. Long frame

All Core SDK commands use the long HID frame (`N + 16` bytes plus zero padding
to the 64-byte report boundary):

| Offset | Size | Field |
|---|---:|---|
| 0–3 | 4 | Sync `77 77 77 EE` |
| 4 | 1 | Type: `A1` write/control, `A2` query/operation; replies `51` ACK, `53` data/status, `52` validation error |
| 5 | 1 | Logical device address (default `01`; no probing in Core SDK) |
| 6 | 1 | Slot / preset (only slot `00` is allowed by Core SDK) |
| 7 | 1 | Group (`09` globals/version, `04` Bank04 live preset, `03` Bank03 diagnostic read) |
| 8 | 1 | Index: group `09` subcommand (`02` G0, `04` version, `05` G1, `06` G2); groups `03/04` block `00..09` for Bank04 |
| 9 | 1 | Selector: `00` for globals/version, `77` for Bank block reads, record index `00..24` for `A1/04` record writes |
| 10–11 | 2 | Echo/echo pair (`00 00` in Core SDK requests) |
| 12–13 | 2 | Payload length `N`, uint16 little-endian |
| 14…13+N | N | Payload |
| 14+N | 1 | XOR over bytes `[4, 14+N)` |
| 15+N | 1 | Terminator `AA` |

For group `04` writes (`A1/04/<block>/<record>`) the block is byte 8 (`index`)
and the record is byte 9 (`selector`). For `A2/04/<block>` reads the block is
byte 8 and selector byte 9 is `77`. Group `09` requests put the subcommand in
byte 8 and selector `00` in byte 9.

Response rules enforced by `zac009/frame.py` + `zac009/client.py`:

- Reply type `51` (ACK) must echo request bytes 5–11, have length 0, correct
  XOR, terminator `AA`, and zero padding in the final report.
- Reply type `53` must echo bytes 5–11, carry the exact expected payload length,
  correct XOR/`AA`, and zero final-report padding.
- A single 64-byte report carries a response up to 48 payload bytes; Bank04
  blocks (`N=296`) span 5 reports (4 full + final 56-byte frame + 8 zero bytes).
- Nonzero padding, wrong echo, wrong type, bad XOR, truncated or over-long
  frames raise `ProtocolError` and fault the session; there is no resync.

Example version request/response (`tests/version_fixture.json`, owner-reported
live payload match; static origin `security-deliverables/evidence/fixtures.json`):

```
TX  77 77 77 EE A2 01 00 09 04 00 00 00 00 00 AE AA (zero padding to 64 B)
RX  77 77 77 EE 53 01 00 09 04 00 00 00 0B 00 4D 4C 50 48 2D 45 56 31 2E 30 33 6F AA ...
                                                 M  L  P  H  -  E  V  1  .  0  3
```

---

## 3. Commands used by Core SDK v0.1

### 3.1 Read commands (session starts with version verification)

| Purpose | Request shape | Reply |
|---|---|---|
| Version | `A2 slot=00 group=09 index=04 selector=00 N=0` | `53`, 11 bytes `MLPH-EV1.03` |
| G0 | `A2 slot=00 group=09 index=02 selector=00 N=0` | `53`, 8 bytes |
| G1 | `A2 slot=00 group=09 index=05 selector=00 N=0` | `53`, 8 bytes |
| G2 | `A2 slot=00 group=09 index=06 selector=00 N=0` | `53`, 8 bytes |
| Bank04 block | `A2 slot=00 group=04 index=<block 0..9> selector=77 N=0` | `53`, 296 bytes |
| Bank03 block (diagnostic only) | `A2 slot=00 group=03 index=<block 0..4> selector=77 N=0` | `53`, 288 bytes |

`ReadOnlyClient` allows only these current slot-0 RAM paths after version
verification (`MLPH-EV1.03`). Bank03 is read raw and is explicitly excluded
from audio control (`diagnostic_read_bank03_raw`, no write API, group-3 writes
rejected by `SafetyLayer`).

### 3.2 Write commands

| Purpose | Request shape | Status |
|---|---|---|
| Record write | `A1 slot=00 group=04 index=<block 0..9> selector=<record 0..36> N=8` + 8-byte payload | VERIFIED_RUNTIME for r31/r32/r33/r19 as tested; general path static-verified, including the record `0x24`/r36 path (RAM-only, not forwarded to the peer; no committed bench report writes record `0x24`); `SafetyLayer` gates it |
| G1 master volume write | `A1 slot=00 group=09 index=05 selector=00 N=8` + 8-byte G1 | VERIFIED_RUNTIME via TEST-009 (H8, raw 66/60/54/48/42); **not exposed** by Core SDK v0.1 write API/CLI |
| G0 mode/source write (`A1/09/02`) | `A1 slot=00 group=09 index=02 ...` | **Not exposed** in Core SDK v0.1 |
| Factory reset / firmware update | — | **Not implemented / forbidden** in Core SDK v0.1 |

`A1/04/<block>/<record>` examples verified in the bench reports (ACK echoes
`01 00 04 <block> <record> 00 00`, length 0, XOR over bytes 4..21):

```
r31 gain (TEST-006 G1, H8 block 7 record 0x1F, raw 600->570):
77 77 77 EE A1 01 00 04 07 1F 00 00 08 00 01 00 3A 02 00 00 00 06 <xor> AA

r32 crossover (TEST-002, H8 block 7 record 0x20, HPF 60->1000 Hz):
77 77 77 EE A1 01 00 04 07 20 00 00 08 00 E8 03 00 01 80 3E 00 01 DE AA

r33 routing (TEST-004 lane 0, H8 block 7 record 0x21):
77 77 77 EE A1 01 00 04 07 21 00 00 08 00 64 00 00 00 00 00 00 00 EE AA

G1 master volume (TEST-009 G1, raw 66->60):
77 77 77 EE A1 01 00 09 05 00 00 00 08 00 3C 00 19 00 00 32 01 00 B2 AA
```

XOR is computed over bytes `[4, 14+N)` (header after sync, echo, length and
payload); the terminator `AA` and the sync are not included.

### 3.3 Persistence / slot 0 caveat

Writes to slot 0 may be flushed to EEPROM asynchronously by the firmware. A
RAM readback proves the live RAM/preset state only; `persisted_verified` is
always `False` and `persistence_note` states the caveat. Never describe a
slot-0 write as RAM-only or as fully non-persistent; power loss before the
EEPROM flush may lose the change.

---

## 4. Bank 04 record layout (296 bytes = 37 records × 8 bytes)

Bank04 holds 10 blocks (one per output, `block 0..9`) of 296 bytes = 37
8-byte records `r00..r36`. Each record is written/read raw as 8 bytes; the MCU
copies bytes verbatim, so read-modify-write is mandatory to preserve unknown
fields.

| Records | Offset | Meaning (Core SDK v0.1 evidence) |
|---|---|---|
| `r00..r30` | `0x000..0x0F7` | 31-band parametric EQ (8 bytes each): `+0..1` frequency raw u16 LE Hz (function `VERIFIED_RUNTIME` on H3 block2 r17 for tested 775/1250 Hz only; encoding `INFERRED`), `+2..3` gain u16 LE (function `VERIFIED_RUNTIME` on H3 r17 for tested raw 593/540; `db = raw*0.1 − 60` `INFERRED`), `+4..5` bandwidth/Q word (function `VERIFIED_RUNTIME` on H3 r17 for raw 112/224; octave candidate `oct = raw*0.01 + 0.05` `INFERRED`/hypothesis strongly supported; direct `Q=raw/100` contradicted), `+6..7` preserve (`UNKNOWN`) |
| `r31` | `0x0F8` | per-output control: `+0` enable/mute `0x00`/`0x01` (`VERIFIED_RUNTIME`, TEST-008A); `+1` polarity `0x00` Normal / `0x01` Reverse (`VERIFIED_RUNTIME` H3 only, A/B/A 2026-12-26, other values `UNKNOWN`); `+2..3` gain uint16 LE (`VERIFIED_RUNTIME`, TEST-006, raw 480..600 only); `+4..5` time alignment (`VERIFIED_RUNTIME` on H3 for raw 0/5/10/20; encoding `INFERRED`); `+6` byte semantics `UNKNOWN` (`TEST-011`: no observable amplitude effect; **not** an EQ bypass/enable); `+7` EQ preset index candidate (`UNKNOWN`) |
| `r32` | `0x100` | 6-byte crossover twice: `+0..1` HPF Hz (`VERIFIED_RUNTIME`, TEST-002), `+2` HPF type code (`UNKNOWN`), `+3` HPF filter code (`INFERRED`, TEST-003 user follow-up), `+4..5` LPF Hz (`VERIFIED_RUNTIME`, TEST-001), `+6` LPF type code (`UNKNOWN`), `+7` LPF filter code (`UNKNOWN`). No dB/oct slope claim is made for codes 1 or 3; preserve all code bytes by RMW |
| `r33` | `0x108` | 8-lane routing matrix, lane `0..7`; only `0x00` (off) and `0x64` (on) are accepted by the conservative API (`VERIFIED_RUNTIME`, TEST-004/TEST-005; lane semantics `INFERRED`) |
| `r34` | `0x110` | opaque at the MCU; peer candidate names only (`UNKNOWN`, preserve) |
| `r35` | `0x118` | opaque at the MCU; peer candidate names only (`UNKNOWN`, preserve) |
| `r36` | `0x120` | 8-byte name-string candidate; zero in observed exports (`UNKNOWN`, preserve) |

Bank 03 is a different geometry: 5 blocks × 288 bytes, never sent to the peer
(group 3 serializer returns immediately). Core SDK treats it as read-only raw
diagnostic data and does not assign field meaning.

---

## 5. Globals G0/G1/G2 (24 bytes)

Read as three consecutive 8-byte blocks: G0 via `A2/09/02`, G1 via `A2/09/05`,
G2 via `A2/09/06`. EEPROM/RAM addresses: G0 `0x390` / `0x200019D8`, G1 `0x398`
/ `0x200019E0`, G2 `0x3A0` / `0x200019E8`. The 50-byte blob at EEPROM `0x355`
is not G2.

| Block | Byte | Field / evidence |
|---|---|---|
| G0 | 0 | Mode/source candidate (`UNKNOWN` official names; factory default `0x04` is `VERIFIED_STATIC`; bench observed `0x02` with Bluetooth connected and `0x04` with Bluetooth off — correlation only) |
| G0 | 1 | `UNKNOWN` (preserve) |
| G0 | 2 | Flags byte (`VERIFIED_STATIC`): bit0 boot/restore, bit1 mirrors peer DSP status (`status & 0x30`); not a fixed config value |
| G0 | 3 | `UNKNOWN` (preserve) |
| G0 | 4–7 | `UNKNOWN` (preserve) |
| G1 | 0–1 | Master Volume u16 LE (`VERIFIED_RUNTIME`, TEST-009, H8, raw 48..66, raw 66 = 0 dB reference) |
| G1 | 2, 3–4, 5, 7 | `UNKNOWN` (preserve) |
| G1 | 6 | Gate (`VERIFIED_STATIC`): while `0` the USART2 serializer forces G1 byte0 to 0 (mute); never write it |
| G2 | 0–7 | `UNKNOWN`; no MCU consumer, data-based only |

The USB write path for G1 (`A1/09/05`) clamps nothing — the legal range is a
client-side rule from the panel's own bound (0..66). Core SDK v0.1 only exposes
G1/globals read-only (`ZAC009.read_globals()`, `ZAC009.master_volume()`,
`ZAC009.source.read_raw()` / `get_status()`); no global write API exists.

---

## 6. Parameter codecs

| Field | Codec | Verified condition |
|---|---|---|
| Output enable `r31+0` | `0x00` disabled/muted, `0x01` enabled | TEST-008A H8 only; other values `UNKNOWN` |
| Output polarity `r31+1` | `0x00` Normal, `0x01` Reverse (waveform inversion); whole byte, no bit mask | H3 only, A/B/A 2026-12-26: write 0→1 ACK/readback verified, operator observed waveform inversion and 1 kHz sine burst H1/H3 simultaneously with opposite polarity, no additional delay observable at current scope resolution; restore 0 verified; other values/outputs, continuous phase/degree, EEPROM persistence `UNKNOWN`; no quantitative phase/amplitude measurement claimed |
| Output gain `r31+2..3` | u16 LE, `raw = round(600 + gain_db * 10)`, `gain_db = (raw - 600) / 10` | TEST-006 H8, raw 480..600 (−12.0..0.0 dB), deviation < 0.1 dB; raw > 600, raw < 480 and other outputs `UNKNOWN`/rejected |
| Master Volume `G1[0..1]` | u16 LE, approximation `gain_db = raw - 66` | TEST-009 H8, raw 66/60/54/48 measured; absolute deviation up to 0.32 dB at raw 48; per-step slope deviation ≤ 0.06 dB/step; whole range, raw < 48, raw > 66, all-output effect `UNKNOWN` |
| Crossover `r32+0..1` / `+4..5` | HPF/LPF frequency uint16 LE Hz, 1..20000 | TEST-002 (HPF 60/1000 Hz), TEST-001 (LPF 16000/100 Hz), H8 only; filter-code bytes `+2/+3/+6/+7` preserved by RMW; no dB/oct claim |
| Routing `r33` | 8 lanes, each `0x00` or `0x64` | TEST-004/TEST-005 H8; other byte values rejected by the conservative API; lane semantics `INFERRED` |
| PEQ `r00..r30` | `+0..1` frequency raw u16 LE Hz (`INFERRED`; transport `0..65535` is NOT a hardware range; documented/static candidate `20..20000` Hz); `+2..3` gain u16 LE `gain_db = raw*0.1 − 60.0` (`INFERRED`; software raw 0..1200); `+4..5` bandwidth octave candidate `oct = raw*0.01 + 0.05` (`INFERRED`/`HYPOTHESIS_STRONGLY_SUPPORTED`; raw 112→1.17 Oct, 224→2.29 Oct; direct `Q=raw/100` contradicted); `+6..7` preserve | Functionality `VERIFIED_RUNTIME` on **H3 Bank04 block2 record r17 only** for tested values: freq raw 775/1250 Hz (TEST-013, RMS residual 0.2882 dB vs nominal model), gain raw 593/540 (TEST-010/012/013), bandwidth raw 112/224 (TEST-012, octave nominal RMS 0.0882 dB vs direct-Q 2.9070 dB). All 310 bands/channels not independently verified; exact formulas/full ranges not calibrated; `r31[6]` is NOT an EQ bypass/enable (TEST-011 no observable amplitude change; semantics `UNKNOWN`); pad `UNKNOWN`; `persisted_verified=false` |

Indexing convention (single normalization point `normalize_channel`):

- Public channel: `1..10` or `'H1'..'H10'` → internal Bank04 block `0..9`
  (`public - 1`). `0`, `11+`, `'H0'`, `'H11'`, bools, floats and internal
  block index `10` are rejected everywhere.
- Routing lane: `0..7`.
- EQ band / record: `0..30` (`r00..r30`).
- Record: `0..36` (`r00..r36`).

---

## 7. Safety and validation rules (Core SDK v0.1)

- `validate_write_target`: group `4` only, slot `0`, block `0..9`, record
  `0..36`, payload exactly 8 bytes; Bank03 (`group 3`) raises
  `Bank03ControlError`.
- `validate_payload_policy`: `r33` accepts only `0x00`/`0x64` in conservative
  mode; other values require explicit experimental flags.
- Range validation before serialization: output gain verified window raw
  `480..600`, HPF/LPF `1..20000` integer Hz, routing lanes `0..7` unique, EQ
  band `0..30`, PEQ freq `20..20000` Hz static candidate integer (runtime-verified
  only 775/1250 Hz on H3 r17), PEQ gain raw `0..1200`, PEQ bandwidth raw
  `0..1000` sanity (not verified hardware ranges); out-of-window values raise
  `ValidationError` before any I/O.
- Read-modify-write: every setter reads the current 8-byte record, patches only
  the target field bytes and copies every other byte (time alignment and polarity
  preserve each other, EQ on/preset, filter codes, EQ pad `+6..7`, r34..r36).
- Dry-run by default at both Python (`dry_run=True`) and CLI (no `--apply`):
  the planned byte diff is returned and no write frame is sent.
- Real write requires `dry_run=False` **and** `confirm=True` in Python, plus
  `experimental=True` and `risk_acknowledged=True` on the `ZAC009` instance;
  the CLI requires `--apply` **and** `--confirm` (or a TTY `APPLY` prompt).
- `SafetyLayer` reads a full Bank04 + globals backup, asserts the baseline,
  writes once, reads back the whole block and requires the diff to be confined
  to the target record; unexpected diffs trigger recovery/rollback handling.
- Rollback verifies backup integrity, compares the backup firmware version with
  the live device version, restores differing records and verifies final diff
  zero; the CLI rollback is dry-run by default and requires confirmation.
- No factory reset, firmware update, mode switch, source switch, global write
  or Bank03 write path exists in Core SDK v0.1.

---

## 8. What changed relative to earlier notes

- Bank04 records are **37 × 8 bytes** (`r00..r36`), not 31 × 12 bytes.
- `r32` is `[u16 HPF Hz][u8 type][u8 slope][u16 LPF Hz][u8 type][u8 slope]` — not
  4 × u16; the frequency words are bench-verified on H8, code bytes remain
  `INFERRED`/`UNKNOWN`.
- `r31+1` is binary polarity verified `VERIFIED_RUNTIME` on H3: `0x00` Normal
  / `0x01` Reverse (waveform inversion; other values `UNKNOWN`); `r31+6` has
  `UNKNOWN` semantics (TEST-011 showed no observable amplitude change; **not**
  implemented or claimed as EQ bypass/enable) and `r31+7` is an EQ preset index
  candidate (peer label only); `r31+0` is the runtime-verified enable/mute byte,
  `r31+2..3` the runtime-verified gain word, and `r31+4..5` runtime-verified Time
  Alignment on H3 for tested values.
- PEQ `r00..r30` encodings were corrected to the evidence-supported candidates:
  gain `raw*0.1 − 60` dB; bandwidth octave candidate `raw*0.01 + 0.05` (not
  direct `Q=raw/100`). Functionality is runtime-verified only on H3 Bank04
  block2 r17 for tested values (freq 775/1250, gain raw 593/540, bandwidth raw
  112/224); all 310 bands/channels are not independently verified. `r31[6]` is
  not treated as an EQ bypass. An offline nominal response calculator
  (`zac009_sdk.peq_response`) uses RBJ peaking EQ with
  `Q = sqrt(2**N)/(2**N − 1)` and assumed `fs=48000` Hz.
- G1 master volume is writable over USB via `A1/09/05` in dedicated bench tests
  (TEST-009) but is **read-only in Core SDK v0.1**; G0 mode/source writes and
  source switching are intentionally not exposed.
