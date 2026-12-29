# ZAC Studio — Phase 5B Bluetooth read-only discovery gate (P5-03)

- **Gate date:** 2026-12-29 (host local `2026-12-29T17:54:48+07:00`,
  UTC `2026-12-29T10:54:48Z`; public-document fetches the same day).
- **Baseline:** `679fc2d` (`docs: start P5-02 mobile UX and P5-03 Bluetooth
  discovery gate`), branch `feat/zac-studio-p5-03`.
- **Scope of this document:** docs-only, read-only research. **No code,
  adapter, pairing, scan, connection, hardware/USB/Bluetooth access,
  device-node, network-install, firmware, store or publish action was
  performed.** Public web fetches were limited to public documentation
  pages; no RF/BT scan and no connection to any device was executed.
- **Authority:** roadmap §9 Phase 5B in
  [zac-studio-development-roadmap.md](zac-studio-development-roadmap.md)
  (§L272–§L280) and §4 + §5.2 of
  [phase-5-mobile-readiness.md](phase-5-mobile-readiness.md) (P5-01).
  Hardware gates **H1/H2/H3 remain NOT_REQUESTED / unauthorized**.

## 1. Scope, safety gate status, and decision rule

- This is the **read-only research gate only**. H3 (Bluetooth hardware) is
  **NOT_REQUESTED and was not executed**: no adapter was listed or powered,
  no scan/connect/pair/write was run against any device, and no pairing
  state was created or altered.
- Decision rule (roadmap §9, restated in P5-01 §4.2):
  *if no control service/protocol evidence emerges, report the blocker and
  stop — do not build a nonfunctional adapter.* A mock-only adapter would
  need separate approval and explicit labelling as having no device
  counterpart; none is approved or written here.
- Bluetooth **audio** is never treated as a control interface, and internal
  MCU↔module UART evidence ( §2.3) is never promoted to a phone/host-facing
  profile without separate evidence.

## 2. Dated repo evidence (searched 2026-12-29; prior reports re-checked)

Search method: `grep -rn -i -E` over the worktree (excluding `.git/`)
for `ATS2825`, `dsp play`, `GATT|BLE|RFCOMM|CoreBluetooth|BluetoothGatt`,
`UUID`, `bluetooth`, `SPP`, and `AT\+`/`USART3|PB11` in the evidence
trees, then direct reading of every hit-bearing source cited below.
Wrapper hits such as ARM `ble` conditional jumps in disassembly listings
(`verified-run/evidence/listing.tsv`, `report/evidence/listing.tsv`)
are instruction mnemonics, not Bluetooth.

### 2.1 "dsp play" / ATS2825 — proves Bluetooth audio only, and only secondarily

Exact repo occurrences of `"dsp play"` (4, all in architecture docs; no
capture log, advertisement dump, or photo is committed):

- [zac-studio-development-roadmap.md](zac-studio-development-roadmap.md):273
  — "Existing ATS2825 advertises audio name "dsp play"; this proves
  Bluetooth audio only."
- [ADR-0005-application-stack.md](ADR-0005-application-stack.md):37–38 —
  "ATS2825 advertising "dsp play" proves Bluetooth audio only, not a
  control interface."
- [phase-5-mobile-readiness.md](phase-5-mobile-readiness.md):41 and :515
  — same claim, cited to roadmap §9 / ADR-0005.

Exact ATS2825-as-audio evidence outside the roadmap lineage:

- [dsp-side-firmware-feasibility-report.md](../../dsp-side-firmware-feasibility-report.md):116
  — board inventory row `| ATS2825 | Bluetooth audio SoC/module |
  Đường âm thanh riêng |` ("separate audio path").

Caution that bounds all of the above: the pinned-evidence rubric states
the part identity itself is **not established** by pinned artifacts —
[`bt-autoswitch-evidence-rubric.md`](../../python-zac009/docs/bt-autoswitch-evidence-rubric.md):374–378
(A1: "No pinned artifact names `ATS2825`… `ATS2825` is a candidate
designation only", falsifier = board photo/schematic/part-marking
capture), echoed at
[`bt-autoswitch-catalogue-b.md`](../../python-zac009/docs/bt-autoswitch-catalogue-b.md):249–254
and CB-U04. So: *if* an ATS2825-class module is fitted, the only repo
evidence attributes an **audio** role and an advertised audio name to
it; its presence as the exact part is itself `UNKNOWN` from pinned
artifacts. Nothing here evidences a control service.

