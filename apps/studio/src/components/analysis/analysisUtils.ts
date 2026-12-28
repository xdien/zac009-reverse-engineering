/**
 * Pure client-side helpers for the offline Analysis workspace.
 *
 * The offline analysis commands perform zero device/simulator reads or writes
 * and have no backend filesystem, network or audio access. Local file inputs
 * are read by the browser renderer (FileReader/file picker); exports use
 * browser Clipboard/Blob download only (the browser may save a downloaded file
 * where the user chooses). No Tauri filesystem plugin or path command is used.
 */

export const MAX_CSV_CONTENT_BYTES = 2 * 1024 * 1024;
export const MAX_WAV_BASE64_BYTES = 4 * 1024 * 1024;

/** UI caps aligned with library/bridge bounds (no false client gating beyond them). */
export const MAX_MANUAL_TA_CHANNELS = 64;
export const MAX_ACOUSTIC_CHANNELS = 32;
export const MAX_ACOUSTIC_REPEATS_PER_CHANNEL = 16;

export const ANALYTICS_STORAGE_NOTE =
  "Measurements are held only in memory for this application session; they are not persisted by the app and all imported measurements are lost when the session ends.";

const KNOWN_WARNING_TEXT: Record<string, string> = {
  uncalibrated_relative_input:
    "Input measurements are uncalibrated/relative (not calibrated SPL).",
  calibration_claim_self_declared_unvalidated:
    "A self-declared calibration claim is not validated by ZAC Studio.",
  nominal_model_unmeasured:
    "Proposal is a nominal RBJ model, not a hardware measurement.",
  no_measured_before_after: "No measured before/after result exists.",
  uncertainty_not_supplied:
    "Measurement uncertainty was not supplied; confidence is unverified.",
  cuts_only_mode: "Cuts-only mode was active (no positive-gain bands).",
  boost_budget_limited: "Boost budget/cap limited the proposal.",
  electronic_delay_not_acoustic_arrival:
    "Proposed electronic delay is a model value, not a measured acoustic arrival.",
  crossover_group_delay_not_separated:
    "Crossover/loudspeaker group delay is not separated or modeled.",
  isolated_per_channel_test_signal_context_only:
    "Context is an isolated per-channel test signal only.",
  common_timebase_assumed:
    "A common capture timebase was assumed from caller-declared flags.",
  raw_mapping_inferred:
    "Device raw delay mapping is INFERRED (not runtime-verified for every value).",
  hardware_mapping_not_verified: "Hardware raw mapping has not been verified.",
  uncalibrated_relative_only_hypothesis:
    "Result is an uncalibrated relative-only hypothesis (no loopback calibration).",
  loopback_common_path_latency_cancels_in_relative_difference:
    "Loopback common-path latency cancels in relative channel differences.",
  sequential_drift_bound_applied:
    "Sequential-capture drift bound was applied to the repeat spread check.",
  repeated_measurement_spread_checked:
    "Repeated-measurement spread was checked against the configured bound.",
  equivalent_distance_nominal_speed_assumption:
    "Equivalent distance assumes the nominal configured speed of sound.",
  measurement_block_deconvolution_used:
    "Stereo measurement blocks were converted to impulse responses.",
  dcp680_hypothesis_not_live_verified:
    "DCP680 formatter hypothesis is legacy/unverified for ZAC-009.",
  bluetooth_latency_guard_loopback_calibrated:
    "Bluetooth latency guard satisfied by loopback calibration.",
  crossover_group_delay_not_modeled:
    "Crossover/loudspeaker group delay is not modeled by the geometric calculator.",
  electronic_delay_is_local_proposal:
    "Electronic delay is a local geometric model proposal, not a device read/write.",
  acoustic_arrival_propagation_only:
    "Acoustic arrival offset covers geometric propagation only.",
  display_rounding_presentation_only:
    "Display rounding is presentation-only; calculations use unrounded values.",
};

/** Human-readable text for a warning code; unknown codes fall back to the raw code. */
export function describeWarning(code: string): string {
  return KNOWN_WARNING_TEXT[code] ?? code;
}

