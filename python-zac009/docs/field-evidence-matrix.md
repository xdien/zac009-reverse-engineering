# ZAC-009 Core SDK v0.1 — Verified / Inferred / Unknown Field Matrix

Machine-readable source of truth: `zac009.core.FIELD_EVIDENCE` (field → level +
basis). This matrix mirrors it and adds the storage location, codec, verified
condition and write policy. Evidence levels:

- **VERIFIED_STATIC** — proven from the firmware image or the peer app's own code.
- **VERIFIED_RUNTIME** — bench-verified on the reference unit (H8, block 7; Time
  Alignment H3, block 2; Polarity H3, block 2; PEQ field functionality H3,
  Bank04 block 2 record r17) **only for the listed values/conditions**.
- **INFERRED** — derived from experiment or data; strong, not exact.
- **UNKNOWN** — no verified meaning; bytes are preserved and never written by
  Core SDK v0.1.

Legacy `zac009_sdk.metadata` labels (`verified-static`, `unverified-data`,
`unverified-peer`) are untouched.

`FIELD_EVIDENCE` key column maps directly to the runtime field label.

## 1. Bank 04 records (10 blocks × 296 bytes = 37 records × 8 bytes)

| Field | `FIELD_EVIDENCE` key | Location | Level | Codec / known meaning | Verified condition / limit | Write policy |
|---|---|---|---|---|---|---|
| Output enable | `output.enable` | `r31+0` (`0xF8`) | VERIFIED_RUNTIME | `0x00` disabled/muted, `0x01` enabled; other values `UNKNOWN` | TEST-008A, H8: M1 `0x01→0x00` silent, M2 `0x00→0x01` audio restored | API `set_enabled(bool)`; rejects non-bool |
| Output polarity | `output.polarity` | `r31+1` (`0xF9`) | VERIFIED_RUNTIME | `0x00` = Normal, `0x01` = Reverse (waveform inversion); other values `UNKNOWN` | H3 A/B/A (2026-12-26): write `0→1` ACK `0x51` + readback verified (block SHA `3b0499a7…6d3a2a`), operator observed waveform inversion; 1 kHz sine burst H1/H3 simultaneous with opposite polarity; no additional delay observable at scope resolution; restore `1→0` readback verified (SHA `b5bd743a…a9165f`), H1 unchanged. No quantitative phase/amplitude claim; other outputs/values, continuous phase/degrees and EEPROM persistence `UNKNOWN` (`persisted_verified=false`) | API `get_polarity()` (`raw`/`inverted`/`label`); `set_polarity(bool)` dry-run default, RMW preserves unrelated bytes, experimental + confirm gates |
| Output gain | `output.gain` | `r31+2..3` u16 LE (`0xFA`) | VERIFIED_RUNTIME | `raw = round(600 + gain_db*10)`; `gain_db = (raw−600)/10`; raw 600 = 0 dB | TEST-006, H8, raw 480..600 (−12.0..0.0 dB), deviation < 0.1 dB; raw >600, raw <480 and other outputs `UNKNOWN` (rejected) | API `set_gain(db)` accepts only −12.0..0.0 dB |
| Time alignment (function) | `output.time_alignment` | `r31+4..5` u16 LE (`0xFC`) | VERIFIED_RUNTIME | Per-output delay functionality on **H3** for tested raw 0/5/10/20: write/readback byte-verified; raw 20 sine burst H1 ≈2 div before H3 at 200 µs/div (~400 µs); after raw 0 restore H1/H3 simultaneous within scope resolution; A/B/A causal waveform validation reported; no significant gain change/distortion. Other outputs/values `UNKNOWN` | Independent burst repeatability, multi-frequency replication, EEPROM persistence (`persisted_verified=false`) and other channels/values pending; ACK/RAM readback do not prove persistence | API `get_time_alignment()` read-only; `set_time_alignment(...)` dry-run default, RMW preserves other bytes, experimental + confirm gates; **default writes only H3-tested safe values 0/5/10/20**; `allow_unverified=True` is an explicit override |
| Time alignment encoding | `output.time_alignment.encoding` | `r31+4..5` u16 LE (`0xFC`) | INFERRED | Inferred numerical fit `delay_seconds = raw / 48000` (≈20.833 µs/unit at assumed 48 kHz); raw 5/10/20 shifts consistent (raw 20 burst ~400 µs observed vs 416.67 µs predicted, coarse reading) | Independent repeatability, multi-frequency and internal DSP sample rate **not** independently verified; other encodings not excluded | Conversion helpers cover u16 transport range for decoding only |
| Time alignment max delay | `output.time_alignment.max_delay` | `r31+4..5` transport u16 | UNKNOWN | Maximum supported delay/raw not established; raw 0..65535 is only u16 transport range, **not** a safe hardware write range | Limit table/lookup/clamp not verified | Default write set is 0/5/10/20 only; conversion range does not imply safe write |
| Time alignment persistence | `output.time_alignment.persistence` | EEPROM/flush path | UNKNOWN | EEPROM persistence not verified; `persisted_verified=false`; ACK and RAM readback only | Power-cycle/EEPROM persistence test pending; flush asynchronous | — |
| EQ on/off | `output.eq_on` | `r31+6` (`0xFE`) | UNKNOWN | DCP680 peer EQ on/off label; ZAC semantics **UNKNOWN**. TEST-011 toggled `r31[6]` 0→1→0 with no observable amplitude change at tested points; **NOT an EQ bypass/enable** | — | Preserved by RMW; no bypass/enable API |
| EQ preset | `output.eq_preset` | `r31+7` (`0xFF`) | UNKNOWN | DCP680 peer preset index candidate; ZAC observed `0x06` | — | Preserved by RMW |
| Crossover HPF freq | `crossover.hpf_freq` | `r32+0..1` u16 LE (`0x100`) | VERIFIED_RUNTIME | Frequency in Hz (raw = Hz); filter-code bytes untouched | TEST-002, H8: 60 Hz (baseline) and 1000 Hz tested; readback diff `0x100..0x101`; restored 60 Hz byte-exact in TEST-004 step 1; TEST-003 baseline at 1000 Hz shows 250/500 Hz at the 160 mV noise floor vs 275/329 mV at 1000/2000 Hz | API `set_crossover(hpf_hz=...)` 1..20000 int |
| Crossover HPF type | `crossover.hpf_type_code` | `r32+2` (`0x102`) | UNKNOWN | DCP680 type enum candidate (`0..2`); not proven on ZAC | — | Preserved by RMW |
| Crossover HPF filter code | `crossover.hpf_filter_code` | `r32+3` (`0x103`) | INFERRED | Consumed filter-code byte; `0x01→0x03` gave a steeper transition, ~7.5 dB lower at 750 Hz after noise-floor estimation | TEST-003, H8: only `0x01`/`0x03`; user-reported follow-up in TEST-004 handoff (2026-12-23T11:33Z), **not** in committed `test-003-report.md`; nominal dB/oct, family and order `UNKNOWN` | Preserved by RMW; no slope API |
| Crossover LPF freq | `crossover.lpf_freq` | `r32+4..5` u16 LE (`0x104`) | VERIFIED_RUNTIME | Frequency in Hz (raw = Hz) | TEST-001, H8: 16000 Hz and 100 Hz tested; diff `0x104..0x105`; user heard bass-only at 100 Hz; restored 16000 Hz byte-exact | API `set_crossover(lpf_hz=...)` 1..20000 int |
| Crossover LPF type | `crossover.lpf_type_code` | `r32+6` (`0x106`) | UNKNOWN | DCP680 type enum candidate only | — | Preserved by RMW |
| Crossover LPF filter code | `crossover.lpf_filter_code` | `r32+7` (`0x107`) | UNKNOWN | DCP680 mode-dependent slope enum; mode selector lives outside the 8-byte record; `7` = OFF on the peer | — | Preserved by RMW; no slope API |
| Routing matrix (lanes) | `routing.lanes` | `r33` 8 bytes (`0x108..0x10F`) | VERIFIED_RUNTIME | 8 lanes, each `0x00` off / `0x64` on; other values rejected in conservative mode | TEST-004/TEST-005, H8: single-lane and multi-lane writes confined to r33; T5 returns baseline SHA `f30966…` | API `set_routing(lanes 0..7)` writes full lane vector with only `0x00`/`0x64` |
| Routing lane semantics | `routing.lane_semantics` | `r33` lanes | INFERRED | Mode `0x04` listening: lane 0 L, 1 R, 2 L, 3 R, 4 L, 5 R, 6 L, 7 R (amplitude to verify); H9 sub band; 4 co-phased lanes ≈ +12 dB (TEST-005) | User listening + RMS/Vpp bench values; not independently measured; physical names (front/rear/etc.) unknown | Read-only label |
| PEQ frequency (function) | `eq.freq` | `r00..r30+0..1` u16 LE | VERIFIED_RUNTIME | Frequency-shift functionality on **H3 Bank04 block2 record r17 only** for tested raw `775`/`1250` Hz (TEST-013, fixed gain raw540/bandwidth raw112): selective PEQ center moved 775→1250 Hz; B−A1 normalized `+1.8277@500`, `+3.1482@775`, `-3.1482@1250`, `-1.4876@2000` dB; RMS residual `0.2882` dB vs nominal standard-peaking predictions; A2−A1 max `0.1066` dB; S4−S0 max `0.1028` dB. Numerical raw-Hz encoding `INFERRED`; u16 transport `0..65535` is **not** a hardware operating range; documented/static ISO candidate `20..20000` Hz is not all runtime-verified; all 310 bands/channels not independently verified; `persisted_verified=false` | API `set_eq(band, freq_hz=...)` accepts static candidate 20..20000 int; `set_eq_typed(...)`; RMW |
| PEQ frequency encoding | `eq.freq.encoding` | `r00..r30+0..1` | INFERRED | Raw u16 LE interpreted as Hz (static layout, observed ISO ladder, TEST-013 center shift support); not a full-range numerical calibration | Transport range u16 0..65535 only for encoding/decoding, not hardware range |
| PEQ frequency hardware operating range | `eq.freq.hardware_operating_range` | `r00..r30+0..1` | VERIFIED_RUNTIME | Runtime-verified hardware values are **only `{775, 1250}` Hz on H3 r17** under TEST-013 conditions; not a continuous/full range | All 310 bands/channels not independently verified |
| PEQ gain (function) | `eq.gain` | `r00..r30+2..3` u16 LE | VERIFIED_RUNTIME | Functional gain effect on **H3 r17 only** for tested raw `593`/`540` (TEST-010/012/013; one 11-point sweep, center attenuation −5.1068 dB vs nominal −5.3 dB for raw 593→540); encoding `db = raw*0.1 − 60.0` (raw `600` ≈ 0 dB) `INFERRED`; software range raw 0..1200 is not a verified hardware window | API `set_eq_typed(band, PEQSettings/PEQBandUpdate)` or `set_eq(band, gain_db=...)`; RMW |
| PEQ gain encoding | `eq.gain.encoding` | `r00..r30+2..3` | INFERRED | `gain_db = raw*0.1 − 60.0`; inverse `raw = round((gain_db + 60)/0.1)`; raw 540 → −6.0 dB, raw 593 → −0.7 dB | Only tested raw 540/593 runtime-supported on H3 r17; not full calibration |
| PEQ bandwidth/Q (function) | `eq.bandwidth` (`eq.q` alias) | `r00..r30+4..5` u16 LE | VERIFIED_RUNTIME | Functional bandwidth effect on **H3 r17 only** for tested raw `112`/`224` (TEST-012, fixed gain540/freq775: B−A1 normalized `-1.8659@500`, `0.0000@775`, `-1.8748@1250`; A1=A2). Octave-bandwidth candidate `oct = raw*0.01 + 0.05` (raw 112 → 1.17 Oct, raw 224 → 2.29 Oct) is `INFERRED`/`HYPOTHESIS_STRONGLY_SUPPORTED` (nominal RMS residual `0.0882` dB); direct `Q=raw/100` contradicted (RMS `2.9070` dB, opposite direction); exact formula/full range not calibrated | API `set_eq(band, bandwidth_oct=...)` or `set_eq_typed(...)`; RMW |
| PEQ bandwidth encoding | `eq.bandwidth.encoding` | `r00..r30+4..5` | INFERRED | Octave-bandwidth candidate `raw*0.01 + 0.05`; inverse `raw = round((oct − 0.05)/0.01)`; software sanity raw 0..1000 (0.05..10.05 Oct) not a verified hardware range; direct Q=raw/100 contradicted | `HYPOTHESIS_STRONGLY_SUPPORTED`, not calibrated |
| PEQ unknown pad | `eq.unknown_pad` | `r00..r30+6..7` | UNKNOWN | Unassigned bytes | Zero in baseline r19; crafted non-zero pad preserved by tests | Preserved byte-for-byte by RMW |
| r34 | `r34` | `0x110` | UNKNOWN | Opaque at MCU (no consumer/clamp/scale); peer candidate names only (Threshold/Ratio/At.Time/Re.Time); ZAC values contradict peer defaults | — | Preserved by RMW; never written |
| r35 | `r35` | `0x118` | UNKNOWN | Opaque at MCU; peer candidate names only (Level/At.Time/Re.Time) | — | Preserved by RMW |
| r36 | `r36` | `0x120` | UNKNOWN | 8-byte name-string candidate (zero in observed exports) | — | Preserved by RMW |