### 2.2 No phone/host-facing BLE GATT, Classic SPP, or vendor control protocol in repo

- **BLE GATT UUIDs / characteristics:** none found. `UUID` hits repo-wide
  are the Rust `uuid` crate in `Cargo.lock` files and future-tense prose
  in P5-01/roadmap. No `BluetoothGatt`, `CoreBluetooth`, service UUID,
  characteristic property, MTU, or pairing/encryption requirement for
  this product exists anywhere in `crates/`, `apps/`, `python-zac009/`,
  or root evidence docs.
- **Bluetooth Classic SPP/RFCOMM:** no RFCOMM channel, SPP UUID, socket,
  or serial-over-BT implementation exists. `RFCOMM` occurs only in
  P5-01 §4.2 as a conditional ("*If* classic SPP/RFCOMM existed…").
- **Vendor control protocol / phone app:** no vendor protocol document,
  app listing, or bridge is evidenced in-repo (searches for
  `phone app|mobile app|tuning app|official app|app store|google play`
  return only roadmap/P5-01 future-work prose).
- **Code posture (absence is deliberate):**
  - `crates/zac009-transport/src/lib.rs`:4–6 — "future BLE/SPP adapters
    must implement their discovered wire framing rather than pretend to
    be USB HID" (design rule, no adapter);
  - `crates/zac009-cli/src/args.rs`:452 and
    `crates/zac009-cli/tests/cli.rs`:161 — `--transport bluetooth` is
    *rejected* by test;
  - `apps/studio/src-tauri/src/messages.rs`:32 — diagnostics string
    `"Bluetooth/mobile transport: not implemented; no control protocol
    is assumed."`;
  - `crates/zac009-analysis/src/auto_ta/acoustic.rs`:315,1756–1758 —
    `bluetooth_path` is an Auto-TA *latency-calibration* refusal flag
    (uncalibrated BT audio path ⇒ refusal), not a transport;
  - `crates/zac009-core/src/evidence.rs`:702–705 — warns *not* to name
    source values `0x02/0x04` as Bluetooth/RCA (bench correlation only).
- **Correction/nuance to P5-01 §4.1:** P5-01 reported "none found" for
  GATT/SPP. Re-search finds internal MCU-side `BLE`/`SPP`-named strings
  (§2.3). Correct statement: **no phone/host-facing GATT service or SPP
  channel is evidenced**; the only BLE/SPP strings in-repo are internal
  STM32 RAM-init/builder artifacts that do not establish an external
  profile (below). P5-01's conclusion (no evidenced control service)
  stands; its inventory line was incomplete.

### 2.3 STM32/internal-UART evidence — context only; do not infer phone control

The STM32 firmware (`MLPH-EV1.03`, `flash_64k.bin`) has **no Bluetooth
stack and no USB BT-state query**: [preset-analysis.md](../../preset-analysis.md):313–323
(§6.5: no BT stack/strings, no USB opcode reads BT state; only PB9
mode GPIO, PB8 input, and USART2 `09/r0` mode forwarding are
firmware-visible; `G0+2` bit1 is DSP-link peer status, not proven BT
state), encoded as `usb_status_query_available: false` in
[`test-all-modes.py`](../../test-all-modes.py):209–232
(`bluetooth_note()`).

What *does* exist is an internal MCU↔external-module link whose peer
identity/roles are `INFERRED`/`UNKNOWN`, never a phone profile:

