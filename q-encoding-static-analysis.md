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

- `VERIFIED_STATIC` (DCP680 only): field `+4` is read as a u16 and mapped by
  `raw*0.01 + 0.05` into an `Oct`-displayed field; raw 112 → 1.17 oct; the
  record getter writes back the corresponding integer.
- `HYPOTHESIS`: TEST-010 effective Q ≈ 1.55 is a curve-fit estimate of a
  standard peaking response; sweep resolution and fixed-gain assumption limit
  it. It is not a Q calibration.
- `UNKNOWN`: ZAC-009's Q raw encoding, whether it uses octaves or Q directly,
  and the exact filter topology/coefficients in the output DSP.
- `VERIFIED_STATIC` retraction: the earlier data-based guess
  `raw = round(oct*100)` is not what DCP680's serializer does; DCP680's verified
  static formula includes the `+0.05` offset (raw 112 → 1.17 oct). The ZAC
  codec remains `UNKNOWN` pending dedicated experiments.

## Suggested next static/empirical checks (no execution now)

- For any future Q stage, keep r17 baseline frequency/gain fixed and vary only
  field `+4` one step at a time with A/B/A restore, measuring at least
  center, ±1/2-octave and ±1-octave points; only then fit width against raw.
- Do not select Q candidates from DCP680's `raw=112/224/311` values as if they
  were ZAC standard-Q values without runtime width confirmation.
