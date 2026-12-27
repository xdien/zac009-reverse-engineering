import { expect, vi } from "vitest";

import compareGolden from "../../contracts/compare.json";
import connectionGolden from "../../contracts/connection.json";
import diagnosticsGolden from "../../contracts/diagnostics.json";
import executePlanGolden from "../../contracts/execute_plan.json";
import overviewGolden from "../../contracts/overview.json";
import planApplyGolden from "../../contracts/plan_apply.json";
import planRestoreGolden from "../../contracts/plan_restore.json";
import presetDeleteGolden from "../../contracts/preset_delete.json";
import presetListGolden from "../../contracts/preset_list.json";
import presetSaveGolden from "../../contracts/preset_save.json";
import channelGolden from "../../contracts/read_channel_h1.json";
import snapshotGolden from "../../contracts/snapshot.json";
import verifyStateGolden from "../../contracts/verify_state.json";
import type { StudioWriteClient } from "../api/client";
import type {
  ChannelReadResponse,
  CompareResponse,
  ConnectionResponse,
  DiagnosticsResponse,
  ExecutePlanResponse,
  OverviewResponse,
  PlanResponse,
  PresetDeleteResponse,
  PresetListResponse,
  PresetResponse,
  SnapshotDto,
  StudioError,
  VerifyStateResponse,
} from "../api/types";

export function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

export function makeChannelForTest(
  channel: string,
  mutate?: (data: ChannelReadResponse) => void,
): ChannelReadResponse {
  const data = clone(channelGolden) as unknown as ChannelReadResponse;
  const number = Number.parseInt(channel.replace(/^H/i, ""), 10);
  data.channel = `H${number}`;
  data.channelNumber = number;
  data.blockIndex = number - 1;
  mutate?.(data);
  return data;
}

export function makePlanApply(overrides: Partial<PlanResponse> = {}): PlanResponse {
  return {
    ...(clone(planApplyGolden) as unknown as PlanResponse),
    planId: "apply_plan_1",
    confirmationValue: "apply_plan_1",
    ...overrides,
  };
}

export function makePlanRestore(
  overrides: Partial<PlanResponse> = {},
): PlanResponse {
  return {
    ...(clone(planRestoreGolden) as unknown as PlanResponse),
    planId: "restore_plan_1",
    confirmationValue: "restore_plan_1",
    ...overrides,
  };
}

export function makeExecutePlan(
  overrides: Partial<ExecutePlanResponse> = {},
): ExecutePlanResponse {
  return {
    ...(clone(executePlanGolden) as unknown as ExecutePlanResponse),
    planId: "apply_plan_1",
    ...overrides,
  };
}

export function makeExecuteRestore(
  overrides: Partial<ExecutePlanResponse> = {},
): ExecutePlanResponse {
  return {
    ...(clone(executePlanGolden) as unknown as ExecutePlanResponse),
    planId: "restore_plan_1",
    planKind: "restore",
    result: "restored",
    ...overrides,
  };
}

export function makePresetSaved(
  overrides: Partial<PresetResponse["preset"]> = {},
): PresetResponse {
  const base = clone(presetSaveGolden) as unknown as PresetResponse;
  base.preset = { ...base.preset, ...overrides };
  return base;
}

export interface WriteClientMocks {
  client: StudioWriteClient;
  connection: ReturnType<typeof vi.fn>;
  diagnostics: ReturnType<typeof vi.fn>;
  overview: ReturnType<typeof vi.fn>;
  readChannel: ReturnType<typeof vi.fn>;
  snapshotCapture: ReturnType<typeof vi.fn>;
  presetsList: ReturnType<typeof vi.fn>;
  presetSave: ReturnType<typeof vi.fn>;
  presetGet: ReturnType<typeof vi.fn>;
  presetDelete: ReturnType<typeof vi.fn>;
  compare: ReturnType<typeof vi.fn>;
  planApply: ReturnType<typeof vi.fn>;
  executePlan: ReturnType<typeof vi.fn>;
  verifyState: ReturnType<typeof vi.fn>;
  planRestore: ReturnType<typeof vi.fn>;
  executeRestore: ReturnType<typeof vi.fn>;
}

/** Build a complete typed mock client with golden defaults. */
export function makeWriteClient(
  overrides: Partial<StudioWriteClient> = {},
  readChannelImpl: (channel: string) => ChannelReadResponse = (channel) =>
    makeChannelForTest(channel),
): WriteClientMocks {
  const connection = vi.fn(async () =>
    clone(connectionGolden) as unknown as ConnectionResponse,
  );
  const diagnostics = vi.fn(async () =>
    clone(diagnosticsGolden) as unknown as DiagnosticsResponse,
  );
  const overview = vi.fn(async () =>
    clone(overviewGolden) as unknown as OverviewResponse,
  );
  const readChannel = vi.fn(async (channel: string) =>
    readChannelImpl(channel),
  );
  const snapshotCapture = vi.fn(
    async () => clone(snapshotGolden) as unknown as SnapshotDto,
  );
  const presetsList = vi.fn(
    async () => clone(presetListGolden) as unknown as PresetListResponse,
  );
  const presetSave = vi.fn(async () => makePresetSaved());
  const presetGet = vi.fn(async () => makePresetSaved());
  const presetDelete = vi.fn(async (request: { presetId: string }) => ({
    ...(clone(presetDeleteGolden) as unknown as PresetDeleteResponse),
    deletedPresetId: request.presetId,
  }));
  const compare = vi.fn(
    async () => clone(compareGolden) as unknown as CompareResponse,
  );
  const planApply = vi.fn(async (request: { channel: string }) =>
    makePlanApply({ channel: request.channel }),
  );
  const executePlan = vi.fn(async () => makeExecutePlan());
  const verifyState = vi.fn(
    async () => clone(verifyStateGolden) as unknown as VerifyStateResponse,
  );
  const planRestore = vi.fn(async () => makePlanRestore());
  const executeRestore = vi.fn(async () => makeExecuteRestore());

  const client: StudioWriteClient = {
    connection,
    diagnostics,
    readChannel,
    overview,
    snapshotCapture,
    presetsList,
    presetSave,
    presetGet,
    presetDelete,
    compare,
    planApply,
    executePlan,
    verifyState,
    planRestore,
    executeRestore,
    ...overrides,
  };

  return {
    client,
    connection,
    diagnostics,
    overview,
    readChannel,
    snapshotCapture,
    presetsList,
    presetSave,
    presetGet,
    presetDelete,
    compare,
    planApply,
    executePlan,
    verifyState,
    planRestore,
    executeRestore,
  };
}

export function structuredError(
  code: string,
  message: string,
  details?: Record<string, unknown>,
): StudioError {
  return details ? { code, message, details } : { code, message };
}

/** Assert a mock has not been called with a confirmation-free execute payload. */
export function expectNoEmptyConfirmation(mock: ReturnType<typeof vi.fn>): void {
  for (const call of mock.mock.calls) {
    const request = call[0] as { confirmPlanId?: unknown } | undefined;
    expect(request?.confirmPlanId).toBeTypeOf("string");
    expect(String(request?.confirmPlanId).trim().length).toBeGreaterThan(0);
  }
}
