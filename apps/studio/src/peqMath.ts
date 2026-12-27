/**
 * Nominal PEQ response model + PEQ codec parity helpers.
 *
 * This is a faithful TypeScript port of
 * `python-zac009/zac009_sdk/peq_response.py` and
 * `crates/zac009-simulator/src/peq_response.rs`:
 * standard RBJ peaking biquad with octave-bandwidth
 * `Q = sqrt(2**N) / (2**N - 1)` and assumed sample rate 48 kHz.
 *
 * The result is an INFERRED nominal model — not a calibrated hardware
 * measurement and not evidence about ZAC-009 DSP internals. Runtime PEQ
 * evidence is limited to H3 Bank04 block 2 r17 (TEST-010/012/013).
 */

import { patchU16LeHex } from "./byteHex";

export const PEQ_SAMPLE_RATE_HZ = 48000;
export const PEQ_RESPONSE_MODEL =
  "RBJ peaking biquad with octave-bandwidth Q = sqrt(2**N)/(2**N - 1)";
export const PEQ_RESPONSE_CLASSIFICATION = "INFERRED_NOMINAL_MODEL";
export const PEQ_RESPONSE_LABEL = "nominal-unmeasured";
export const PEQ_RESPONSE_ASSUMPTIONS =
  "Nominal/inferred model, not calibrated hardware fact: standard RBJ peaking EQ, octave-bandwidth Q = sqrt(2**N)/(2**N - 1), fs=48000 Hz assumed. Tested PEQ runtime evidence is limited to H3 Bank04 block2 r17 (TEST-010/012/013).";

export const PEQ_FREQ_MIN_HZ = 20;
export const PEQ_FREQ_MAX_HZ = 20000;
export const PEQ_GAIN_RAW_MIN = 0;
export const PEQ_GAIN_RAW_MAX = 1200;
export const PEQ_BANDWIDTH_RAW_MIN = 0;
export const PEQ_BANDWIDTH_RAW_MAX = 1000;
export const PEQ_GAIN_OFFSET_DB = 60;
export const PEQ_GAIN_STEP_DB = 0.1;
export const PEQ_BANDWIDTH_STEP_OCT = 0.01;
export const PEQ_BANDWIDTH_OFFSET_OCT = 0.05;

export const PEQ_RUNTIME_TESTED_FREQ_HZ = [775, 1250] as const;
export const PEQ_RUNTIME_TESTED_GAIN_RAW = [540, 593] as const;
export const PEQ_RUNTIME_TESTED_BANDWIDTH_RAW = [112, 224] as const;

export interface PeqCurveBand {
  freqHz: number;
  gainDb: number;
  bandwidthRaw: number;
}

/**
 * Round to nearest integer with ties to even, matching Python `round(x)` and
 * Rust `f64::round_ties_even` on IEEE-754 binary values.
 */
export function roundTiesEven(value: number): number {
  if (!Number.isFinite(value)) {
    return Number.NaN;
  }
  const floor = Math.floor(value);
  const diff = value - floor;
  if (diff < 0.5) {
    return floor;
  }
  if (diff > 0.5) {
    return floor + 1;
  }
  return floor % 2 === 0 ? floor : floor + 1;
}

/** Python-equivalent `round(value, digits)` for the small digit counts used. */
export function roundToDecimals(value: number, digits: number): number {
  if (!Number.isFinite(value)) {
    return value;
  }
  return Number(value.toFixed(digits));
}

/** INFERRED gain decode: `round(raw * 0.1 - 60.0, 4)` dB. */
export function gainRawToDb(raw: number): number {
  return roundToDecimals(raw * PEQ_GAIN_STEP_DB - PEQ_GAIN_OFFSET_DB, 4);
}

/** INFERRED gain encode: `round_ties_even((db + 60.0) / 0.1)`. */
export function gainDbToRaw(db: number): number {
  return roundTiesEven((db + PEQ_GAIN_OFFSET_DB) / PEQ_GAIN_STEP_DB);
}

/** INFERRED bandwidth decode: `round(raw * 0.01 + 0.05, 4)` octaves. */
export function bandwidthRawToOct(raw: number): number {
  return roundToDecimals(
    raw * PEQ_BANDWIDTH_STEP_OCT + PEQ_BANDWIDTH_OFFSET_OCT,
    4,
  );
}

