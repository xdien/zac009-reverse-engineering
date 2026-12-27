import { describe, expect, it } from "vitest";

import {
  buildCrossoverContribution,
  buildPeqContribution,
  buildRoutingContribution,
  buildTimeContribution,
  summarizeChannelStages,
  type PeqChannelDraft,
  type StageContribution,
  type StageContributions,
} from "../presetStaging";
import {
  executionMutationObserved,
  executionSucceeded,
  executionStatusLabel,
  isPlanConfirmable,
  stalePlanMessage,
} from "../presetExecution";
import { bandwidthOctToRaw, gainDbToRaw, initialPeqDraftFields } from "../peqMath";
import { routingBaseLanes } from "../routing";
import {
  makeChannelForTest,
  makePlanApply,
  makePlanRestore,
} from "./writeClientFixtures";

function basePeqDraft(data: ReturnType<typeof makeChannelForTest>): PeqChannelDraft {
  const bands: PeqChannelDraft["bands"] = {};
  for (const band of data.peq.bands) {
    bands[band.record] = initialPeqDraftFields(band);
  }
  return { bands };
}

function setDraft(
  contributions: StageContributions,
  channel: string,
  contribution: StageContribution,
) {
  contributions[channel] = {
    ...(contributions[channel] ?? {}),
    [contribution.kind]: contribution,
  };
}