## 2. Bank 03 (diagnostic only)

| Field | Level | Notes | Access |
|---|---|---|---|
| Bank03 blocks 0..4 (5 × 288 bytes) | UNKNOWN | Different geometry, never sent to the peer (group 3 serializer returns immediately); content/fields unverified; no audio-control write API | Raw read only via `diagnostic_read_bank03_raw`; group-3 writes raise `Bank03ControlError` |

## 3. Globals G0/G1/G2 (24 bytes read via A2/09/02, 05, 06)

| Field | `FIELD_EVIDENCE` key | Location | Level | Known meaning | Limit | Access |
|---|---|---|---|---|---|---|
| G0 mode/source byte | `source.g0_0` | `G0[0]` (`0x390`) | UNKNOWN | Factory default `0x04` (`VERIFIED_STATIC`, `app_restore_settings`); bench correlation: `0x02` with Bluetooth connected, `0x04` with Bluetooth off; official source table unknown — **do not name 0x02/0x04 as Bluetooth/RCA** | Mode can drift between sessions; read at session start | Read-only (`source.read_raw()`, `source.get_status()`) |
| G0 unknown bytes | `globals.g0_unknown` | `G0[1]`, `G0[3]`, `G0[4..7]` | UNKNOWN | No verified meaning or MCU consumer | — | Never written; preserved by RMW |
| G0 flags | `source.g0_flags` | `G0[2]` (`0x392`) | VERIFIED_STATIC | Flags byte, not a fixed config: bit0 set after restore; bit1 mirrors peer DSP status (`status & 0x30`) in the USART2 IRQ | — | Read-only |
| G1 master volume | `master_volume` | `G1[0..1]` u16 LE (`0x398`) | VERIFIED_RUNTIME | Approximation `gain_db = raw − 66`; raw 66 = 0 dB reference | TEST-009, H8, raw 48..66: measured 0 / −5.92 / −12.04 / −17.68 dB; absolute deviation from formula 0.00/+0.08/−0.04/+0.32 dB; per-step slope deviation ≤ 0.06 dB/step; raw 42 written but unmeasured; whole range, raw <48, raw >66, all-output effect `UNKNOWN` | Read-only in Core SDK v0.1 (`master_volume()`); bench write path `A1/09/05` not exposed |
| G1 unknown bytes | `globals.g1_unknown` | `G1[2]`, `G1[3..4]`, `G1[5]`, `G1[7]` | UNKNOWN | No verified meaning or MCU consumer | — | Never written; preserved by RMW |
| G1 gate | `globals.g1_gate` | `G1[6]` (`0x39E`) | VERIFIED_STATIC | Gate byte: while `0` the USART2 serializer forces G1 byte0 to 0 (mute); default 1 | Never write it | Read-only |
| G2 | `globals.g2` | `G2[0..7]` (`0x3A0`) | UNKNOWN | No MCU consumer; restored/forwarded/copied only; 8 bytes data-based | — | Read-only |