- **USART3 RX path (verified, internal):** USART3 IRQ39
  `app_vector_55` (`0x08009cd8 → FUN_08007d78(byte, 6)`, tag 6) feeds the
  same 7-byte frame collector as USB tag 0 / USART1 tag 2; a tag-6 frame
  can reach the same `G0[0]` source handlers
  ([`bt-autoswitch-analysis.md`](../../python-zac009/docs/bt-autoswitch-analysis.md):372–411,
  H1; [`reference-index.md`](../../python-zac009/docs/reference-index.md):705–728,
  U3-01..U3-09). Whether PB11 is wired to / driven by an ATS2825 TX line
  is explicitly `UNKNOWN` (no schematic/capture in repo, U3-09).
  Role names `USART1=panel, USART2=DSP, USART3=BT/ATS2825` are working
  labels only (CA-90;
  [`bt-autoswitch-evidence-rubric.md`](../../python-zac009/docs/bt-autoswitch-evidence-rubric.md):277–281).
- **RAM-init `BLE`/`SPP` strings (auxiliary observation, NOT
  `VERIFIED_STATIC`):** `app_init_ram.bin` contains `'BLE=SPP='` +
  5 NUL at `0x20000188` and `'\r\n+SPPDATA=\r\n+GATTDATA=Custom\0'` at
  `0x20000195` (CB-G10;
  [`bt-autoswitch-catalogue-b.md`](../../python-zac009/docs/bt-autoswitch-catalogue-b.md):272–278;
  [`bt-autoswitch-analysis.md`](../../python-zac009/docs/bt-autoswitch-analysis.md):298–303).
  These assert RAM-initial bytes only; no AT literal equals them and no
  function is verified from them.
- **`BLE=`/`SPP=` reply builder is statically unreachable:**
  `FUN_080058c4` copies 4 bytes from `0x20000188` (`'BLE='`) or
  `0x2000018c` (`'SPP='`), appends `'20'` + 2 bytes, and sends 0x1c bytes
  via USART3 — but its only reachable reply tags in this image are
  0/2/6; tags 3/4/5 that would dispatch to it are never produced by any
  collector call site (CB-G13/CB-G19;
  [`bt-autoswitch-catalogue-b.md`](../../python-zac009/docs/bt-autoswitch-catalogue-b.md):279–293).
  A dead/unreachable internal builder naming `BLE`/`SPP` is **not**
  evidence that the fitted module exposes a connectable phone-facing
  GATT service or SPP channel, let alone DSP-control semantics.
- **AT commands go out USART1, not to a phone:** flash strings
  `AT+\n`, `+++`, `+ok`, `AT+RELD\n`, `AT+FASSID\n`, `AT+ENTM\n`,
  `AT+FASSID=\0`, `AT+FTCPTO=300\n`, `AT+FMAXSK=1\n` are sent by
  `FUN_080087fc` over **USART1** (`0x40013800`) from exactly three
  host/peer command-handler call sites, with no autonomous timer
  caller, and a statically dead echo handshake (echo buffer
  `0x20000732` has readers only, never a writer)
  ([`input-source-analysis.md`](../../python-zac009/docs/input-source-analysis.md):416–436,:1442–1450).
  Negative result: none of these literals is a connection/playback/
  status query and none writes `G0[0]`/PB9
  ([`bt-autoswitch-catalogue-b.md`](../../python-zac009/docs/bt-autoswitch-catalogue-b.md):295–301).
  Target identity is unproven — "BT is on USART3" and "AT+ is ATS2825"
  cannot both be assumed (rubric §6.3).

**Stated explicitly:** no BLE GATT service/UUID, no Classic SPP/RFCOMM
channel, and no vendor control protocol/framing for a phone or host is
found in repo/docs/firmware notes. STM32/other-MCU UART evidence above
is internal-link context only.

## 3. Public documentation review (fetched 2026-12-29)

Method note (honesty): several WebSearch snippets asserting ATS2825
module profile lists (dual-mode BT 4.2, A2DP/AVRCP/HFP/HSP/SPP/GATT,
16×22 mm stamp modules, marketplace listings) were **not relied upon**
because direct fetches failed (DNS failure for
`www.atsbluetooth.com/ats2825` and `www.btmoduleblog.com/…`;
AliExpress URL resolved to a 404 error page) and the guessed vendor
datasheet URL 404s (below). Search snippets are leads, not citations;
no chip spec is asserted from them.

