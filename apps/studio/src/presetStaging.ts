/**
 * Pure local-draft -> narrow typed `ChangeSetRequest` builders and staged
 * change summaries.
 *
 * Nothing in this module invokes a backend command or writes to disk/device:
 * drafts live only in memory until the operator explicitly requests a dry-run
 * plan from the Apply screen. Only typed supported fields are mapped:
 *
 * - PEQ band `freqHz` / `gainRaw` / `bandwidthRaw` (only changed fields);
 * - routing lanes `{0, 100}` (only changed lanes);
 * - crossover `hpfFrequencyHz` / `lpfFrequencyHz` (only changed fields);
 * - time alignment `timeRaw` (policy set `{0, 5, 10, 20}`).
 *
 * Invalid or out-of-policy drafts stay visibly invalid with their exact field
 * error messages and cannot be planned. Values are never clamped or dropped.
 */

import type {
  ChannelReadResponse,
  ChangeSetRequest,
  CrossoverChangeRequest,
  PeqBandChangeRequest,
} from "./api/types";
import { hexByte } from "./byteHex";
import { resolveCrossoverDraft, type CrossoverDraft } from "./crossover";
import {
  formatPeqGainDb,
  initialPeqDraftFields,
  resolvePeqBandDraft,
  type PeqBandFieldDraft,
} from "./peqMath";
import {
  routingBaseLanes,
  validateRoutingDraft,
  type RoutingDraft,
} from "./routing";
import { validateTimeRawText } from "./timeAlignment";

export interface PeqChannelDraft {
  bands: Record<number, PeqBandFieldDraft>;
}

export interface TimeRawDraft {
  rawText: string;
}

export type DraftKind = "peq" | "routing" | "crossover" | "time";

export const DRAFT_KIND_LABELS: Record<DraftKind, string> = {
  peq: "PEQ",
  routing: "Routing",
  crossover: "Crossover",
  time: "Time alignment",
};

export interface StageContribution {
  kind: DraftKind;
  /** True when the editor draft differs from the last read state. */
  dirty: boolean;
  /** Whether the dirty draft satisfies local validation/policy. */
  valid: boolean;
  /** Exact per-field validation messages (empty when valid). */
  errors: string[];
  /** Narrow typed changes for this kind; empty when invalid/unchanged. */
  changes: ChangeSetRequest;
  /** Human-readable changed-field summaries. */
  summaries: string[];
}

export type StageContributions = Record<
  string,
  Partial<Record<DraftKind, StageContribution>>
>;

export interface ChannelStageSummary {
  channel: string;
  contributions: StageContribution[];
  changes: ChangeSetRequest;
  errors: string[];
  summaries: string[];
  invalid: boolean;
  hasChanges: boolean;
  canPlan: boolean;
}

export const DRAFT_CHANNELS = [
  "H1",
  "H2",
  "H3",
  "H4",
  "H5",
  "H6",
  "H7",
  "H8",
  "H9",
  "H10",
] as const;

function padRecord(record: number): string {
  return String(record).padStart(2, "0");
}

export function peqFieldsEqual(
  a: PeqBandFieldDraft,
  b: PeqBandFieldDraft,
): boolean {
  return (
    a.freqHz === b.freqHz &&
    a.gainDb === b.gainDb &&
    a.bandwidthOct === b.bandwidthOct
  );
}

function emptyContribution(
  kind: DraftKind,
  dirty: boolean,
): StageContribution {
  return {
    kind,
    dirty,
    valid: true,
    errors: [],
    changes: {},
    summaries: [],
  };
}

