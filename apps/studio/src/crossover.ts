/**
 * Crossover r32 local-draft helpers.
 *
 * Only HPF/LPF frequency words (`r32[0..1]` and `r32[4..5]`) are supported;
 * policy range is `1..=20000` Hz, no clamping. Type/slope/filter-code bytes
 * `2, 3, 6, 7` are UNKNOWN or unproven for ZAC-009 and are preserved verbatim.
 */

import { patchU16LeHex, selectBytesHex } from "./byteHex";

export const CROSSOVER_FREQ_MIN_HZ = 1;
export const CROSSOVER_FREQ_MAX_HZ = 20000;
export const CROSSOVER_PRESERVED_OFFSETS = [2, 3, 6, 7] as const;

export interface CrossoverDraft {
  hpfHz: string;
  lpfHz: string;
}

export interface CrossoverFieldErrors {
  hpfHz?: string;
  lpfHz?: string;
}

export interface CrossoverResolution {
  errors: CrossoverFieldErrors;
  valid: boolean;
  hpfRaw: number | null;
  lpfRaw: number | null;
  proposedRawHex: string | null;
  preservedBytesHex: string | null;
  changed: boolean;
}

export function initialCrossoverDraft(crossover: {
  hpfFreq: { raw: number };
  lpfFreq: { raw: number };
}): CrossoverDraft {
  return {
    hpfHz: String(crossover.hpfFreq.raw),
    lpfHz: String(crossover.lpfFreq.raw),
  };
}

function parseFreq(
  text: string,
  label: "HPF frequency" | "LPF frequency",
): { value: number } | { error: string } {
  const trimmed = text.trim();
  if (trimmed.length === 0) {
    return { error: `${label} is required.` };
  }
  const value = Number(trimmed);
  if (!Number.isFinite(value)) {
    return { error: `${label} must be a finite number.` };
  }
  if (!Number.isInteger(value)) {
    return { error: `${label} must be an integer in Hz (1..=20000).` };
  }
  if (value < CROSSOVER_FREQ_MIN_HZ || value > CROSSOVER_FREQ_MAX_HZ) {
    return {
      error: `${label} ${value} Hz is outside policy range 1..=20000 Hz (not clamped).`,
    };
  }
  return { value };
}

/** Validate a local crossover draft and build the RMW preview hex. */
export function resolveCrossoverDraft(
  originalRawHex: string,
  base: { hpfRaw: number; lpfRaw: number },
  draft: CrossoverDraft,
): CrossoverResolution {
  const errors: CrossoverFieldErrors = {};
  let hpfRaw: number | null = null;
  let lpfRaw: number | null = null;

  const hpf = parseFreq(draft.hpfHz, "HPF frequency");
  if ("error" in hpf) {
    errors.hpfHz = hpf.error;
  } else {
    hpfRaw = hpf.value;
  }
  const lpf = parseFreq(draft.lpfHz, "LPF frequency");
  if ("error" in lpf) {
    errors.lpfHz = lpf.error;
  } else {
    lpfRaw = lpf.value;
  }

  const valid =
    hpfRaw !== null && lpfRaw !== null && Object.keys(errors).length === 0;
  const proposedRawHex =
    valid && hpfRaw !== null && lpfRaw !== null
      ? patchU16LeHex(originalRawHex, [
          { offset: 0, value: hpfRaw },
          { offset: 4, value: lpfRaw },
        ])
      : null;

  return {
    errors,
    valid,
    hpfRaw,
    lpfRaw,
    proposedRawHex,
    preservedBytesHex: selectBytesHex(
      originalRawHex,
      CROSSOVER_PRESERVED_OFFSETS,
    ),
    changed: hpfRaw !== base.hpfRaw || lpfRaw !== base.lpfRaw,
  };
}