| # | Source (fetched 2026-12-29) | What it proves | What it does not prove |
|---|---|---|---|
| P1 | Actions Technology (炬芯科技) official site, `https://www.actionstech.com/` — HTTP 200 retrieved; homepage contains zero `ATS2825` hits. Guessed path `https://www.actions-semi.com/ats2825-datasheet` → 301 to `actionstech.com/ats2825-datasheet` → **404**. | The silicon vendor exists and operates this site today. | Any ATS2825 profile list, datasheet figure, or that this product's module (identity itself `UNKNOWN`, §2.1) exposes SPP/GATT. No primary ATS2825 datasheet was retrieved in this gate. |
| P2 | Android Developers, "Bluetooth permissions" (`https://developer.android.com/develop/connectivity/bluetooth/bt-permissions`) — HTTP 200 retrieved. | Platform API facts used in §4 (SCAN/CONNECT/ADVERTISE split; `neverForLocation`). | Anything about this device. |
| P3 | Android API reference `BluetoothGatt` (`https://developer.android.com/reference/android/bluetooth/BluetoothGatt`) — HTTP 200 retrieved. | Android GATT central APIs exist (API 18+ `BluetoothGatt`/`discoverServices()` after connect). | That a GATT service exists on the ZAC-009. |
| P4 | Apple Developer Documentation landing pages "Core Bluetooth" / "External Accessory" (`https://developer.apple.com/documentation/corebluetooth`, `…/externalaccessory`) — HTTP 200, titles retrieved; body is a JS shell. | The two iOS framework families exist (central/peripheral BLE; MFi-gated accessory protocols). | That this device implements either. |
| P5 | FCC OET search (`https://apps.fcc.gov/oetcf/eas/reports/GenericSearch.cfm`) — curl returned **Access Denied** (Akamai error page); `site:fccid.io CARDA` search returned no results; `CARDA ZAC-009 DSP Bluetooth FCC` / teardown searches returned no filing. | No CARDA/ZAC-009 FCC filing, teardown, or module exhibit was *found by these attempted routes*. | Proof that no filing exists (search-route failure ≠ absence). No grantee/product code was invented or assumed. |
| P6 | Marketplace/vendor-app searches (`"ZAC-009"`, `CARDA DSP app`) — no authoritative product page, manual, or official tuning-app listing was retrieved; one search backend explicitly declined to fabricate results. | No official phone tuning app was *found* by these routes (consistent with, but not proving, absence — cf. P5-01 §4.2 step 1: an official app would imply a control channel; its absence is also evidence). | Proof that no vendor app/protocol exists anywhere. |

**Absence-of-evidence discipline:** "ATS2825 is likely a Bluetooth
audio SoC" is supported only to the extent of the repo inventory (§2.1)
and the unverified-snippet caveat above; this gate fabricates no
spec (version, classes, profiles) for the fitted part. Even if the
silicon family commonly ships SPP/GATT-capable module firmware
(**unverified here**), the *fitted module configuration* determines
what (if anything) is exposed over the air — and for that fitted
configuration there is no primary public evidence of a DSP-control
profile. Absence of evidence in P1/P5/P6 routes is not proof of
absence; it is sufficient, under the §1 decision rule, to withhold
adapter work pending real evidence (§5/§6).

## 4. Per-platform API assessment — conditional on each possible profile

No profile is evidenced (§2, §3); this section is the pre-written
assessment P5-01 required, so a future discovery lands on prepared
ground. Nothing below authorizes implementation.

**If BLE GATT existed** (service/characteristic UUIDs, read/notify/write
properties, MTU/fragmentation to be discovered — never assumed equal to
USB HID frames, ADR-0002):