/** Map a PEQ local draft to narrow `peqBands` changes, preserving invalid errors. */
export function buildPeqContribution(
  data: ChannelReadResponse,
  draft: PeqChannelDraft,
  dirty: boolean,
): StageContribution {
  if (!dirty) {
    return emptyContribution("peq", false);
  }
  const errors: string[] = [];
  const peqBands: PeqBandChangeRequest[] = [];
  const summaries: string[] = [];

  for (const band of data.peq.bands) {
    const baseFields = initialPeqDraftFields(band);
    const fields = draft.bands[band.record] ?? baseFields;
    if (peqFieldsEqual(fields, baseFields)) {
      continue;
    }
    const resolved = resolvePeqBandDraft(band.rawHex, fields);
    const fieldErrors = Object.values(resolved.errors).filter(
      (message): message is string => Boolean(message),
    );
    if (fieldErrors.length > 0 || !resolved.valid) {
      if (fieldErrors.length === 0) {
        fieldErrors.push("band draft is not valid for apply.");
      }
      for (const message of fieldErrors) {
        errors.push(`r${padRecord(band.record)}: ${message}`);
      }
      continue;
    }
    const change: PeqBandChangeRequest = { band: band.record };
    if (resolved.freqRaw !== null && resolved.freqRaw !== band.freq.raw) {
      change.freqHz = resolved.freqRaw;
      summaries.push(
        `r${padRecord(band.record)}: frequency ${band.freq.raw} → ${resolved.freqRaw} Hz`,
      );
    }
    if (resolved.gainRaw !== null && resolved.gainRaw !== band.gain.raw) {
      change.gainRaw = resolved.gainRaw;
      summaries.push(
        `r${padRecord(band.record)}: gain raw ${band.gain.raw} → ${resolved.gainRaw} (${formatPeqGainDb(resolved.gainDb ?? band.gain.db)} dB)`,
      );
    }
    if (
      resolved.bandwidthRaw !== null &&
      resolved.bandwidthRaw !== band.bandwidth.raw
    ) {
      change.bandwidthRaw = resolved.bandwidthRaw;
      summaries.push(
        `r${padRecord(band.record)}: bandwidth raw ${band.bandwidth.raw} → ${resolved.bandwidthRaw}`,
      );
    }
    if (
      change.freqHz !== undefined ||
      change.gainRaw !== undefined ||
      change.bandwidthRaw !== undefined
    ) {
      peqBands.push(change);
    }
  }

  if (errors.length > 0) {
    return {
      kind: "peq",
      dirty: true,
      valid: false,
      errors,
      changes: {},
      summaries: [],
    };
  }
  return {
    kind: "peq",
    dirty: true,
    valid: true,
    errors: [],
    changes: peqBands.length > 0 ? { peqBands } : {},
    summaries,
  };
}

/** Map a routing local draft to changed lanes in `{0, 100}` only. */
export function buildRoutingContribution(
  data: ChannelReadResponse,
  draft: RoutingDraft,
  dirty: boolean,
): StageContribution {
  if (!dirty) {
    return emptyContribution("routing", false);
  }
  const baseLanes = routingBaseLanes(data.routing.lanes);
  const validation = validateRoutingDraft(baseLanes, draft);
  if (!validation.valid) {
    return {
      kind: "routing",
      dirty: true,
      valid: false,
      errors: validation.errors,
      changes: {},
      summaries: [],
    };
  }
  const routingLanes = validation.changedLanes
    .filter((change) => change.to !== change.from)
    .map((change) => ({ lane: change.lane, value: change.to }));
  const summaries = validation.changedLanes.map(
    (change) =>
      `Lane ${change.lane}: ${hexByte(change.from)} → ${hexByte(change.to)}`,
  );
  return {
    kind: "routing",
    dirty: true,
    valid: true,
    errors: [],
    changes: routingLanes.length > 0 ? { routingLanes } : {},
    summaries,
  };
}

/** Map crossover frequency draft to changed `hpfFrequencyHz`/`lpfFrequencyHz`. */
export function buildCrossoverContribution(
  data: ChannelReadResponse,
  draft: CrossoverDraft,
  dirty: boolean,
): StageContribution {
  if (!dirty) {
    return emptyContribution("crossover", false);
  }
  const { crossover } = data;
  const resolution = resolveCrossoverDraft(
    crossover.rawHex,
    { hpfRaw: crossover.hpfFreq.raw, lpfRaw: crossover.lpfFreq.raw },
    draft,
  );
  const errors = [resolution.errors.hpfHz, resolution.errors.lpfHz].filter(
    (message): message is string => Boolean(message),
  );
  if (!resolution.valid || errors.length > 0) {
    return {
      kind: "crossover",
      dirty: true,
      valid: false,
      errors: errors.length > 0 ? errors : ["Crossover draft is not valid for apply."],
      changes: {},
      summaries: [],
    };
  }
  const crossoverChange: CrossoverChangeRequest = {};
  const summaries: string[] = [];
  if (
    resolution.hpfRaw !== null &&
    resolution.hpfRaw !== crossover.hpfFreq.raw
  ) {
    crossoverChange.hpfFrequencyHz = resolution.hpfRaw;
    summaries.push(
      `HPF: ${crossover.hpfFreq.raw} → ${resolution.hpfRaw} Hz`,
    );
  }
  if (
    resolution.lpfRaw !== null &&
    resolution.lpfRaw !== crossover.lpfFreq.raw
  ) {
    crossoverChange.lpfFrequencyHz = resolution.lpfRaw;
    summaries.push(
      `LPF: ${crossover.lpfFreq.raw} → ${resolution.lpfRaw} Hz`,
    );
  }
  const hasChange =
    crossoverChange.hpfFrequencyHz !== undefined ||
    crossoverChange.lpfFrequencyHz !== undefined;
  return {
    kind: "crossover",
    dirty: true,
    valid: true,
    errors: [],
    changes: hasChange ? { crossover: crossoverChange } : {},
    summaries,
  };
}