/** INFERRED bandwidth encode: `round_ties_even((oct - 0.05) / 0.01)`. */
export function bandwidthOctToRaw(octaves: number): number {
  return roundTiesEven(
    (octaves - PEQ_BANDWIDTH_OFFSET_OCT) / PEQ_BANDWIDTH_STEP_OCT,
  );
}

/** Nominal octave-bandwidth to Q: `sqrt(2**N) / (2**N - 1)`. */
export function bandwidthOctToQ(octaves: number): number {
  if (!Number.isFinite(octaves) || octaves <= 0 || octaves > 64) {
    return Number.NaN;
  }
  const octPower = 2 ** octaves;
  return Math.sqrt(octPower) / (octPower - 1);
}

/** Format a decoded gain dB value with consistent 0.1 dB precision. */
export function formatPeqGainDb(db: number): string {
  const normalized = Object.is(db, -0) ? 0 : db;
  return normalized.toFixed(1);
}

/** Format a decoded octave bandwidth value with consistent 0.01 Oct precision. */
export function formatPeqOctaves(octaves: number): string {
  return octaves.toFixed(2);
}

/** Format derived Q (nominal model) to 3 decimals. */
export function formatPeqQ(q: number | null): string {
  return q !== null && Number.isFinite(q) ? q.toFixed(3) : "n/a";
}

/**
 * Nominal RBJ peaking-EQ response in dB at one frequency.
 *
 * Validates like the Python/Rust reference: positive finite sample rate and
 * frequencies, `freq <= fs/2`, `center < fs/2`, finite gain, and positive
 * octave bandwidth <= 64. Throws `RangeError` on invalid inputs.
 */
export function peqBandResponseDb(
  freqHz: number,
  centerHz: number,
  gainDb: number,
  bandwidthRaw: number,
  sampleRateHz: number = PEQ_SAMPLE_RATE_HZ,
): number {
  if (!Number.isFinite(sampleRateHz) || sampleRateHz <= 0) {
    throw new RangeError("sample_rate_hz must be > 0");
  }
  if (!Number.isFinite(freqHz) || freqHz <= 0) {
    throw new RangeError("freq_hz must be > 0");
  }
  if (!Number.isFinite(centerHz) || centerHz <= 0) {
    throw new RangeError("center_hz must be > 0");
  }
  const nyquist = sampleRateHz / 2;
  if (freqHz > nyquist) {
    throw new RangeError(`freq_hz ${freqHz} exceeds Nyquist ${nyquist}`);
  }
  if (centerHz >= nyquist) {
    throw new RangeError(`center_hz ${centerHz} must be below Nyquist ${nyquist}`);
  }
  if (!Number.isFinite(gainDb)) {
    throw new RangeError("gain_db must be finite");
  }
  if (!Number.isInteger(bandwidthRaw) || bandwidthRaw < 0 || bandwidthRaw > 0xffff) {
    throw new RangeError("bandwidth_raw must be a u16 integer");
  }
  const octaves = bandwidthRawToOct(bandwidthRaw);
  const q = bandwidthOctToQ(octaves);
  if (!Number.isFinite(q) || q <= 0) {
    throw new RangeError("bandwidth_oct must be > 0");
  }

  const amp = 10 ** (gainDb / 40);
  const w0 = (2 * Math.PI * centerHz) / sampleRateHz;
  const w = (2 * Math.PI * freqHz) / sampleRateHz;
  const alpha = Math.sin(w0) / (2 * q);
  const b0 = 1 + alpha * amp;
  const b1 = -2 * Math.cos(w0);
  const b2 = 1 - alpha * amp;
  const a0 = 1 + alpha / amp;
  const a1 = -2 * Math.cos(w0);
  const a2 = 1 - alpha / amp;

  const z1Re = Math.cos(-w);
  const z1Im = Math.sin(-w);
  const z2Re = z1Re * z1Re - z1Im * z1Im;
  const z2Im = 2 * z1Re * z1Im;
  const numRe = b0 + b1 * z1Re + b2 * z2Re;
  const numIm = b1 * z1Im + b2 * z2Im;
  const denRe = a0 + a1 * z1Re + a2 * z2Re;
  const denIm = a1 * z1Im + a2 * z2Im;
  const denomMag2 = denRe * denRe + denIm * denIm;
  const divRe = (numRe * denRe + numIm * denIm) / denomMag2;
  const divIm = (numIm * denRe - numRe * denIm) / denomMag2;
  const magnitude = Math.hypot(divRe, divIm);
  if (magnitude <= 0) {
    return Number.NEGATIVE_INFINITY;
  }
  return 20 * Math.log10(magnitude);
}