describe("draft -> narrow typed ChangeSetRequest builders", () => {
  it("maps only changed PEQ fields and omits untouched fields/records", () => {
    const data = makeChannelForTest("H1");
    const draft = basePeqDraft(data);
    draft.bands[0] = { ...draft.bands[0]!, freqHz: "100" };
    const contribution = buildPeqContribution(data, draft, true);
    expect(contribution.valid).toBe(true);
    expect(contribution.errors).toEqual([]);
    expect(contribution.changes).toEqual({
      peqBands: [{ band: 0, freqHz: 100 }],
    });
    expect(contribution.changes.peqBands?.[0]).not.toHaveProperty("gainRaw");
    expect(contribution.changes.peqBands?.[0]).not.toHaveProperty(
      "bandwidthRaw",
    );
    expect(contribution.summaries.join(" ")).toContain(
      "frequency 20 → 100 Hz",
    );

    const gainDb = "1.0";
    const octaves = "1.20";
    draft.bands[0] = {
      ...draft.bands[0]!,
      gainDb,
      bandwidthOct: octaves,
    };
    const multi = buildPeqContribution(data, draft, true);
    expect(multi.valid).toBe(true);
    expect(multi.changes.peqBands).toEqual([
      {
        band: 0,
        freqHz: 100,
        gainRaw: gainDbToRaw(Number(gainDb)),
        bandwidthRaw: bandwidthOctToRaw(Number(octaves)),
      },
    ]);

    // Untouched band (even one whose base is unchanged) is not sent.
    expect(multi.changes.peqBands).toHaveLength(1);
  });

  it("keeps out-of-policy PEQ drafts explicitly invalid with exact messages", () => {
    const data = makeChannelForTest("H1");
    const draft = basePeqDraft(data);
    draft.bands[0] = { ...draft.bands[0]!, freqHz: "19" };
    const contribution = buildPeqContribution(data, draft, true);
    expect(contribution.valid).toBe(false);
    expect(contribution.changes).toEqual({});
    expect(contribution.errors).toContain(
      "r00: Frequency 19 Hz is outside policy range 20..=20000 Hz (not clamped).",
    );

    draft.bands[0] = { ...draft.bands[0]!, freqHz: "100", gainDb: "60.1" };
    const gainInvalid = buildPeqContribution(data, draft, true);
    expect(gainInvalid.valid).toBe(false);
    expect(gainInvalid.changes).toEqual({});
    expect(gainInvalid.errors.join(" ")).toContain(
      "maps to raw 1201, outside policy range 0..=1200 (not clamped)",
    );
  });

  it("maps only changed routing lanes in {0, 100} and blocks unsupported drafts", () => {
    const data = makeChannelForTest("H1");
    const baseLanes = routingBaseLanes(data.routing.lanes);
    const draft = { lanes: [...baseLanes] };
    draft.lanes[0] = 100;
    const valid = buildRoutingContribution(data, draft, true);
    expect(valid.valid).toBe(true);
    expect(valid.changes).toEqual({ routingLanes: [{ lane: 0, value: 100 }] });
    expect(valid.summaries).toContain("Lane 0: 0x00 → 0x64");

    const invalidDraft = { lanes: [...baseLanes] };
    invalidDraft.lanes[0] = 50;
    const invalid = buildRoutingContribution(data, invalidDraft, true);
    expect(invalid.valid).toBe(false);
    expect(invalid.changes).toEqual({});
    expect(invalid.errors.join(" ")).toContain(
      "Routing lane raw 0x32 is outside conservative verified values {0x00, 0x64}",
    );
  });

  it("maps only changed crossover frequencies and blocks out-of-range drafts", () => {
    const data = makeChannelForTest("H1");
    const draft = { hpfHz: String(data.crossover.hpfFreq.raw), lpfHz: String(data.crossover.lpfFreq.raw) };
    draft.hpfHz = "100";
    const valid = buildCrossoverContribution(data, draft, true);
    expect(valid.valid).toBe(true);
    expect(valid.changes).toEqual({
      crossover: { hpfFrequencyHz: 100 },
    });
    expect(valid.changes.crossover).not.toHaveProperty("lpfFrequencyHz");

    const invalidDraft = { ...draft, hpfHz: "0" };
    const invalid = buildCrossoverContribution(data, invalidDraft, true);
    expect(invalid.valid).toBe(false);
    expect(invalid.changes).toEqual({});
    expect(invalid.errors.join(" ")).toContain(
      "HPF frequency 0 Hz is outside policy range 1..=20000 Hz (not clamped).",
    );
  });

  it("maps policy-valid time raw and blocks out-of-policy/u16 drafts", () => {
    const data = makeChannelForTest("H1");
    const valid = buildTimeContribution(data, { rawText: "20" }, true);
    expect(valid.valid).toBe(true);
    expect(valid.changes).toEqual({ timeAlignment: { timeRaw: 20 } });

    const outOfPolicy = buildTimeContribution(data, { rawText: "6" }, true);
    expect(outOfPolicy.valid).toBe(false);
    expect(outOfPolicy.changes).toEqual({});
    expect(outOfPolicy.errors.join(" ")).toContain(
      "outside the H3-tested policy set {0, 5, 10, 20}",
    );

    const outOfRange = buildTimeContribution(data, { rawText: "65536" }, true);
    expect(outOfRange.valid).toBe(false);
    expect(outOfRange.errors.join(" ")).toContain(
      "outside u16 transport range 0..=65535",
    );
  });

  it("summarizes channels separately, blocks invalid channels and merges valid kinds", () => {
    const data = makeChannelForTest("H1");
    const peqDraft = basePeqDraft(data);
    peqDraft.bands[0] = { ...peqDraft.bands[0]!, freqHz: "100" };
    const peq = buildPeqContribution(data, peqDraft, true);
    const time = buildTimeContribution(data, { rawText: "20" }, true);
    const invalidTime = buildTimeContribution(data, { rawText: "6" }, true);
    const contributions: StageContributions = {};
    setDraft(contributions, "H1", peq);
    setDraft(contributions, "H1", time);
    setDraft(contributions, "H2", invalidTime);

    const summaries = summarizeChannelStages(contributions);
    expect(summaries.map((summary) => summary.channel)).toEqual(["H1", "H2"]);
    const h1 = summaries[0]!;
    expect(h1.invalid).toBe(false);
    expect(h1.canPlan).toBe(true);
    expect(h1.changes).toEqual({
      peqBands: [{ band: 0, freqHz: 100 }],
      timeAlignment: { timeRaw: 20 },
    });
    expect(h1.errors).toEqual([]);

    const h2 = summaries[1]!;
    expect(h2.invalid).toBe(true);
    expect(h2.canPlan).toBe(false);
    expect(h2.changes).toEqual({});
    expect(h2.errors.join(" ")).toContain(
      "Time alignment: Time raw 6 is transport-valid (u16) but outside the H3-tested policy set",
    );
  });

  it("ignores clean drafts and reports only dirty effective changes", () => {
    const data = makeChannelForTest("H1");
    const clean = buildPeqContribution(data, basePeqDraft(data), false);
    expect(clean.dirty).toBe(false);
    expect(clean.changes).toEqual({});
    const same = basePeqDraft(data);
    expect(buildPeqContribution(data, same, false).errors).toEqual([]);
    const contributions: StageContributions = { H1: { peq: clean } };
    expect(summarizeChannelStages(contributions)).toEqual([]);
  });
});

