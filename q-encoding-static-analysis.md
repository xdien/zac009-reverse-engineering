# Static investigation: Q / bandwidth encoding (DCP680 only)

Date: 2026-12-26. Scope: read-only static analysis of `DCP680.exe`, prompted by
TEST-010's fitted effective Q. **No ZAC-009 hardware write was made.** DCP680
static findings are not automatically ZAC-009 runtime truth.

## Binary evidence (DCP680, `VERIFIED_STATIC`)

DCP680 has 8-byte EQ band records with fields matching the layout earlier found
in ZAC Bank04 r00–r30: `+0` u16 frequency, `+2` u16 gain-like word, `+4` u16
Q/bandwidth-like word, `+6..+7` two bytes.

1. **Record deserializer** `FUN_004bb5d0` (file VA `0x4bb5d0`; see
   `full_disasm.txt`):
   - loads `WORD PTR [record+0x4]` and passes it to `0x403f17` (thunk →
     `FUN_0047a1d0`) at `0x4bb61d`;
   - loads `WORD PTR [record+0x0]` for frequency and `WORD PTR [record+0x2]`
     for gain-like value; preserves bytes `+6` and `+7` through separate
     setters.
2. **Forward setter** `FUN_0047a1d0` / `FUN_0047a260`:
   - x87 sequence on the input word `raw`:
     `fild [arg]; fmul ds:0x7c2fc0; fadd ds:0x7c2fd0; fstp [obj+0x818]`.
   - The two constants read from the PE image are `0.01` at `0x7c2fc0` and
     `0.05` at `0x7c2fd0`.
   - So the DCP object receives `[obj+0x818] = raw*0.01 + 0.05`.
   - For `raw=112`: result is `1.17` (`1.17` is also the default initialized at
     `0x47a408`, bytes corresponding to the double 1.17).
3. **Getter/serializer**:
   - `FUN_00479590` reads `[obj+0x818]` and runs the unhurried inverse-like x87
     sequence `(x - 0.05)/0.01 + 0.05`, then converts to an integer;
   - `FUN_004bb4a0` calls this getter (`0x404a11`, thunk → `FUN_00479590`) when
     packing the band record;
   - UI/decompile `FUN_00477cb0` formats `[obj+0x818]` with the `%0.2fOct`
     string (string at `0x7c2fac`), identifying DCP680's displayed unit as
     **Oct** (octaves), not Q.
4. **Consequence for the DCP680 GUI/record mapping**: record word `+4 = 112`
   is interpreted by DCP680 as approximately **1.17 oct**, not as Q=1.12.

## Comparison with the measured fit

Under the common RBJ peaking-filter conversion between bandwidth in octaves and
Q (`Q = sqrt(2^BW)/(2^BW - 1)`):

- DCP680's 1.17 oct would correspond to Q ≈ **1.20**.
- TEST-010's fixed-center, fixed-gain standard peaking fit reports effective
  Q ≈ **1.55**, RMS residual ≈ **0.77 dB** (fit is a HYPOTHESIS, coarse sweep).

Thus the DCP680 "Oct" mapping does **not** numerically explain the runtime fit
if ZAC uses the same standard peaking topology and standard oct-to-Q formula.
This is not proof of a contradiction because:

- TEST-010 has only 11 coarse points at mVpp resolution and a fixed predicted
  gain; the fitted Q has substantial uncertainty.
- DCP680 is a different application/firmware family; ZAC's MCU static analysis
  showed EQ band records passed through without MCU Q computation, so the
  actual Q mapping may live in the peer DSP implementation.
- ZAC raw field may use Q/bandwidth units unrelated to DCP's `*0.01 + 0.05`
  conversion.

## Classifications

- `VERIFIED_STATIC` (DCP680 only): field `+4` is read as a sign-extended 16-bit
  word and mapped by `raw*0.01 + 0.05` into an `Oct`-displayed field; raw 112 →
  1.17 oct; the record getter writes back the corresponding integer.
- `HYPOTHESIS`: TEST-010 effective Q ≈ 1.55 is a curve-fit estimate of a
  standard peaking response; sweep resolution and fixed-gain assumption limit
  it. It is not a Q calibration.