const KNOWN_STOP_REASON_TEXT: Record<string, string> = {
  converged: "Weighted RMS reached the convergence tolerance.",
  no_improving_candidate: "No further improving filter candidate was found.",
  filter_limit: "Maximum filter count reached.",
  boost_budget: "Boost budget/cap reached.",
  cut_only: "Cuts-only mode active.",
  no_correction_needed: "No correction was needed within tolerance.",
  iteration_limit: "Maximum iteration count reached.",
};

/** Human-readable text for an Auto EQ stop reason; falls back to the raw code. */
export function describeStopReason(code: string): string {
  return KNOWN_STOP_REASON_TEXT[code] ?? code;
}

const KNOWN_STATUS_TEXT: Record<string, string> = {
  correction_proposed: "Correction proposed",
  no_correction_needed: "No correction needed",
  no_improving_band_found: "No improving band found",
};

/** Human-readable text for an Auto EQ status code; falls back to the raw code. */
export function describeAutoEqStatus(code: string): string {
  return KNOWN_STATUS_TEXT[code] ?? code;
}

const KNOWN_RESIDUAL_REASON_TEXT: Record<string, string> = {
  deep_cancellation_not_filled:
    "Deep cancellation/notch not filled (safety/regularization).",
  boost_budget_exhausted: "Boost budget exhausted.",
  boost_cap_limit: "Boost cap limited correction.",
  cut_cap_limit: "Cut cap limited correction.",
  narrow_notch_boost_excluded:
    "Narrow-notch boost excluded by bandwidth/boost policy.",
  cut_only_mode: "Cuts-only mode prevented a boost.",
  filter_count_limit: "Filter-count limit reached.",
  min_separation_constraint: "Minimum band-separation constraint prevented placement.",
  no_improving_candidate: "No improving candidate was available.",
  residual_excess_not_corrected: "Residual excess could not be corrected within constraints.",
};

/** Human-readable text for an Auto EQ residual reason; falls back to the raw code. */
export function describeResidualReason(code: string): string {
  return KNOWN_RESIDUAL_REASON_TEXT[code] ?? code;
}

export interface RefusalReasonDisplay {
  summary: string;
  raw: string;
  mapped: boolean;
}

const REFUSAL_REASON_HINTS: Array<{ pattern: RegExp; summary: string }> = [
  {
    pattern:
      /no samples outside the peak exclusion window|SnrNotMeasurable/i,
    summary:
      "SNR not measurable — the trace is too short to leave noise-floor samples outside the peak exclusion window.",
  },
  {
    pattern:
      /repeats per channel to measure drift|SequentialDriftUnmeasurable/i,
    summary:
      "Sequential drift not measurable — at least 2 repeats per channel are required to check drift.",
  },
  {
    pattern: /ambiguous peak|AmbiguousPeak/i,
    summary:
      "Ambiguous acoustic peak — competing/close arrivals fail the peak-to-sidelobe gate; refused rather than guessing.",
  },
];

/**
 * Provide a concise human-readable description for known acoustic refusal
 * reasons while keeping the exact backend reason string available as raw detail
 * (including close-equal-peak, unmeasurable-SNR and single-repeat drift cases).
 */
export function describeRefusalReason(reason: string): RefusalReasonDisplay {
  for (const hint of REFUSAL_REASON_HINTS) {
    if (hint.pattern.test(reason)) {
      return { summary: hint.summary, raw: reason, mapped: true };
    }
  }
  return { summary: reason, raw: reason, mapped: false };
}

export const SYNTHETIC_DEMO_CSV = `# source: SYNTHETIC-demo-response-not-hardware-capture
# provenance: synthetic-nominal-grid-not-measured
# sample_rate_hz: 48000
frequency_hz,magnitude_db
100,0.5
200,1.0
400,2.0
800,3.5
1600,2.5
3200,1.0
6400,0.3
10000,0.0
`;

export const SYNTHETIC_DEMO_CSV_SOURCE = "SYNTHETIC-demo-response.csv";
export const SYNTHETIC_DEMO_IMPULSE_FRAMES = 128;
export const SYNTHETIC_DEMO_REFERENCE_IMPULSE_INDEX = 64;
export const SYNTHETIC_DEMO_SPEAKER_IMPULSE_INDEX = 59;

