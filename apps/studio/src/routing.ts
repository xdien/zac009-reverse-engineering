/**
 * Routing r33 local-draft helpers.
 *
 * Conservative verified lane values are exactly `0x00` (off) and `0x64`
 * (100% weight candidate). Unsupported values are rejected, never clamped or
 * silently rewritten. The even/odd lane side mapping remains an unverified
 * hypothesis from the core codec.
 */

import { bytesToHex, hexByte } from "./byteHex";
import type { RoutingLaneDto } from "./api/types";

export const ROUTING_LANE_OFF = 0x00;
export const ROUTING_LANE_ON = 0x64;
export const ROUTING_CONSERVATIVE_VALUES = [ROUTING_LANE_OFF, ROUTING_LANE_ON] as const;
export const ROUTING_LANE_COUNT = 8;

export interface RoutingDraft {
  lanes: number[];
}

export interface RoutingValidation {
  errors: string[];
  valid: boolean;
  proposedRawHex: string | null;
  changedLanes: Array<{ lane: number; from: number; to: number }>;
}

/** Validate a single lane raw value against the conservative routing policy. */
export function validateRoutingLaneRaw(
  raw: number,
): { ok: true; value: number } | { ok: false; error: string } {
  if (!Number.isInteger(raw)) {
    return {
      ok: false,
      error: `Routing lane raw must be an integer byte; got ${String(raw)}.`,
    };
  }
  if (raw === ROUTING_LANE_OFF || raw === ROUTING_LANE_ON) {
    return { ok: true, value: raw };
  }
  return {
    ok: false,
    error: `Routing lane raw ${hexByte(raw)} is outside conservative verified values {0x00, 0x64}; unsupported values are rejected, never clamped.`,
  };
}

/** Build the base draft lanes in lane order 0..7 from a routing DTO. */
export function routingBaseLanes(lanes: readonly RoutingLaneDto[]): number[] {
  const byLane = new Map<number, number>();
  for (const lane of lanes) {
    if (
      Number.isInteger(lane.lane) &&
      lane.lane >= 0 &&
      lane.lane < ROUTING_LANE_COUNT
    ) {
      byLane.set(lane.lane, lane.raw);
    }
  }
  return Array.from(
    { length: ROUTING_LANE_COUNT },
    (_, index) => byLane.get(index) ?? Number.NaN,
  );
}

/** Describe a lane raw value honestly, preserving unsupported/unknown labels. */
export function routingLaneLabel(raw: number): string {
  if (raw === ROUTING_LANE_OFF) {
    return "0x00 · Off";
  }
  if (raw === ROUTING_LANE_ON) {
    return "0x64 · On (100% weight candidate)";
  }
  if (Number.isInteger(raw) && raw >= 0 && raw <= 0xff) {
    return `${hexByte(raw)} · unsupported / unverified`;
  }
  return "missing lane byte";
}

/** Evaluate a local routing draft against current lanes without mutating. */
export function validateRoutingDraft(
  current: readonly number[],
  draft: RoutingDraft,
): RoutingValidation {
  const errors: string[] = [];
  const changedLanes: Array<{ lane: number; from: number; to: number }> = [];
  const laneCount = Math.max(current.length, draft.lanes.length, ROUTING_LANE_COUNT);

  for (let lane = 0; lane < laneCount; lane += 1) {
    const proposed = draft.lanes[lane];
    if (proposed === undefined) {
      errors.push(`Lane ${lane} is missing from the local draft.`);
      continue;
    }
    const result = validateRoutingLaneRaw(proposed);
    if (!result.ok) {
      errors.push(`Lane ${lane}: ${result.error}`);
    }
    const base = current[lane];
    if (base === undefined) {
      errors.push(`Lane ${lane} is missing from the read-only routing record.`);
    } else if (proposed !== base) {
      changedLanes.push({ lane, from: base, to: proposed });
    }
  }

  const valid = errors.length === 0;
  const proposedRawHex =
    valid && draft.lanes.length === ROUTING_LANE_COUNT
      ? bytesToHex(draft.lanes)
      : null;

  return {
    errors,
    valid,
    proposedRawHex,
    changedLanes,
  };
}

/** Build the full local r33 record from base lane bytes and a draft. */
export function routingDraftRawHex(draft: RoutingDraft): string | null {
  if (draft.lanes.length !== ROUTING_LANE_COUNT) {
    return null;
  }
  if (!draft.lanes.every((value) => Number.isInteger(value) && value >= 0 && value <= 0xff)) {
    return null;
  }
  return bytesToHex(draft.lanes);
}
