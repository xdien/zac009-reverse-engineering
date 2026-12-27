/**
 * Time-alignment local model helpers.
 *
 * Everything here is a local model/calculator; none of these values are read
 * from or written to a device. The core codec exposes two separate INFERRED
 * interpretations of `r31[4:6]`:
 *
 * - Core provisional 48 kHz fit: `delay_seconds = raw / 48000` (INFERRED).
 * - DCP680 host-formatter hypothesis: `raw < 100 -> raw * 0.1 ms`;
 *   `raw >= 100 -> raw - 90 ms` (INFERRED, legacy `unverified-peer`).
 *
 * Functional delay is VERIFIED_RUNTIME only on H3 Bank04 block 2 r31 for
 * tested raw `{0, 5, 10, 20}`. Maximum delay and persistence are UNKNOWN.
 *
 * Proposed-delay calculator:
 *   delay = (reference_distance - speaker_distance) / speed_of_sound
 * with the farthest speaker as the default reference and the ideal-gas speed
 * of sound anchored to the core's 343.0 m/s at 20 °C:
 *   c(T) = 343.0 * sqrt((273.15 + T) / 293.15) m/s.
 */

import { roundTiesEven } from "./peqMath";

export const CORE_SPEED_OF_SOUND_20C_M_S = 343.0;
export const CM_PER_MS_AT_20C = 34.3;
export const CM_PER_INCH = 2.54;
export const TIME_ALIGNMENT_SAMPLE_RATE_HZ = 48000;
export const TIME_ALIGNMENT_VERIFIED_RAW_VALUES = [0, 5, 10, 20] as const;
export const TIME_ALIGNMENT_RAW_MIN = 0;
export const TIME_ALIGNMENT_RAW_MAX = 0xffff;

export const SPEED_OF_SOUND_FORMULA =
  "c(T) = 343.0 × sqrt((273.15 + T) / 293.15) m/s (ideal-gas model anchored to the core 343.0 m/s at 20 °C)";
export const DISTANCE_HYPOTHESIS_NOTE =
  "1 ms of air propagation = 34.3 cm assuming 343 m/s at 20 °C; environmental/speed-of-sound hypothesis only";
export const DCP680_HYPOTHESIS =
  "DCP680 time formatter verified-static: raw<100 -> raw*0.1 ms; raw>=100 -> (raw-100)+10.0 ms = raw-90 ms; UI clamp [0,960] candidate; no ms->raw parser found; not live-verified for ZAC-009";
export const CORE_48K_MODEL_NOTE =
  "Core provisional encoding: delay_seconds = raw / 48000 (48 kHz assumed; INFERRED, not independently verified)";
export const DCP680_MODEL_NOTE =
  "DCP680 formatter hypothesis: raw<100 -> raw*0.1 ms; raw>=100 -> raw-90 ms (INFERRED, legacy unverified-peer)";
export const DELAY_CALCULATOR_NOTE =
  "Local proposed-delay model: delay = (reference_distance − speaker_distance) / speed_of_sound; farthest speaker by default (ties → lowest H-number); local model values, not device values.";
export const DELAY_ROUNDING_RULE =
  "Display rounding: ms to 3 decimals, cm/in to 2 decimals (round half up on non-negative results); calculations use unrounded precision; raw encoding rounds ties-to-even per core.";

export type DistanceUnit = "cm" | "in";
export type DelayDisplayUnit = "ms" | "cm" | "in";
export type TimeEncodingModel = "core48k" | "dcp680";

export const TIME_ENCODING_MODEL_LABELS: Record<TimeEncodingModel, string> = {
  core48k: "Core provisional 48 kHz (INFERRED)",
  dcp680: "DCP680 formatter hypothesis (INFERRED)",
};

/** Speed of sound at ambient temperature `tempC` in m/s, or NaN if invalid. */
export function speedOfSoundMps(tempC: number): number {
  if (!Number.isFinite(tempC) || tempC <= -273.15) {
    return Number.NaN;
  }
  return CORE_SPEED_OF_SOUND_20C_M_S * Math.sqrt((273.15 + tempC) / 293.15);
}