## 4. Protocol / session facts (not parameter fields)

| Item | Level | Basis |
|---|---|---|
| USB identity `0483:5750`, `bcdDevice 0200`, 64-byte HID reports without report ID | VERIFIED_STATIC | `report/protocol.md`, `security-deliverables/protocol.md`, `EVIDENCE.md` |
| Long frame sync `77 77 77 EE`, XOR over `[4, 14+N)`, terminator `AA`, zero padding, no extra report on exact multiple of 64 | VERIFIED_STATIC | `EVIDENCE.md`, `report/protocol.md` |
| `A2/09/04` version returns 11 bytes `MLPH-EV1.03` | VERIFIED_STATIC + runtime precondition (owner-reported payload match, `tests/version_fixture.json`) | `EVIDENCE.md`, `README.md` |
| `A2/09/02,05,06` G0/G1/G2 read; `A2/04/<block>` selector `77` read; `A2/03/<block>` selector `77` diagnostic read | VERIFIED_STATIC | `EVIDENCE.md` |
| `A1/04/<block>/<record>` N=8 record write accepted, ACK `0x51` echo | VERIFIED_RUNTIME for r31/r32/r33/r19 as tested; the record `0x24` (r36) write path is static-verified only (RAM-only, not forwarded to the peer; no committed bench report writes record `0x24`) | TEST-001..008A (r31/r32/r33/r19); static analysis for r36 |
| `A1/09/05` G1 write accepted, ACK `0x51` echo `01 00 09 05 00 00 00` | VERIFIED_RUNTIME (TEST-009); not exposed by Core SDK v0.1 API/CLI | `test-009-report.md` |
| Slot-0 writes may flush to EEPROM asynchronously; RAM readback does not prove persistence | VERIFIED_STATIC / design note | `zac009_sdk/safety.py` persistence note; reports keep `persisted_verified=False` |
| Factory reset, firmware update, mode/source switch, Bank03 write | Not implemented in Core SDK v0.1 | CLI/API surface, `SafetyLayer` |
