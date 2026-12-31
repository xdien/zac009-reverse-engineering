# Q1-01 — Data integrity / response graph audit + Rust response model + H1 read-only export foundation

**Slice:** Q1-01 on branch `feature/qt-qml-frontend` (base `edf5155`, Q0
accepted). Offline only: no hardware/USB/HID/device-node access, no physical
writes, no publish/tag/sign/merge. Q0 artifacts, fixtures and docs preserved.
This slice does **not** run physical gate H1 (still needs owner authorization)
and does **not** implement the Q1-02 UI or packaging.

Owner labels “H9 Sub / H10 Center” are preserved as **labels only**
(`owner_note`: “owner-observed label; not manufacturer-confirmed”). No H9
cutoff is assumed anywhere below; every cutoff quoted is a decoded r32 word.

## 1. Audit result: why the Q0 graphs looked similar

Chain traced end-to-end: tracked fixtures
(`crates/zac009-qtbridge/src/export01-bank-03.bin` / `-04.bin`, byte-identical
to `python-zac009/export-01/`) → `zac009-core` decode → bridge snapshot JSON
(`channels[key]`) → C++ `Backend` selection → QML Canvas graph. Current
values were read through the real C ABI (ctypes against
`libzac009_qtbridge.so`) and cross-checked with the independent Python
decoder (`python-zac009/zac009/core.py`).

### 1.1 Mapping is correct (no off-by-one, no stale selection)

- `ChannelId::number() - 1 == block_index()` (`zac009-core/src/channel.rs`);
  bridge reads `BankGroup::Bank4` blocks `0..=9` in order
  (`read_channels`), snapshot `channels[i].key == H{i+1}`,
  `block_index == i`. QtTest + Rust tests assert every channel’s
  `block_sha256` against the raw fixture block and every PEQ/freq/gain/
  bandwidth word against its known record address (§5).
- QML `selectedChannelData = channels[backend.selectedChannel]` and the
  C++ `selectChannel()` clamp `0..=9` are correct; switching repaints.
  **No stale/shared-cache or off-by-one bug was found.** The Q0 graph was
  recomputed in QML from the *selected* channel’s decoded bands.

### 1.2 The fixture itself contains near-identical channels

Decoded from `export01-bank-04.bin` (SHA-256 `f11f8713…`; group 03 all-zero):

| Ch | Block | Block SHA-256 (prefix) | Gain | HPF | LPF | Non-zero PEQ bands |
|---|---|---|---|---|---|---|
| H1 | 0 | `2c590c29…` | 0.0 dB | 20 Hz | 16 kHz | 12 |
| H2 | 1 | `2f669f6b…` | 0.0 dB | 20 Hz | 16 kHz | 13 |
| H3 | 2 | `dc33441b…` | 0.0 dB | 20 Hz | 16 kHz | 12 |
| H4 | 3 | `de102f94…` | 0.0 dB | 20 Hz | 16 kHz | 14 |
| H5 | 4 | `4346213e…` | 0.0 dB | 20 Hz | 100 Hz | 0 (flat) |
| H6 | 5 | `5fb9ad52…` | 0.0 dB | 1000 Hz | 16 kHz | 13 |
| H7 | 6 | `45c33c3b…` | 0.0 dB | 60 Hz | 16 kHz | 9 |
| H8 | 7 | `a1ae223b…` | 0.0 dB | 60 Hz | 16 kHz | 9 |
| H9 | 8 | `0dc22172…` | 0.0 dB | 20 Hz | 100 Hz | 21 |
| H10 | 9 | `cee5d203…` | 0.0 dB | 20 Hz | 100 Hz | 21 |

Byte-level comparison:

- **H9 vs H10**: PEQ areas (`r00..r30`) and `r32` are **byte-identical**;
  only `r31` byte 0 (enable: H9 `0x01`, H10 `0x00`), `r33` (routing lanes)
  and `r34` byte 0 differ (10 bytes total). Any PEQ-only graph *must*
  coincide for H9/H10.
