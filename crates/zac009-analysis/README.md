# `zac009-analysis` — Phase 4A offline measurement analysis foundation

Pure `std`-only Rust library (no external crates, `unsafe_code = "forbid"`)
for offline measurement/DSP analysis in ZAC Studio. It has **no** filesystem,
network, audio-device, HID, USB or UART access and **no** UI/Tauri dependency.
Every entry point works on caller-supplied values, `&[f64]`, `&[u8]` or `&str`.

## Scope (Phase 4A, P4-01)

| Module | Responsibility |
|---|---|
| `peq_response` | Shared nominal RBJ peaking-biquad model (`H(e^{jw})`, dB, phase), bandwidth/Q mapping, cascade, frequency grids. The simulator re-exports this module, so one implementation serves both crates. |
| `grid` | Deterministic log-spaced frequency grids, validation, monotonic/dedupe helpers, log-frequency linear dB interpolation. |
| `units` | Validated dB/linear magnitude, phase degree/radian and Hz-to-rad/sample conversions. |
| `fft` | Deterministic radix-2 FFT/IFFT with explicit zero-pad/truncate policy and metadata; bounded input size. |
| `window` | Periodic Rectangular/Hann/Hamming/Blackman-Harris windows with coherent gain and ENBW metadata; one-sided magnitude/dB spectrum. |
| `transfer` | Regularized FFT transfer-function/impulse-response estimation from equal-length, same-rate input/output blocks; diagnostics; multi-frame magnitude-squared coherence. |
| `wav` | Pure-byte RIFF/WAVE validation and decoding for 16/24/32-bit PCM and 32-bit IEEE float, mono/multichannel. |
| `measurement` | Typed measurement/metadata model and strict CSV import from `&str`/bytes with declared units. |

## Evidence and label limits

- The PEQ response is the documented **INFERRED_NOMINAL_MODEL** (standard RBJ
  peaking EQ, `Q = sqrt(2^N) / (2^N - 1)`, raw bandwidth candidate
  `oct = round(raw*0.01 + 0.05, 4)`, configurable `sample_rate_hz` defaulting
  to 48 kHz). It is always labeled `nominal-unmeasured` with `measured = false`
  and is **never** a measured, calibrated or hardware-verified response.
  Sample rate, exact DSP topology/Q and full operating range remain inferred;
  runtime PEQ evidence is limited to H3 Bank04 block2 r17 (TEST-010/012/013).
- Transfer responses and coherence are **relative, uncalibrated** estimates
  from the provided blocks (`calibrated_spl = false`). They are not calibrated
  SPL and not absolute accuracy claims. Single-frame transfer diagnostics
  report `coherence: None` because coherence cannot be estimated truthfully
  from one input/output pair; use `estimate_coherence` with >= 2 frame pairs.
- Imported WAV/CSV levels are uncalibrated/relative. CSV metadata such as
  `mic:`/`calibration:` is recorded as text only; `spl_calibrated` is always
  `false` and warnings state that calibration metadata was not validated.
- Unsupported/compressed WAV encodings, malformed headers/chunks, non-finite
  values, duplicate/non-monotonic frequencies, undeclared/unsupported CSV units
  and out-of-range parameters return typed errors. Values are never silently
  clamped or extrapolated.

## Numerical algorithms and limits

- **PEQ validation/stability:** positive finite sample rate, positive finite
  frequencies `<= fs/2`, center `< fs/2`, finite gain, positive finite Q or
  octave bandwidth `(0, 64]`, raw bandwidth integer `0..=65535`. Extreme gains
  whose coefficients overflow finite `f64` return `ModelOverflow` instead of
  NaN/Inf. `freq == Nyquist` is allowed for the query frequency; `center ==
  Nyquist` is rejected. Cascade validates all bands even for an empty
  frequency slice; empty band lists produce unity complex / `0.0` dB.
- **FFT:** radix-2 Cooley-Tukey in `f64` with a hard maximum transform length
  `MAX_FFT_LENGTH = 2^22`. Arbitrary length inputs use an explicit
  `FftLengthPolicy`: `ZeroPad` to the next power of two or `Truncate` to the
  previous power of two (trailing samples are still checked for finiteness).
  `IFFT` divides by `N`. Empty, non-power-of-two (core), oversized or
  non-finite inputs return `SignalError`.
