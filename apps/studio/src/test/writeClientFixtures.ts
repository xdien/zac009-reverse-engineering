import { expect, vi } from "vitest";

import compareGolden from "../../contracts/compare.json";
import connectionGolden from "../../contracts/connection.json";
import diagnosticsGolden from "../../contracts/diagnostics.json";
import diagnosticsExportGolden from "../../contracts/diagnostics_export.json";
import diagnosticsTraceGolden from "../../contracts/diagnostics_trace.json";
import executePlanGolden from "../../contracts/execute_plan.json";
import overviewGolden from "../../contracts/overview.json";
import planApplyGolden from "../../contracts/plan_apply.json";
import planRestoreGolden from "../../contracts/plan_restore.json";
import presetDeleteGolden from "../../contracts/preset_delete.json";
import presetListGolden from "../../contracts/preset_list.json";
import presetLoadSnapshotGolden from "../../contracts/preset_load_snapshot.json";
import presetSaveGolden from "../../contracts/preset_save.json";
import channelGolden from "../../contracts/read_channel_h1.json";
import snapshotGolden from "../../contracts/snapshot.json";
import verifyStateGolden from "../../contracts/verify_state.json";
import type { StudioBackendClient } from "../api/client";
import type {
  ChannelReadResponse,
  CompareResponse,
  ConnectionResponse,
  DiagnosticsExportResponse,
  DiagnosticsResponse,
  DiagnosticsTraceResponse,
  ExecutePlanResponse,
  OverviewResponse,
  PlanResponse,
  PresetDeleteResponse,
  PresetListResponse,
  PresetLoadSnapshotResponse,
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

export function makePresetLoadedSnapshot(
  overrides: Partial<PresetLoadSnapshotResponse> = {},
): PresetLoadSnapshotResponse {
  return {
    ...(clone(presetLoadSnapshotGolden) as unknown as PresetLoadSnapshotResponse),
    ...overrides,
  };
}

export function makeDiagnosticsTrace(
  overrides: Partial<DiagnosticsTraceResponse> = {},
): DiagnosticsTraceResponse {
  return {
    ...(clone(diagnosticsTraceGolden) as unknown as DiagnosticsTraceResponse),
    ...overrides,
  };
}

export function makeDiagnosticsExport(
  overrides: Partial<DiagnosticsExportResponse> = {},
): DiagnosticsExportResponse {
  return {
    ...(clone(diagnosticsExportGolden) as unknown as DiagnosticsExportResponse),
    ...overrides,
  };
}

export interface WriteClientMocks {
  client: StudioBackendClient;
  connection: ReturnType<typeof vi.fn>;
  diagnostics: ReturnType<typeof vi.fn>;
  diagnosticsTrace: ReturnType<typeof vi.fn>;
  diagnosticsExport: ReturnType<typeof vi.fn>;
  overview: ReturnType<typeof vi.fn>;
  readChannel: ReturnType<typeof vi.fn>;
  snapshotCapture: ReturnType<typeof vi.fn>;
  presetsList: ReturnType<typeof vi.fn>;
  presetSave: ReturnType<typeof vi.fn>;
  presetGet: ReturnType<typeof vi.fn>;
  presetDelete: ReturnType<typeof vi.fn>;
  presetLoadSnapshot: ReturnType<typeof vi.fn>;
  compare: ReturnType<typeof vi.fn>;
  planApply: ReturnType<typeof vi.fn>;
  executePlan: ReturnType<typeof vi.fn>;
  verifyState: ReturnType<typeof vi.fn>;
  planRestore: ReturnType<typeof vi.fn>;
  executeRestore: ReturnType<typeof vi.fn>;
}

/** Build a complete typed mock client with golden defaults. */
export function makeWriteClient(
  overrides: Partial<StudioBackendClient> = {},
  readChannelImpl: (channel: string) => ChannelReadResponse = (channel) =>
    makeChannelForTest(channel),
): WriteClientMocks {
  const connection = vi.fn(async () =>
    clone(connectionGolden) as unknown as ConnectionResponse,
  );
  const diagnostics = vi.fn(async () =>
    clone(diagnosticsGolden) as unknown as DiagnosticsResponse,
  );
  const diagnosticsTrace = vi.fn(async () =>
    clone(diagnosticsTraceGolden) as unknown as DiagnosticsTraceResponse,
  );
  const diagnosticsExport = vi.fn(async () =>
    clone(diagnosticsExportGolden) as unknown as DiagnosticsExportResponse,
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
  const presetLoadSnapshot = vi.fn(async () => makePresetLoadedSnapshot());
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

  const client: StudioBackendClient = {
    connection,
    diagnostics,
    diagnosticsTrace,
    diagnosticsExport,
    readChannel,
    overview,
    snapshotCapture,
    presetsList,
    presetSave,
    presetGet,
    presetDelete,
    presetLoadSnapshot,
    compare,
    planApply,
    executePlan,
    verifyState,
    planRestore,
    executeRestore,
    measurementImportCsv: vi.fn(),
    measurementImportWav: vi.fn(),
    measurementList: vi.fn(),
    measurementPreview: vi.fn(),
    measurementDelete: vi.fn(),
    autoEqPropose: vi.fn(),
    autoTaManual: vi.fn(),
    autoTaAcoustic: vi.fn(),
    ...overrides,
  };

  return {
    client,
    connection,
    diagnostics,
    diagnosticsTrace,
    diagnosticsExport,
    overview,
    readChannel,
    snapshotCapture,
    presetsList,
    presetSave,
    presetGet,
    presetDelete,
    presetLoadSnapshot,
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