- **H7 vs H8**: PEQ + `r32` byte-identical; only `r34` byte 0 differs
  (1 byte). PEQ graphs legitimately coincide.
- **H1–H4**: same cutoffs (20 Hz / 16 kHz), all gains 0.0 dB, same
  bandwidth raw (`112` → 1.17 oct) on every band; PEQ gains differ only
  modestly around a similar low-frequency boost shape, so cascaded curves
  look similar though they are not identical (asserted distinct in tests).
- All ten output gains are `0.0 dB` (raw 600), so the Q0 graph (which also
  ignored gain/crossover entirely, see §1.3) had nothing else to show.

Conclusion: the owner’s “very similar graphs” observation on the Q0
simulator/fixture data is **legitimate equality in the captured data**,
not a selection/index bug. On the owner’s real device the same cannot be
concluded until an authorized H1 export compares raw blocks (§6).

### 1.3 Graph-semantics defect found and fixed (Q0)

The Q0 Canvas recomputed an RBJ peaking cascade in QML/JavaScript from
`ch.peq` only:

- it **excluded crossover and channel gain entirely** while the legend
  read “calculated PEQ response” — on H9/H10 (LPF 100 Hz decoded) the
  plotted curve therefore looked like a full-range EQ curve;
- fallback `q = 1.0` when `band.q` was null; no excluded-component
  metadata; no unavailable cause beyond a generic string.

Fix (this slice): QML now plots the **Rust nominal traces** for the
selected channel only (`response.traces.combined_db`, §3), draws decoded
HPF/LPF cutoff markers, shows PARTIAL/assumed-Fs caption states, and
shows an unavailable cause when the model/status is not nominal. QML
performs no filter math. Legend: “nominal combined response (Rust model)”.

## 2. Distinct-channel proof fixture

`zac009_qtbridge::synthetic_distinct_bank04()` builds a deterministic
Bank04 image from the tracked fixture by patching only known codec words
(`zac009-core` field patchers): per channel `b` (0-based) gain
`-12 + b` dB, HPF `20 + 15b` Hz, LPF `16000 − 1500b` Hz, all PEQ gains
zeroed except one peak band `(3b) mod 31` at `100 + 250b` Hz with gain
`+6 + b` dB and bandwidth raw `60 + 10b`, plus a `-6 dB` cut band at
`(peak+7) mod 31`. Tests assert selected raw-block identity (SHA-256 of the
patched block), decoded records, response series, selected label and
generation coherence while switching H1→…→H10 twice, including H9/H10/main
pairwise-distinct combined traces and an independent textbook-RBJ numeric
check (`crates/zac009-qtbridge/tests/q1_audit.rs`). Original fixtures are
untouched; equal-channel behaviour is asserted on H9/H10 + H7/H8 above.

## 3. Shared Rust response model

`crates/zac009-analysis/src/response.rs` (reuses `peq_response`; consumed by
the bridge in `crates/zac009-qtbridge/src/response.rs`). All output is
`measured=false`, `model_status="nominal_unmeasured"`.

Formulas:

- **PEQ**: RBJ peaking biquad cascade, sampled magnitude (dB sum ≡ complex
  product magnitude). Bandwidth: raw word → octaves
  `N = round(raw*0.01 + 0.05, 4)` (INFERRED, `HYPOTHESIS_STRONGLY_SUPPORTED`
  in `zac009-core`; runtime-verified only for H3 block 2 r17 raw {112, 224})
  → `Q = sqrt(2^N) / (2^N − 1)`. The raw word is **not** a direct Q
  (direct-Q reading was contradicted by runtime evidence); tests assert the
  octave-converted curve differs from a direct-Q curve off-centre.
- **Sample rate**: device DSP rate is **not verified**. Default
  `48000 Hz` with `sample_rate_status="assumed_48000_not_verified"` on every
  trace (explicit-rate callers get
  `"explicit_model_assumption_not_verified"`). Grid: 121 log points
  20 Hz–20 kHz; `fs` must exceed 40 kHz; band centres at/above Nyquist are
  rejected; non-finite outputs never emitted.