- *Android (central):* `BluetoothLeScanner` + scan filters /
  `BluetoothGatt` (`connectGatt` → `discoverServices()` → characteristics;
  `requestMtu` up to 517 B). Permissions (P2, verbatim substance):
  declare `BLUETOOTH_SCAN` to look for BLE peripherals,
  `BLUETOOTH_CONNECT` to communicate, `BLUETOOTH_ADVERTISE` only if
  discoverable; all three are **runtime permissions** on Android 12+
  (API 31+; legacy declarations capped with `maxSdkVersion=30`);
  asserting `usesPermissionFlags="neverForLocation"` on SCAN avoids
  `ACCESS_FINE_LOCATION` (some beacons then filtered). Pre-API-31
  scanning needs location permission/hardware-location on.
  Limitations: service *discovery* requires a connection (advertising
  carries at most a subset of UUIDs); scan throttling/background limits
  apply; vendor-stack variance is real.
- *iOS (central):* CoreBluetooth (`CBCentralManager` scan →
  `CBPeripheral.discoverServices`). Background scanning/processing is
  restricted (requires `bluetooth-central` background mode + state
  restoration; OS may purge/restore). iOS shows no generic pairing UI
  for BLE — bonding is app-driven. Limitation: long-lived background
  control links are fragile by platform design.

**If Bluetooth Classic SPP/RFCOMM existed** (undocumented SPP UUID to be
discovered; bonding normally required):

- *Android:* `BluetoothSocket` RFCOMM
  (`createRfcommSocketToServiceRecord(uuid)`, secure/insecure variants)
  is usable by ordinary apps, but connecting to a non-listed UUID is
  fragile across stacks/OEMs and pairing UX is system-mediated.
- *iOS:* **SPP is not available to ordinary apps.** Serial-over-BT on
  iOS requires the External Accessory framework with an MFi-licensed
  protocol (`EAAccessory`/`EAProtocol` strings approved via Apple);
  without MFi the profile is iOS-impossible. An SPP-only device is
  therefore an honest **Android-only** outcome (P5-01 §5.3), not a
  defect to paper over.
- Classic *audio* profiles (A2DP/AVRCP/HFP/HSP) carry no general data
  channel for DSP parameters — audio streaming must not be mistaken
  for control under any circumstances.

**If vendor-proprietary / USB-or-BLE bridge existed:** neither platform
can proceed without the vendor's protocol spec (framing, auth,
permissions). Android USB-host (`UsbManager`) is a *separate* optional
bridge designed in P5-01 §3.4 — **unverified** whether the device even
enumerates claimably from Android; iOS has no general USB-HID app API.
A bridge that merely tunnels USB HID report bytes is still a *new*
wire protocol at the transport boundary (ADR-0001/0002), not raw HID
forwarding by assumption.

## 5. Passive/read-only discovery test plan — future gate only, NOT executed

The following is the exact ceiling for any owner-approved future gate.
**None of it was executed in P5-03.** Execution requires a separate,
explicit H3 scope approval (exact host/adapter, device, location,
duration, data-retention/redaction) before any step below.

Allowed steps (passive only):

1. Adapter inventory (no RF emission): `bluetoothctl list` /
   `bluetoothctl show`, `btmgmt info` — record local adapter state only.
2. Bounded passive observation of the *already-advertising* unit:
   `bluetoothctl scan on` (LE scan) and/or Classic inquiry, fixed
   duration (e.g. ≤120 s), device powered and in its normal state,
   operator present. Capture per observed device (redact personal
   addresses in shared notes): advertised name (is it "dsp play"?),
   address type (public/random), RSSI, TX power if advertised,
   service UUIDs present *in advertising data*, manufacturer-specific
   data, appearance/`CLASS` fields, LE-vs-BR/EDR transport indicators.
3. `bluetoothctl info/show` readback of cached advertisement fields
   only (no connection initiation).

Explicitly forbidden under a passive approval (each needs its own
escalation decision): `connect`/`pair`/`trust`/`create-device`,
`gatttool`/any GATT connect or characteristic read/write (GATT service
discovery requires an LE connection), `hcitool cc` / L2CAP connect,
SDP `browse` (opens an L2CAP/SDP connection — not passive), opening any
SPP/RFCOMM socket, sending AT/UART/GATT writes, accept-any pairing,
firmware interaction of any kind.