describe("explicit plan confirmation gating helpers", () => {
  it("requires exact typed plan id, matching kind, approval and no prior attempt", () => {
    const plan = makePlanApply();
    expect(isPlanConfirmable(plan, "apply", "", false)).toBe(false);
    expect(isPlanConfirmable(plan, "apply", "   ", false)).toBe(false);
    expect(isPlanConfirmable(plan, "apply", "wrong", false)).toBe(false);
    expect(isPlanConfirmable(plan, "apply", plan.planId, false)).toBe(true);
    expect(isPlanConfirmable(plan, "apply", ` ${plan.planId} `, false)).toBe(true);
    expect(isPlanConfirmable(plan, "apply", plan.planId, true)).toBe(false);
    expect(isPlanConfirmable(plan, "restore", plan.planId, false)).toBe(false);
    expect(
      isPlanConfirmable({ ...plan, approvedToApply: false }, "apply", plan.planId, false),
    ).toBe(false);
    expect(
      isPlanConfirmable(
        { ...plan, confirmationValue: "other" },
        "apply",
        plan.planId,
        false,
      ),
    ).toBe(false);
    const restore = makePlanRestore();
    expect(isPlanConfirmable(restore, "restore", restore.planId, false)).toBe(true);
    expect(isPlanConfirmable(restore, "apply", restore.planId, false)).toBe(false);
  });

  it("classifies execution outcomes truthfully without success styling", () => {
    expect(executionSucceeded("applied")).toBe(true);
    expect(executionSucceeded("restored")).toBe(true);
    expect(executionSucceeded("partial")).toBe(false);
    expect(executionSucceeded("unknown_after_write")).toBe(false);
    expect(executionSucceeded("failed_before_write")).toBe(false);

    expect(
      executionStatusLabel("partial"),
    ).toContain("Partial execution");
    expect(
      executionStatusLabel("unknown_after_write"),
    ).toContain("UNKNOWN");
    expect(executionStatusLabel("failed_before_write")).toContain(
      "Failed before any write",
    );

    const baseResponse = {
      result: "failed_before_write",
      writesPerformed: false,
      stateMutated: false,
    } as Parameters<typeof executionMutationObserved>[0];
    expect(executionMutationObserved(baseResponse)).toBe(false);
    expect(
      executionMutationObserved({ ...baseResponse, stateMutated: true }),
    ).toBe(true);
    expect(
      executionMutationObserved({ ...baseResponse, writesPerformed: true }),
    ).toBe(true);
    expect(
      executionMutationObserved({ ...baseResponse, result: "unknown_after_write" }),
    ).toBe(true);
  });

  it("explains stale plan reasons and ignores non-stale errors", () => {
    expect(stalePlanMessage("confirmation_mismatch")).toBeNull();
    expect(stalePlanMessage("stale_plan", { reason: "state_changed" })).toContain(
      "Simulator state changed",
    );
    expect(stalePlanMessage("stale_plan", { reason: "expired" })).toContain(
      "expired",
    );
    expect(stalePlanMessage("stale_plan", {})).toContain("stale");
  });
});