export const DEFAULT_ANALYSIS_GRID = [
  100, 200, 400, 800, 1600, 3200, 6400, 10000,
];
export const DEFAULT_ANALYSIS_GRID_TEXT = DEFAULT_ANALYSIS_GRID.join(", ");

export interface TargetControlPointInput {
  id: string;
  frequency: string;
  gainDb: string;
}

export interface ParsedNumericField {
  valid: boolean;
  empty: boolean;
  value: number | null;
}

const STRICT_NUMBER_PATTERN = /^[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?$/;

/** Strict finite decimal parse; rejects empty, hex, Infinity and NaN. */
export function parseFiniteNumberInput(text: string): ParsedNumericField {
  const trimmed = text.trim();
  if (trimmed.length === 0) {
    return { valid: false, empty: true, value: null };
  }
  if (!STRICT_NUMBER_PATTERN.test(trimmed)) {
    return { valid: false, empty: false, value: null };
  }
  const value = Number(trimmed);
  if (!Number.isFinite(value)) {
    return { valid: false, empty: false, value: null };
  }
  return { valid: true, empty: false, value };
}

export function textByteLength(text: string): number {
  if (typeof TextEncoder !== "undefined") {
    return new TextEncoder().encode(text).length;
  }
  if (typeof Blob !== "undefined") {
    return new Blob([text]).size;
  }
  return text.length;
}

export function base64EncodedLength(byteLength: number): number {
  return Math.ceil(byteLength / 3) * 4;
}

/** Read a local file as text via FileReader (no path/IPC access). */
export function readFileAsText(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    if (typeof FileReader === "undefined") {
      reject(new Error("FileReader is unavailable in this environment."));
      return;
    }
    const reader = new FileReader();
    reader.onerror = () => {
      reject(new Error("Could not read the selected file locally."));
    };
    reader.onload = () => {
      if (typeof reader.result === "string") {
        resolve(reader.result);
      } else {
        reject(new Error("Selected file did not produce text."));
      }
    };
    reader.readAsText(file);
  });
}

/** Read a local file as ArrayBuffer via FileReader (no path/IPC access). */
export function readFileAsArrayBuffer(file: Blob): Promise<ArrayBuffer> {
  return new Promise((resolve, reject) => {
    if (typeof FileReader === "undefined") {
      reject(new Error("FileReader is unavailable in this environment."));
      return;
    }
    const reader = new FileReader();
    reader.onerror = () => {
      reject(new Error("Could not read the selected file locally."));
    };
    reader.onload = () => {
      if (reader.result instanceof ArrayBuffer) {
        resolve(reader.result);
      } else {
        reject(new Error("Selected file did not produce binary data."));
      }
    };
    reader.readAsArrayBuffer(file);
  });
}

/** Standard base64 encoding of an ArrayBuffer in bounded chunks. */
export function arrayBufferToBase64(buffer: ArrayBuffer): string {
  const bytes = new Uint8Array(buffer);
  const chunk = 0x8000;
  let binary = "";
  for (let offset = 0; offset < bytes.length; offset += chunk) {
    const slice = bytes.subarray(offset, Math.min(offset + chunk, bytes.length));
    binary += String.fromCharCode(...slice);
  }
  if (typeof btoa === "function") {
    return btoa(binary);
  }
  const alphabet =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  let out = "";
  for (let index = 0; index < bytes.length; index += 3) {
    const b0 = bytes[index];
    const b1 = index + 1 < bytes.length ? bytes[index + 1] : 0;
    const b2 = index + 2 < bytes.length ? bytes[index + 2] : 0;
    out += alphabet[b0 >> 2];
    out += alphabet[((b0 & 0x03) << 4) | (b1 >> 4)];
    out += index + 1 < bytes.length ? alphabet[((b1 & 0x0f) << 2) | (b2 >> 6)] : "=";
    out += index + 2 < bytes.length ? alphabet[b2 & 0x3f] : "=";
  }
  return out;
}

/**
 * Encode mono 16-bit PCM WAV bytes from normalized float samples.
 * Used only for clearly-labeled SYNTHETIC demo impulses (not hardware data).
 */