/** Sum nominal peaking-EQ responses for a list of bands at one frequency. */
export function summedPeqResponseDb(
  freqHz: number,
  bands: readonly PeqCurveBand[],
  sampleRateHz: number = PEQ_SAMPLE_RATE_HZ,
): number {
  let total = 0;
  for (const band of bands) {
    total += peqBandResponseDb(
      freqHz,
      band.freqHz,
      band.gainDb,
      band.bandwidthRaw,
      sampleRateHz,
    );
  }
  return total;
}

/** Whether a band's raw words are inside the Phase 1 write policy ranges. */
export function isCurveBandInPolicy(band: PeqCurveBand): boolean {
  return (
    Number.isInteger(band.freqHz) &&
    band.freqHz >= PEQ_FREQ_MIN_HZ &&
    band.freqHz <= PEQ_FREQ_MAX_HZ &&
    Number.isFinite(band.gainDb) &&
    Number.isInteger(band.bandwidthRaw) &&
    band.bandwidthRaw >= PEQ_BANDWIDTH_RAW_MIN &&
    band.bandwidthRaw <= PEQ_BANDWIDTH_RAW_MAX
  );
}

/** Build a logarithmic frequency grid from `minHz` to `maxHz` inclusive. */
export function buildLogFreqGrid(
  minHz: number = PEQ_FREQ_MIN_HZ,
  maxHz: number = PEQ_FREQ_MAX_HZ,
  count: number = 121,
): number[] {
  if (count < 2) {
    return [minHz];
  }
  const ratio = maxHz / minHz;
  const out: number[] = [];
  for (let index = 0; index < count; index += 1) {
    out.push(minHz * ratio ** (index / (count - 1)));
  }
  return out;
}

export interface PeqBandFieldDraft {
  freqHz: string;
  gainDb: string;
  bandwidthOct: string;
}

export interface PeqDraftFieldErrors {
  freqHz?: string;
  gainDb?: string;
  bandwidthOct?: string;
}

export interface ResolvedPeqBand {
  draft: PeqBandFieldDraft;
  errors: PeqDraftFieldErrors;
  valid: boolean;
  freqRaw: number | null;
  gainRaw: number | null;
  bandwidthRaw: number | null;
  freqHz: number | null;
  gainDb: number | null;
  bandwidthOct: number | null;
  q: number | null;
  proposedRawHex: string | null;
}

/** Canonical input strings for a decoded PEQ band. */
export function initialPeqDraftFields(band: {
  freq: { raw: number };
  gain: { raw: number };
  bandwidth: { raw: number };
}): PeqBandFieldDraft {
  return {
    freqHz: String(band.freq.raw),
    gainDb: formatPeqGainDb(gainRawToDb(band.gain.raw)),
    bandwidthOct: formatPeqOctaves(bandwidthRawToOct(band.bandwidth.raw)),
  };
}

function parseNumericField(
  text: string,
  label: string,
): { value: number } | { error: string } {
  const trimmed = text.trim();
  if (trimmed.length === 0) {
    return { error: `${label} is required.` };
  }
  const value = Number(trimmed);
  if (!Number.isFinite(value)) {
    return { error: `${label} must be a finite number.` };
  }
  return { value };
}

/**
 * Validate one band draft against the Phase 1 PEQ policy without clamping.
 *
 * Policy: frequency 20..=20000 Hz (integer), gain raw 0..=1200, bandwidth
 * raw 0..=1000. Out-of-range values produce field errors and an invalid
 * draft; no byte is silently rewritten. Pad bytes (`+6..+7`) are preserved
 * by the local RMW preview.
 */