- **HPF/LPF**: decoded r32 cutoff Hz only (unit bench-verified on H8 for
  tested values). Family/order/slope are UNKNOWN for ZAC-009, so traces use
  an explicitly labelled **nominal** Butterworth magnitude
  `−10·log10(1 + (f/fc)^(2n))` / `−10·log10(1 + (fc/f)^(2n))` with
  `n = 2` (12 dB/oct), `nominal_crossover_order=2`, plus cutoff markers.
  This is a visualisation model, not claimed device truth. A `0 Hz` cutoff
  word is treated as unknown/excluded, never modelled.
- **Combined**: `PEQ + nominal HPF/LPF (when decoded) + decoded gain (when
  present)`. Polarity and delay are magnitude-neutral: reported, never
  applied to magnitude (tested bit-identical traces).
- **Excluded (named in every response)**: crossover family/order/slope;
  limiter/unknown records r34..r36; routing r33; polarity/delay as magnitude
  effects; acoustic measurement. Unknown cutoff → trace zeroed for that
  component with `combined_status="partial_excludes_unknown_crossover"` and
  an explicit `hpf_response/lpf_response: cutoff unknown, excluded` entry;
  unknown gain → `gain_included=false` + named exclusion. Draft vs snapshot:
  `ResponseSource::{Snapshot,Draft}` is carried in every trace object
  (`source` field); the bridge currently emits snapshot traces only.

Golden tests (`response.rs` unit tests, values computed independently from
textbook formulas): unity flat-zero; single +6 dB 1 kHz Q1 (centre 6.0 dB;
100 Hz 0.0651868872; 10 kHz 0.0476019086); cascade 1 kHz/+6 + 4 kHz/−3
(5.8066977162 at 1 kHz); Butterworth −3.0102999566 dB at cutoff, 2nd-order
−12.3044892138 dB at 2× cutoff; Nyquist/boundary finite; invalid inputs
fail closed.

Wire shape (per channel, also via `zac_q0_channel_response_json(index)`):
`{model_status, measured, source, channel, block_index, sample_rate_hz,
sample_rate_status, gain_db, gain_included, gain_evidence, hpf_present,
lpf_present, crossover_markers:[{kind,freq_hz}|null ×2],
nominal_crossover_order, combined_status, excluded_components[],
assumptions[], polarity_inverted, delay_seconds, points, frequencies_hz[],
traces:{peq_db[], hpf_db[], lpf_db[], combined_db[]}}` (121 points, dB
rounded to 4 dp). Unavailable object:
`{model_status:"unavailable", measured:false, …, error, traces:{[]…}}`.

## 4. H1 read-only export foundation

Verified 15-block list (repository evidence:
`python-zac009/zac009/export.py::export_banks` over
`zac009.client.BANKS`, tracked in `python-zac009/export-01/manifest.json`):
**group `0x03` blocks 0–4** (288 B each, live base `0x20000806`) then
**group `0x04` blocks 0–9** (296 B each, live base `0x20000DA6`), slot 0.
Export semantics mirror `export_banks`: one version read, blocks in order,
first failure stops the sweep, remaining blocks `not_attempted`, nothing
synthesised.

Document (`zac009-h1-export-v1`, schema 1):
`{export_schema_version, schema, kind:"read_only_h1_export",
status:"complete"|"partial"|"invalid", complete, mode, simulated, source,
firmware, firmware_version_ascii, version_read, slot:0,
snapshot_generation, started_utc, finished_utc, started_unix_ms,
finished_unix_ms, blocks_total, blocks_ok,
blocks:[{bank_group:"03"|"04", bank:3|4, index, block, expected_size,
live_ram_address, channel:"Hn"|null, actual_size, sha256|null, hex|null,
status:"ok"|"failed"|"not_attempted", error?, reason?}],
channels:[decoded H1..H10 incl. response], read_only:true,
write_policy:"read_only", evidence:{ack_verified:false,
ram_readback_verified:complete, dsp_effect_verified:false,
persisted_verified:false}, notes[]}`.
`status=complete` ⇔ all 15 read ok; `partial` ⇔ ≥1 ok then failure;
`invalid` ⇔ nothing read (e.g. disconnected ⇒ all `not_attempted`).