Evidence to return for adjudication: raw advertisement captures with
host/tool versions, timestamps, the exact command lines, observed
UUID lists/manufacturer data (authorization/encryption requirements if
advertised — normally not visible passively, which must be recorded as
"unknown", not guessed), and a device-present/device-absent control
observation. **Stop condition:** any prompt to pair/connect, any
candidate control service that can only be enumerated by connecting,
duration expiry, or unexpected device behaviour — stop, disconnect
nothing (nothing was connected), and report back for a new decision.
A passive pass that shows only an audio advertisement closes the gate
as "audio only, no control service advertised" (still not proof of
absence inside a connect-only service table — state it that way).

## 6. Verdict, gate status, and roadmap impact

**Profile verdict: none found / none evidenced.**

- BLE GATT control service: **not evidenced** (no UUIDs, characteristics,
  or reachable MCU builder; §2.2–§2.3, §3).
- Bluetooth Classic SPP: **not evidenced** as a phone/host channel
  (internal RAM strings + unreachable builder only; §2.3).
- Vendor proprietary control protocol / official app: **not evidenced**
  (§3 P6).
- Bluetooth audio ("dsp play"): evidenced only secondarily in-repo
  (§2.1) and explicitly **not** a control interface.

**P5-03 outcome: BLOCKED on evidence — honest stop.** Per the §1
decision rule, escalation stops here: **no adapter code was written**,
no nonfunctional Bluetooth stub was added, and the existing honest
posture remains (`messages.rs`:32 "no control protocol is assumed";
CLI `--transport bluetooth` rejected). "No control protocol evidenced"
is the successful P5-03 outcome P5-01 §5.2 anticipated, now with the
§2.3 nuance recorded. **Gate status: H3 = NOT_REQUESTED; P5-03 = DONE
as a discovery gate with blocker verdict** (P5-04 review still judges
this evidence under the Phase 5 exit gate).

Recommended next step (owner's choice; default = stop):

1. **Stop / park Bluetooth control** (recommended default): Phase 5
   closes on the P5-02 offline mobile demo; Bluetooth control is
   reported unsupported. Zero further cost/risk.
2. **Owner-approved passive scan** exactly per §5, only if the owner
   wants advertisement-level ground truth ("dsp play" + any advertised
   UUIDs) before parking it permanently. Still no connect/pair.
3. **Offline identity evidence** (no RF): board photo / module
   marking / schematic establishing the fitted BT part (the rubric's
   stated falsifier, CB-U04) — cheapest way to resolve whether the
   ATS2825 designation is even correct before any RF step.

Roadmap impact: P5 exit gate is met only in its conditional form —
"mobile simulator/demo works on actually tested targets; real
Bluetooth integration only when protocol and validation gates pass"
(roadmap §9). P5-02 (offline mobile UX) is unaffected. P6 proceeds on
desktop/simulator targets with no Bluetooth claim; any future
Bluetooth item must re-enter as a new evidence task, not as an adapter
task. No store publication, signing, or hardware scope is implied
or requested by this gate.

## Appendix A — Verification performed by P5-03

- Re-read roadmap §9/§1.3, ADR-0001/0002/0005, P5-01 §4–§5.2/§1.5/§3,
  task-board P5 rows; re-searched repo per §2 (counts: `ATS2825` 74 hits,
  `"dsp play"` 4 doc hits, `GATT` 17, `\bSPP\b|RFCOMM` 34,
  `UUID` 10 incl. Cargo.lock, `bluetooth` 234 incl. Auto-TA flag uses —
  all hit-bearing sources above read directly, not via prior reports).
- Public fetches 2026-12-29: Actions Technology homepage (200, no
  ATS2825 content) + datasheet-path 404; Android bt-permissions +
  `BluetoothGatt` (200); Apple CoreBluetooth/External Accessory titles
  (200 shells); FCC OET (Access Denied); failed snippet fetches
  disclosed in §3. No device, scan, pairing, install, or write action
  of any kind. Temp web files under `/tmp` removed.
- Docs-only change: this file + P5-03 task-board row; `git diff --check`
  clean; no code/test/evidence/fixture file touched.