export function resolvePeqBandDraft(
  originalRawHex: string,
  fields: PeqBandFieldDraft,
): ResolvedPeqBand {
  const errors: PeqDraftFieldErrors = {};
  let freqRaw: number | null = null;
  let gainRaw: number | null = null;
  let bandwidthRaw: number | null = null;
  let freqHz: number | null = null;
  let gainDb: number | null = null;
  let bandwidthOct: number | null = null;
  let q: number | null = null;

  const freqParsed = parseNumericField(fields.freqHz, "Frequency");
  if ("error" in freqParsed) {
    errors.freqHz = freqParsed.error;
  } else if (!Number.isInteger(freqParsed.value)) {
    errors.freqHz = `Frequency ${fields.freqHz.trim()} Hz must be an integer (20..=20000 Hz).`;
  } else if (
    freqParsed.value < PEQ_FREQ_MIN_HZ ||
    freqParsed.value > PEQ_FREQ_MAX_HZ
  ) {
    errors.freqHz = `Frequency ${freqParsed.value} Hz is outside policy range 20..=20000 Hz (not clamped).`;
  } else {
    freqRaw = freqParsed.value;
    freqHz = freqParsed.value;
  }

  const gainParsed = parseNumericField(fields.gainDb, "Gain");
  if ("error" in gainParsed) {
    errors.gainDb = gainParsed.error;
  } else {
    const raw = gainDbToRaw(gainParsed.value);
    if (!Number.isFinite(raw)) {
      errors.gainDb = "Gain must be a finite number.";
    } else if (raw < PEQ_GAIN_RAW_MIN || raw > PEQ_GAIN_RAW_MAX) {
      errors.gainDb = `Gain ${fields.gainDb.trim()} dB maps to raw ${raw}, outside policy range 0..=1200 (not clamped).`;
    } else {
      gainRaw = raw;
      gainDb = gainRawToDb(raw);
    }
  }

  const bandwidthParsed = parseNumericField(fields.bandwidthOct, "Bandwidth");
  if ("error" in bandwidthParsed) {
    errors.bandwidthOct = bandwidthParsed.error;
  } else {
    const raw = bandwidthOctToRaw(bandwidthParsed.value);
    if (!Number.isFinite(raw)) {
      errors.bandwidthOct = "Bandwidth must be a finite number.";
    } else if (
      raw < PEQ_BANDWIDTH_RAW_MIN ||
      raw > PEQ_BANDWIDTH_RAW_MAX
    ) {
      errors.bandwidthOct = `Bandwidth ${fields.bandwidthOct.trim()} Oct maps to raw ${raw}, outside policy range 0..=1000 (not clamped).`;
    } else {
      bandwidthRaw = raw;
      bandwidthOct = bandwidthRawToOct(raw);
      const derivedQ = bandwidthOctToQ(bandwidthOct);
      q = Number.isFinite(derivedQ) ? derivedQ : null;
    }
  }

  const valid =
    freqRaw !== null &&
    gainRaw !== null &&
    bandwidthRaw !== null &&
    Object.keys(errors).length === 0;

  let proposedRawHex: string | null = null;
  if (valid && freqRaw !== null && gainRaw !== null && bandwidthRaw !== null) {
    proposedRawHex = patchRecordHex(originalRawHex, {
      freqRaw,
      gainRaw,
      bandwidthRaw,
    });
  }

  return {
    draft: fields,
    errors,
    valid,
    freqRaw,
    gainRaw,
    bandwidthRaw,
    freqHz,
    gainDb,
    bandwidthOct,
    q,
    proposedRawHex,
  };
}

/**
 * Patch the three PEQ words in an 8-byte band record hex, preserving bytes
 * `+6..+7` (unknown pad) exactly.
 */
export function patchRecordHex(
  originalHex: string,
  values: { freqRaw: number; gainRaw: number; bandwidthRaw: number },
): string | null {
  return patchU16LeHex(originalHex, [
    { offset: 0, value: values.freqRaw },
    { offset: 2, value: values.gainRaw },
    { offset: 4, value: values.bandwidthRaw },
  ]);
}

export const PEQ_Q_FORMULA_NOTE =
  "Q = sqrt(2^N) / (2^N - 1) with N = octave bandwidth; source: zac009_sdk/peq_response.py and crates/zac009-simulator/src/peq_response.rs (nominal INFERRED model, not a calibrated ZAC-009 DSP fact).";