export function encodePcm16MonoWav(
  samples: readonly number[],
  sampleRateHz = 48_000,
): Uint8Array {
  const dataSize = samples.length * 2;
  const buffer = new ArrayBuffer(44 + dataSize);
  const view = new DataView(buffer);
  const writeAscii = (offset: number, text: string) => {
    for (let index = 0; index < text.length; index += 1) {
      view.setUint8(offset + index, text.charCodeAt(index));
    }
  };
  writeAscii(0, "RIFF");
  view.setUint32(4, 36 + dataSize, true);
  writeAscii(8, "WAVE");
  writeAscii(12, "fmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true); // PCM integer
  view.setUint16(22, 1, true); // mono
  view.setUint32(24, sampleRateHz, true);
  view.setUint32(28, sampleRateHz * 2, true); // byte rate
  view.setUint16(32, 2, true); // block align
  view.setUint16(34, 16, true); // bits per sample
  writeAscii(36, "data");
  view.setUint32(40, dataSize, true);
  for (let index = 0; index < samples.length; index += 1) {
    const clamped = Math.max(-1, Math.min(1, samples[index] ?? 0));
    const int16 = Math.round(clamped * 32767);
    view.setInt16(44 + index * 2, int16, true);
  }
  return new Uint8Array(buffer);
}

export function makeSyntheticImpulseSamples(
  frameCount = SYNTHETIC_DEMO_IMPULSE_FRAMES,
  impulseIndex = SYNTHETIC_DEMO_REFERENCE_IMPULSE_INDEX,
  amplitude = 1,
): number[] {
  const samples = new Array<number>(frameCount).fill(0);
  if (impulseIndex >= 0 && impulseIndex < frameCount) {
    samples[impulseIndex] = amplitude;
  }
  return samples;
}

export function syntheticImpulseWavBase64(
  frameCount = SYNTHETIC_DEMO_IMPULSE_FRAMES,
  impulseIndex = SYNTHETIC_DEMO_REFERENCE_IMPULSE_INDEX,
  amplitude = 1,
): string {
  const bytes = encodePcm16MonoWav(
    makeSyntheticImpulseSamples(frameCount, impulseIndex, amplitude),
    48_000,
  );
  return arrayBufferToBase64(
    bytes.buffer.slice(
      bytes.byteOffset,
      bytes.byteOffset + bytes.byteLength,
    ) as ArrayBuffer,
  );
}

/** Parse comma/whitespace separated strictly-increasing positive frequencies. */
export function parseGridInput(text: string): {
  frequencies: number[] | null;
  error: string | null;
} {
  const trimmed = text.trim();
  if (trimmed.length === 0) {
    return { frequencies: null, error: "Analysis grid is required (4–2048 Hz values)." };
  }
  const tokens = trimmed.split(/[\s,]+/).filter((token) => token.length > 0);
  if (tokens.length > 2048) {
    return {
      frequencies: null,
      error: "Analysis grid exceeds the 2048-point cap.",
    };
  }
  if (tokens.length < 4) {
    return {
      frequencies: null,
      error: "Analysis grid needs at least 4 frequency points.",
    };
  }
  const frequencies: number[] = [];
  for (const token of tokens) {
    const parsed = parseFiniteNumberInput(token);
    if (!parsed.valid || parsed.value === null) {
      return {
        frequencies: null,
        error: `Grid value "${token}" is not a finite number.`,
      };
    }
    if (parsed.value <= 0) {
      return {
        frequencies: null,
        error: `Grid frequency "${token}" must be > 0 Hz.`,
      };
    }
    if (
      frequencies.length > 0 &&
      parsed.value <= frequencies[frequencies.length - 1]
    ) {
      return {
        frequencies: null,
        error: "Grid frequencies must be strictly increasing (no duplicates).",
      };
    }
    frequencies.push(parsed.value);
  }
  return { frequencies, error: null };
}

export function formatNumber(value: number | null | undefined, digits = 3): string {
  if (value === null || value === undefined || !Number.isFinite(value)) {
    return "—";
  }
  return Number(value.toFixed(digits)).toString();
}

export function formatFixed(value: number | null | undefined, digits = 3): string {
  if (value === null || value === undefined || !Number.isFinite(value)) {
    return "—";
  }
  return value.toFixed(digits);
}

export function legacyCopyText(text: string): boolean {
  if (typeof document === "undefined" || !document.body) {
    return false;
  }
  if (typeof document.execCommand !== "function") {
    return false;
  }
  const textarea = document.createElement("textarea");
  textarea.value = text;
  textarea.setAttribute("readonly", "");
  textarea.style.position = "fixed";
  textarea.style.top = "-1000px";
  textarea.style.left = "-1000px";
  document.body.appendChild(textarea);
  let copied = false;
  try {
    textarea.select();
    copied = document.execCommand("copy");
  } catch {
    copied = false;
  }
  document.body.removeChild(textarea);
  return copied;
}

/** Copy returned export text to the clipboard; returns false when unavailable. */
export async function copyTextToClipboard(text: string): Promise<boolean> {
  if (
    typeof navigator !== "undefined" &&
    typeof navigator.clipboard?.writeText === "function"
  ) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      return legacyCopyText(text);
    }
  }
  return legacyCopyText(text);
}