Entry points:

- C ABI: `zac_q1_export_h1_json()` (alias `zac_q0_export_h1_json()`),
  `zac_q0_channel_response_json(int)` — declared in
  `crates/zac009-qtbridge/zac_q0_bridge.h` (canonical copy at the crate root; the former `src/` duplicates were removed in Q1-07 L3 after they diverged textually — declarations were functionally equal).
- Rust: `BridgeState::export_h1_json()`,
  `zac009_qtbridge::export01::{verified_export_blocks, read_verified_export, export_document}`.
- Offline CLI helper: `zac_h1_export [output.json]` (bin in the qtbridge
  crate; embedded simulator fixtures, same read-only session) — e.g.
  `cargo run -p zac009-qtbridge --bin zac_h1_export -- /tmp/h1.json`.
  Real-device H1 uses the same document from a real read-only session
  under owner authorization (GUI hookup is the Q1-02 UI slice).

Snapshot JSON gained `snapshot_generation` (monotonic; bumped by the bridge
on export and by C++ `Backend::snapshotGeneration` on every applied/cleared
snapshot) so consumers can detect stale data; C++ clears selection and
bumps generation on clear, exactly as before.

## 5. Tests

- `crates/zac009-analysis/src/response.rs` (10 tests): unity, single peak,
  octave-vs-direct-Q, cascade, nominal crossover goldens + markers, gain
  inclusion, polarity/delay magnitude-neutrality, invalid/boundary/finite,
  draft-vs-snapshot labels, assumed-Fs labelling.
- `crates/zac009-qtbridge/tests/q1_audit.rs` (6 tests): tracked-fixture
  mapping vs known raw words/hashes (incl. H9≡H10 PEQ, H7≡H8, H5 flat,
  H1≠H2); synthetic distinct-channel switching (2 rounds, H9/H10/main,
  independent RBJ check, out-of-range unavailable); H1 export complete vs
  manifest SHA-256 + C ABI; disconnected export invalid/synthesises
  nothing; partial export via armed fault transport (exactly one failed
  row, rest `not_attempted`); recording-transport proof that
  response+export paths send only A2 query frames (zero A1).
- Qt (`apps/studio-qt/tests/test_backend.cpp`, now 12 tests): selection
  switching H9→H10→H1→H9 keeps generation and per-channel Rust response
  (label/block/markers/Fs-assumption metadata); QML detail/title/caption
  follow selection.
- Existing Q0 Rust/Qt/Python suites preserved (counts in §7).

## 6. Limitations / next owner gate

- **No physical H1 run**: export completeness on hardware, hidraw report
  convention and real H9/H10/main comparison remain `PENDING_OWNER`
  (owner-authorized read-only execution). Firmware recognition alone is
  not H1-complete.
- Nominal crossover (Butterworth 2nd-order) and 48 kHz Fs are labelled
  model assumptions, not device truth; PEQ runtime verification remains
  H3 block 2 r17 only; limiter records stay read-only raw.
- GUI export button/playback is Q1-02 scope; this slice provides bridge +
  CLI + schema only. H2 physical writes remain `NOT_REQUESTED`.

## 7. Verification (commands run)

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --offline -- -D warnings
cargo test --workspace --offline            # counts below
apps/studio-qt/scripts/build.sh apps/studio-qt/build
QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software apps/studio-qt/build/zac009-qt-tests
git diff --check
```

Counts/gate results are recorded in the Q1-01 commit message and task-board
row (workspace total includes the Q0 baseline of 365).