/** Convert a distance in cm/in to metres. */
export function distanceToMeters(value: number, unit: DistanceUnit): number {
  if (unit === "cm") {
    return value / 100;
  }
  return value * CM_PER_INCH / 100;
}

/** Convert metres to cm/in. */
export function metersToDistance(meters: number, unit: DistanceUnit): number {
  const cm = meters * 100;
  return unit === "cm" ? cm : cm / CM_PER_INCH;
}

/** Convert a proposed delay (seconds) to a display unit. */
export function delayToDisplay(
  delaySeconds: number,
  speedMps: number,
  unit: DelayDisplayUnit,
): number {
  if (unit === "ms") {
    return delaySeconds * 1000;
  }
  const meters = delaySeconds * speedMps;
  return metersToDistance(meters, unit);
}

/**
 * Explicit display rounding: fixed decimals via round-half-up on the
 * magnitude for non-negative values (documented in `DELAY_ROUNDING_RULE`).
 */
export function roundHalfUp(value: number, digits: number): number {
  const factor = 10 ** digits;
  const scaled = Math.abs(value) * factor;
  const rounded =
    Math.floor(scaled + 0.5 + Number.EPSILON * Math.max(1, scaled)) / factor;
  return value < 0 ? -rounded : rounded;
}

export function formatDelayValue(value: number, unit: DelayDisplayUnit): string {
  if (!Number.isFinite(value)) {
    return "n/a";
  }
  const decimals = unit === "ms" ? 3 : 2;
  const rounded = roundHalfUp(value, decimals);
  const rendered = rounded.toFixed(decimals);
  return Object.is(Number(rendered), -0) || rendered === "-0.000" || rendered === "-0.00"
    ? rendered.replace("-", "")
    : rendered;
}