/** Map time-alignment raw draft to `timeRaw` only when policy-valid. */
export function buildTimeContribution(
  data: ChannelReadResponse,
  draft: TimeRawDraft,
  dirty: boolean,
): StageContribution {
  if (!dirty) {
    return emptyContribution("time", false);
  }
  const validation = validateTimeRawText(draft.rawText);
  const errors = [...validation.errors, ...validation.policyErrors];
  if (
    errors.length > 0 ||
    !validation.transportValid ||
    !validation.policyValid ||
    validation.raw === null
  ) {
    return {
      kind: "time",
      dirty: true,
      valid: false,
      errors:
        errors.length > 0 ? errors : ["Time raw is not valid for apply."],
      changes: {},
      summaries: [],
    };
  }
  const baseRaw = data.output.time.raw;
  if (validation.raw === baseRaw) {
    return {
      kind: "time",
      dirty: true,
      valid: true,
      errors: [],
      changes: {},
      summaries: [],
    };
  }
  return {
    kind: "time",
    dirty: true,
    valid: true,
    errors: [],
    changes: { timeAlignment: { timeRaw: validation.raw } },
    summaries: [`r31 time raw: ${baseRaw} → ${validation.raw}`],
  };
}

export function hasChangeSet(changes: ChangeSetRequest): boolean {
  return (
    (changes.peqBands?.length ?? 0) > 0 ||
    (changes.routingLanes?.length ?? 0) > 0 ||
    changes.crossover !== undefined ||
    changes.timeAlignment !== undefined
  );
}

function mergeChanges(
  contributions: readonly StageContribution[],
): ChangeSetRequest {
  const merged: ChangeSetRequest = {};
  for (const contribution of contributions) {
    if (contribution.changes.peqBands?.length) {
      merged.peqBands = [
        ...(merged.peqBands ?? []),
        ...contribution.changes.peqBands,
      ];
    }
    if (contribution.changes.routingLanes?.length) {
      merged.routingLanes = [
        ...(merged.routingLanes ?? []),
        ...contribution.changes.routingLanes,
      ];
    }
    if (contribution.changes.crossover) {
      merged.crossover = {
        ...(merged.crossover ?? {}),
        ...contribution.changes.crossover,
      };
    }
    if (contribution.changes.timeAlignment) {
      merged.timeAlignment = contribution.changes.timeAlignment;
    }
  }
  return merged;
}

/**
 * Summarize staged changes per channel. Only dirty contributions with either
 * effective changes or validation errors are surfaced. A channel with any
 * invalid staged draft is `invalid` and cannot be planned.
 */
export function summarizeChannelStages(
  contributions: StageContributions,
): ChannelStageSummary[] {
  const out: ChannelStageSummary[] = [];
  for (const channel of DRAFT_CHANNELS) {
    const perChannel = contributions[channel];
    if (!perChannel) {
      continue;
    }
    const active = (Object.keys(perChannel) as DraftKind[])
      .map((kind) => perChannel[kind])
      .filter((item): item is StageContribution => {
        if (!item || !item.dirty) {
          return false;
        }
        return item.errors.length > 0 || hasChangeSet(item.changes);
      });
    if (active.length === 0) {
      continue;
    }
    const errors: string[] = [];
    const summaries: string[] = [];
    for (const contribution of active) {
      const label = DRAFT_KIND_LABELS[contribution.kind];
      for (const error of contribution.errors) {
        errors.push(`${label}: ${error}`);
      }
      for (const summary of contribution.summaries) {
        summaries.push(`${label}: ${summary}`);
      }
    }
    const invalid = errors.length > 0;
    const changes = invalid ? {} : mergeChanges(active);
    const hasChanges = hasChangeSet(changes);
    out.push({
      channel,
      contributions: active,
      changes,
      errors,
      summaries,
      invalid,
      hasChanges,
      canPlan: !invalid && hasChanges,
    });
  }
  return out;
}