export function sanitizeExportFilename(filename: string): string {
  const cleaned = filename.replace(/[\\/]/g, "_").trim();
  return cleaned.length > 0 ? cleaned : "zac-studio-analysis-export.txt";
}

/**
 * Browser-side download of a returned export string via a Blob/anchor click.
 * No backend file write or Tauri filesystem plugin is involved; the browser
 * may save the downloaded file where the user chooses. Returns a human-readable
 * status message.
 */
export function downloadTextExport(
  filename: string,
  content: string,
  mimeType: string,
): string {
  const safeName = sanitizeExportFilename(filename);
  if (
    typeof URL === "undefined" ||
    typeof URL.createObjectURL !== "function" ||
    typeof Blob === "undefined"
  ) {
    return "Browser download unavailable in this environment — use Copy and save the text manually.";
  }
  const blob = new Blob([content], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = safeName;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  if (typeof URL.revokeObjectURL === "function") {
    URL.revokeObjectURL(url);
  }
  return `Download prepared: ${safeName} (${textByteLength(content)} bytes).`;
}

export interface PerRegionRow {
  region: string;
  minHz: number | null;
  pointCount: number | null;
  baselineRmsDb: number | null;
  proposedRmsDb: number | null;
  baselineMaxAbsDb: number | null;
  proposedMaxAbsDb: number | null;
}

function readRecord(value: unknown): Record<string, unknown> | null {
  if (typeof value !== "object" || value === null) {
    return null;
  }
  return value as Record<string, unknown>;
}

function numberValue(value: unknown): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/**
 * Extract per-region baseline/proposed residuals from the returned proposal
 * JSON string when present. Returns an empty array on malformed input; no
 * failure is hidden because the summary metrics remain the primary display.
 */
export function extractAutoEqPerRegions(
  proposalJson: string | null,
): PerRegionRow[] {
  if (!proposalJson) {
    return [];
  }
  let parsed: unknown;
  try {
    parsed = JSON.parse(proposalJson);
  } catch {
    return [];
  }
  const root = readRecord(parsed);
  const metrics = readRecord(root?.metrics);
  const baseline = readRecord(metrics?.baseline);
  const proposed = readRecord(metrics?.proposed);
  const baselineRegions = Array.isArray(baseline?.per_region)
    ? baseline.per_region
    : [];
  const proposedRegions = Array.isArray(proposed?.per_region)
    ? proposed.per_region
    : [];
  const rows: PerRegionRow[] = [];
  for (const entry of baselineRegions) {
    const record = readRecord(entry);
    if (!record || typeof record.region !== "string") {
      continue;
    }
    const proposedEntry =
      proposedRegions
        .map(readRecord)
        .find((item) => item && item.region === record.region) ?? null;
    rows.push({
      region: record.region,
      minHz: numberValue(record.min_hz),
      pointCount: numberValue(record.point_count),
      baselineRmsDb: numberValue(record.weighted_rms_error_db),
      proposedRmsDb: numberValue(proposedEntry?.weighted_rms_error_db),
      baselineMaxAbsDb: numberValue(record.max_abs_error_db),
      proposedMaxAbsDb: numberValue(proposedEntry?.max_abs_error_db),
    });
  }
  return rows;
}