/** Parse a strict finite number from text; empty -> null with error. */
export function parseFiniteNumber(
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

/** Whether a raw value is in the H3-tested policy set `{0, 5, 10, 20}`. */
export function isPolicyVerifiedTimeRaw(raw: number): boolean {
  return (
    Number.isInteger(raw) &&
    (TIME_ALIGNMENT_VERIFIED_RAW_VALUES as readonly number[]).includes(raw)
  );
}

/** Core provisional 48 kHz delay ms for a raw value: `raw / 48`. */
export function coreInferredDelayMsFromRaw(raw: number): number {
  return (raw / TIME_ALIGNMENT_SAMPLE_RATE_HZ) * 1000;
}

/** DCP680 hypothetical delay ms for a raw value (no clamp). */
export function dcp680DelayMsFromRaw(raw: number): number {
  return raw < 100 ? raw * 0.1 : raw - 90;
}

/** Core provisional 48 kHz raw from delay ms; null/error if out of u16. */
export function core48kRawFromDelayMs(
  delayMs: number,
): { value: number } | { error: string } {
  if (!Number.isFinite(delayMs) || delayMs < 0) {
    return { error: "Delay must be a non-negative finite number of ms." };
  }
  const maxMs = (TIME_ALIGNMENT_RAW_MAX / TIME_ALIGNMENT_SAMPLE_RATE_HZ) * 1000;
  if (delayMs > maxMs) {
    return {
      error: `Delay ${delayMs} ms exceeds the u16 48 kHz ceiling ${maxMs} ms (raw 65535); not clamped.`,
    };
  }
  const raw = roundTiesEven(delayMs * 48);
  if (!Number.isFinite(raw) || raw < 0 || raw > TIME_ALIGNMENT_RAW_MAX) {
    return { error: `Delay ${delayMs} ms maps outside u16 raw range; not clamped.` };
  }
  return { value: raw };
}

/** DCP680-hypothesis raw from delay ms (inverse of decode_ms), no clamp. */
export function dcp680RawFromDelayMs(
  delayMs: number,
): { value: number } | { error: string } {
  if (!Number.isFinite(delayMs) || delayMs < 0) {
    return { error: "Delay must be a non-negative finite number of ms." };
  }
  if (delayMs < 10) {
    const raw = roundTiesEven(delayMs * 10);
    if (!Number.isFinite(raw) || raw < 0 || raw > 99) {
      return {
        error: `Delay ${delayMs} ms maps outside DCP680 sub-10 ms raw range 0..=99; not clamped.`,
      };
    }
    return { value: raw };
  }
  const raw = roundTiesEven(delayMs + 90);
  if (!Number.isFinite(raw) || raw < 100 || raw > TIME_ALIGNMENT_RAW_MAX) {
    return {
      error: `Delay ${delayMs} ms maps outside DCP680 raw range 100..=65535; not clamped.`,
    };
  }
  return { value: raw };
}

export function rawFromDelayMs(
  delayMs: number,
  model: TimeEncodingModel,
): { value: number } | { error: string } {
  return model === "core48k"
    ? core48kRawFromDelayMs(delayMs)
    : dcp680RawFromDelayMs(delayMs);
}

export interface TimeRawValidation {
  errors: string[];
  policyErrors: string[];
  transportValid: boolean;
  policyValid: boolean;
  raw: number | null;
}

/**
 * Validate a manual `r31[4:6]` time raw draft. Transport range is u16
 * 0..=65535; Phase 1 policy for r31 time is only `{0, 5, 10, 20}`. Values
 * outside policy are flagged and never clamped.
 */
export function validateTimeRawText(text: string): TimeRawValidation {
  const trimmed = text.trim();
  if (trimmed.length === 0) {
    return {
      errors: ["Time raw is required."],
      policyErrors: [],
      transportValid: false,
      policyValid: false,
      raw: null,
    };
  }
  const value = Number(trimmed);
  if (!Number.isFinite(value) || !Number.isInteger(value)) {
    return {
      errors: ["Time raw must be an integer in 0..=65535 (u16 transport range)."],
      policyErrors: [],
      transportValid: false,
      policyValid: false,
      raw: null,
    };
  }
  if (value < TIME_ALIGNMENT_RAW_MIN || value > TIME_ALIGNMENT_RAW_MAX) {
    return {
      errors: [
        `Time raw ${value} is outside u16 transport range 0..=65535 (not clamped).`,
      ],
      policyErrors: [],
      transportValid: false,
      policyValid: false,
      raw: null,
    };
  }
  const policyValid = isPolicyVerifiedTimeRaw(value);
  const policyErrors = policyValid
    ? []
    : [
        `Time raw ${value} is transport-valid (u16) but outside the H3-tested policy set {0, 5, 10, 20}; local draft is not valid for apply (not clamped).`,
      ];
  return {
    errors: [],
    policyErrors,
    transportValid: true,
    policyValid,
    raw: value,
  };
}

export interface DelayCalculatorInputs {
  distances: Record<string, string>;
  distanceUnit: DistanceUnit;
  outputUnit: DelayDisplayUnit;
  temperatureC: string;
  /** `"auto"` selects the farthest speaker; otherwise a channel label. */
  reference: string;
  encodingModel: TimeEncodingModel;
}

export interface DelayResultRow {
  channel: string;
  distanceMeters: number | null;
  referenceChannel: string | null;
  referenceDistanceMeters: number | null;
  delaySeconds: number | null;
  displayValue: number | null;
  displayText: string;
  outOfPolicyReasons: string[];
  derivedRaw: number | null;
  rawOutOfPolicyReason: string | null;
  policyValidForApply: boolean;
}

export interface DelayCalculatorResult {
  errors: string[];
  speedOfSoundMps: number | null;
  referenceMode: "auto" | "explicit";
  referenceChannel: string | null;
  rows: DelayResultRow[];
}

/**
 * Compute proposed per-channel delays from local distance inputs.
 *
 * Negative delays (a speaker farther than an explicit reference) and raw
 * values outside the tested policy set are flagged, never clamped.
 */
export function computeProposedDelays(
  channels: readonly string[],
  inputs: DelayCalculatorInputs,
): DelayCalculatorResult {
  const errors: string[] = [];
  const tempParsed = parseFiniteNumber(inputs.temperatureC, "Ambient temperature");
  let speed: number | null = null;
  if ("error" in tempParsed) {
    errors.push(tempParsed.error);
  } else {
    const computed = speedOfSoundMps(tempParsed.value);
    if (!Number.isFinite(computed)) {
      errors.push(
        `Ambient temperature ${inputs.temperatureC.trim()} °C is invalid; must be above absolute zero (-273.15 °C).`,
      );
    } else {
      speed = computed;
    }
  }

  const distancesMeters: Record<string, number | null> = {};
  for (const channel of channels) {
    const rawText = inputs.distances[channel] ?? "";
    const parsed = parseFiniteNumber(rawText, `Distance for ${channel}`);
    if ("error" in parsed) {
      errors.push(parsed.error);
      distancesMeters[channel] = null;
    } else if (parsed.value < 0) {
      errors.push(
        `Distance for ${channel} (${rawText.trim()} ${inputs.distanceUnit}) must be non-negative; negative distance is not clamped.`,
      );
      distancesMeters[channel] = null;
    } else {
      distancesMeters[channel] = distanceToMeters(parsed.value, inputs.distanceUnit);
    }
  }

  const explicitReference = inputs.reference !== "auto";
  if (explicitReference && !channels.includes(inputs.reference)) {
    errors.push(`Reference output ${inputs.reference} is not a known H1..H10 channel.`);
  }

  let referenceChannel: string | null = null;
  if (explicitReference) {
    referenceChannel = channels.includes(inputs.reference) ? inputs.reference : null;
  } else {
    let maxDistance = Number.NEGATIVE_INFINITY;
    for (const channel of channels) {
      const distance = distancesMeters[channel];
      if (distance !== null && distance !== undefined && distance > maxDistance) {
        maxDistance = distance;
        referenceChannel = channel;
      }
    }
  }

  const referenceDistance =
    referenceChannel !== null ? distancesMeters[referenceChannel] ?? null : null;

  const rows: DelayResultRow[] = channels.map((channel) => {
    const distance = distancesMeters[channel] ?? null;
    const refForChannel = referenceChannel;
    const refDistance = referenceDistance;
    if (speed === null || distance === null || refDistance === null) {
      return {
        channel,
        distanceMeters: distance,
        referenceChannel: refForChannel,
        referenceDistanceMeters: refDistance,
        delaySeconds: null,
        displayValue: null,
        displayText: "n/a",
        outOfPolicyReasons: [],
        derivedRaw: null,
        rawOutOfPolicyReason: null,
        policyValidForApply: false,
      };
    }

    const delaySeconds = (refDistance - distance) / speed;
    const displayValue = delayToDisplay(delaySeconds, speed, inputs.outputUnit);
    const displayText = formatDelayValue(displayValue, inputs.outputUnit);
    const outOfPolicyReasons: string[] = [];
    if (delaySeconds < 0) {
      outOfPolicyReasons.push(
        "Negative delay: this output is farther than the selected reference; flagged and not clamped.",
      );
    }

    let derivedRaw: number | null = null;
    let rawOutOfPolicyReason: string | null = null;
    if (delaySeconds < 0) {
      rawOutOfPolicyReason = "No raw value: negative delay requires an adjustment on the reference side.";
    } else {
      const encoded = rawFromDelayMs(delaySeconds * 1000, inputs.encodingModel);
      if ("error" in encoded) {
        rawOutOfPolicyReason = encoded.error;
      } else {
        derivedRaw = encoded.value;
        if (!isPolicyVerifiedTimeRaw(derivedRaw)) {
          rawOutOfPolicyReason = `Raw ${derivedRaw} is outside the H3-tested policy set {0, 5, 10, 20}; not valid for apply (not clamped).`;
        }
      }
    }
    const policyValidForApply =
      outOfPolicyReasons.length === 0 &&
      derivedRaw !== null &&
      rawOutOfPolicyReason === null;

    return {
      channel,
      distanceMeters: distance,
      referenceChannel: refForChannel,
      referenceDistanceMeters: refDistance,
      delaySeconds,
      displayValue,
      displayText,
      outOfPolicyReasons,
      derivedRaw,
      rawOutOfPolicyReason,
      policyValidForApply,
    };
  });

  return {
    errors,
    speedOfSoundMps: speed,
    referenceMode: explicitReference ? "explicit" : "auto",
    referenceChannel,
    rows,
  };
}