- `UNKNOWN`: ZAC-009's exact bandwidth/Q formula, absolute Q calibration, and
  valid DSP raw range outside tested values. TEST-012/013 runtime evidence
  supports an octave-bandwidth behavior and contradicts direct `Q=raw/100`
  under tested conditions, but does not prove the exact DCP680 formula is used
  across the full range.
- `VERIFIED_STATIC` retraction: the earlier data-based guess
  `raw = round(oct*100)` is not what DCP680's serializer does; DCP680's verified
  static formula includes the `+0.05` offset (raw 112 → 1.17 oct). The ZAC
  codec remains `UNKNOWN` pending dedicated experiments.

## Raw range and candidates (TEST-012 prep)

- DCP680 record deserializer `FUN_004bb5d0` at VA `0x4bb615` uses
  `movsx ecx, WORD PTR [eax+0x4]` before calling `FUN_0047a1d0` via thunk
  `0x403f17` at `0x4bb61d`. The field is therefore interpreted as a **signed
  16-bit** value; setter `0x47a1d0` does `fild DWORD` then
  `*0.01 + 0.05` with no visible clamp in the setter itself.
- Under DCP680 semantics, nonnegative raw values are `0..32767`, mapping to
  `0.05..327.72 Oct`; raw values above `0x7FFF` become negative signed values.
  The on-wire field is two raw bytes (u16 LE on disk/wire); ZAC MCU static
  inspection shows the 8-byte EQ record is passed through without MCU range
  validation, so transport can carry any 16-bit pattern, but the peer DSP's
  accepted range is `UNKNOWN`.
- Candidate checks: `raw=56` → `0.61 Oct`, `raw=224` → `2.29 Oct`; both are in
  the DCP680 positive signed-16 range. `raw=112` (current/runtime-accepted
  reference) → `1.17 Oct`.
- Classification: `VERIFIED_STATIC` for the signed-16 parse and DCP conversion;
  `UNKNOWN` for ZAC DSP's actual valid range and whether it clamps/ignores
  out-of-range values. TEST-012 selects `raw=224` (2× reference raw, inside the
  statically verified positive range); `raw=56` remains an alternate not
  prepared for write. Runtime acceptance of 224 must be judged by the first
  single-write ACK/readback and measurement; no sweep/retries.

## TEST-012 runtime result (closed 2026-12-26)

At fixed r17 frequency raw 775/gain raw 540, bandwidth raw 112→224→112:
normalized B−A1 response was `−1.8659 dB @500 Hz`, `0.0000 dB @775 Hz`,
`−1.8748 dB @1250 Hz`; A1 and A2 repeats were identical. Against nominal
standard peaking predictions (48 kHz assumed, gain −6 dB), the
octave-bandwidth model had RMS residual `0.0882 dB`; direct `Q=raw/100` had RMS
`2.9070 dB` and predicted the opposite direction. Classification:
`VERIFIED_RUNTIME` for bandwidth effect itself; `HYPOTHESIS` strongly supported
for octave-style encoding; direct `Q=raw/100` contradicted under tested
conditions. Exact scale/offset, absolute Q and full valid range remain
`UNKNOWN`. The S0 operator row anomaly is preserved separately in
`test-012-runtime-evidence.md` and is not used to dismiss A1/B/A2 validation.

## TEST-013 runtime result (closed 2026-12-26)

At fixed r17 gain raw 540/bandwidth raw 112, frequency raw `775→1250→775`
moved the selective attenuation center from 775 to 1250 Hz. B−A1 normalized
`+1.8277 dB@500`, `+3.1482@775`, `−3.1482@1250`, `−1.4876@2000`; nominal
standard-peaking prediction RMS residual `0.2882 dB`; A2−A1 max `0.1066 dB`;
S4−S0 max `0.1028 dB`. Frequency-shift functionality is `VERIFIED_RUNTIME` on
H3 r17 only for tested values `{775,1250}` Hz; raw u16 LE Hz numeric encoding
is `INFERRED`; u16 transport range `0..65535` is not a hardware operating
range; documented/static candidate `20..20000 Hz` is not all runtime-verified.
All W1–W4 ACKs/readback SHAs/diffs/H1 integrity verified and baseline restored
byte-exact (`b5bd743a…a9165f`). All 310 bands/channels are not independently
verified; `persisted_verified=false`. See `test-013-runtime-evidence.md`.