- **Windows/spectrum:** periodic windows (`Hann = 0.5 - 0.5 cos(2*pi*n/N)`,
  etc.). A single-sample window is defined as `[1.0]`. One-sided magnitudes
  normalize a bin-centered sinusoid of amplitude `A` to `A` using coherent
  gain (DC/Nyquist by `1/sum(w)`, interior bins by `2/sum(w)`); zero magnitude
  maps to `-inf` dB. This is relative amplitude, not SPL.
- **Transfer:** `H[k] = Y[k] conj(X[k]) / (|X[k]|^2 + lambda)` with `lambda =
  absolute_regularization + relative_regularization * max_k |X[k]|^2`.
  Default `fft_length` is the next power of two of `2 * input_len` (room for
  impulse response without circular wrap for typical cases); callers can set an
  explicit power-of-two `>= input_len`. Zero denominators force `H[k] = 0`
  with diagnostic flags rather than NaN/Inf; input RMS at or below
  `min_input_rms` is rejected (`LowInputEnergy`). Impulse response is the
  circular IFFT of `H` (flagged `CircularImpulseResponse`). Coherence is
  Welch-style without overlap over >= 2 equal-length frame pairs, biased for
  small frame counts and clamped to `[0, 1]` only against rounding.
- **WAV:** supports PCM 16/24/32-bit little-endian and 32-bit IEEE float,
  1..=64 channels, strict exact RIFF size, bounds/padding checks, `fmt `
  consistency (block align/byte rate), data alignment, frame cap 8,000,000 and
  16 MiB byte cap. Integer PCM normalizes by `2^(bits-1)` to `[-1, 1)`;
  float samples are kept raw (never clamped) and must be finite; values outside
  `[-1, 1]` produce a warning. Samples are interleaved frame-major; use
  `WavFile::channel(index)` to extract one channel. `WavFile.calibrated_spl` is
  always `false`.
- **CSV:** UTF-8 (optional BOM), 4 MiB/100,000-row caps. Optional metadata
  lines before the header use `# key: value` with keys `source`, `provenance`,
  `sample_rate_hz`, `mic`, `calibration` (other `#` lines without `:` are
  plain comments). Header requires `frequency_hz`, exactly one of
  `magnitude_db`/`magnitude_linear`, and optionally one of
  `phase_deg`/`phase_rad` (columns may be in any order; units are declared in
  the column name, unsupported unit names are rejected). Data rows must be
  non-empty, finite, strictly ascending in frequency, with no interior blank
  rows; when `sample_rate_hz` is declared, frequencies must be `<= fs/2`.
  `Measurement::magnitude_db()`/`phase_radians()` convert to canonical units;
  `metadata.spl_calibrated` is always `false`.

## Acquisition adapter boundary (Phase 4A)

No capture implementation exists in this phase and no live microphone,
playback, audio device or network path is touched. A future acquisition
adapter (desktop `cpal` or mobile adapter, selected/validated separately under
owner approval) is expected to be a **separate layer** that only produces:

- calibrated-out false raw sample blocks with explicit `sample_rate_hz`,
  channel layout and finite-sample validation suitable for `transfer` and
  `wav::WavFile`-like buffers; and/or
- `Measurement`-shaped frequency/level data with explicit units and mic/SPL
  calibration metadata.

Analysis code must not depend on capture types, and live captures must not be
labeled calibrated SPL unless a real calibration chain is supplied and
validated. Phase 4A accepts only imported/offline data.

## Fixtures

`tests/fixtures/measurement_synthetic.csv` is a `SYNTHETIC` fixture generated
from the nominal RBJ model for import tests (provenance inside the file). No
real capture data is copied. WAV test files are constructed in tests as
synthetic byte buffers.

## Tests / checks

```bash
export PATH="$HOME/.cargo/bin:$PATH"
CARGO_TARGET_DIR=/tmp/zac-studio-target cargo fmt --all -- --check
CARGO_TARGET_DIR=/tmp/zac-studio-target cargo clippy --workspace --all-targets --offline -- -D warnings
CARGO_TARGET_DIR=/tmp/zac-studio-target cargo test --workspace --offline
PYTHON_BIN=python3 ./scripts/ci.sh
```

The crate adds no third-party dependencies. `zac009-simulator` now depends on
`zac009-analysis` so its `peq_response` module re-exports the single shared
implementation without changing simulator public API, labels or errors.
