import { expect, vi } from "vitest";

import autoEqProposalGolden from "../../contracts/auto_eq_proposal.json";
import autoEqRefusalGolden from "../../contracts/auto_eq_refusal.json";
import autoTaAcousticProposalGolden from "../../contracts/auto_ta_acoustic_proposal.json";
import autoTaAcousticRefusalGolden from "../../contracts/auto_ta_acoustic_refusal.json";
import autoTaManualProposalGolden from "../../contracts/auto_ta_manual_proposal.json";
import autoTaManualRefusalGolden from "../../contracts/auto_ta_manual_refusal.json";
import compareGolden from "../../contracts/compare.json";
import connectionGolden from "../../contracts/connection.json";
import diagnosticsGolden from "../../contracts/diagnostics.json";
import diagnosticsExportGolden from "../../contracts/diagnostics_export.json";
import diagnosticsTraceGolden from "../../contracts/diagnostics_trace.json";
import executePlanGolden from "../../contracts/execute_plan.json";
import measurementDeleteGolden from "../../contracts/measurement_delete.json";
import measurementImportCsvGolden from "../../contracts/measurement_import_csv.json";
import measurementImportWavGolden from "../../contracts/measurement_import_wav.json";
import measurementListGolden from "../../contracts/measurement_list.json";
import measurementPreviewCsvGolden from "../../contracts/measurement_preview_csv.json";
import measurementPreviewWavGolden from "../../contracts/measurement_preview_wav.json";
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
  AutoEqResponse,
  AutoTaAcousticResponse,
  AutoTaManualResponse,
  ChannelReadResponse,
  CompareResponse,
  ConnectionResponse,
  DiagnosticsExportResponse,
  DiagnosticsResponse,
  DiagnosticsTraceResponse,
  ExecutePlanResponse,
  MeasurementDeleteResponse,
  MeasurementImportResponse,
  MeasurementListResponse,
  MeasurementPreviewResponse,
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
  measurementImportCsv: ReturnType<typeof vi.fn>;
  measurementImportWav: ReturnType<typeof vi.fn>;
  measurementList: ReturnType<typeof vi.fn>;
  measurementPreview: ReturnType<typeof vi.fn>;
  measurementDelete: ReturnType<typeof vi.fn>;
  autoEqPropose: ReturnType<typeof vi.fn>;
  autoTaManual: ReturnType<typeof vi.fn>;
  autoTaAcoustic: ReturnType<typeof vi.fn>;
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
  const measurementImportCsv = vi.fn(
    async () => clone(measurementImportCsvGolden) as unknown as MeasurementImportResponse,
  );
  const measurementImportWav = vi.fn(
    async () => clone(measurementImportWavGolden) as unknown as MeasurementImportResponse,
  );
  const measurementList = vi.fn(
    async () => clone(measurementListGolden) as unknown as MeasurementListResponse,
  );
  const measurementPreview = vi.fn(
    async () => clone(measurementPreviewCsvGolden) as unknown as MeasurementPreviewResponse,
  );
  const measurementDelete = vi.fn(
    async (request: { measurementId: string }) => ({
      ...(clone(measurementDeleteGolden) as unknown as MeasurementDeleteResponse),
      deletedMeasurementId: request.measurementId,
    }),
  );
  const autoEqPropose = vi.fn(
    async () => clone(autoEqProposalGolden) as unknown as AutoEqResponse,
  );
  const autoTaManual = vi.fn(
    async () => clone(autoTaManualProposalGolden) as unknown as AutoTaManualResponse,
  );
  const autoTaAcoustic = vi.fn(
    async () => clone(autoTaAcousticProposalGolden) as unknown as AutoTaAcousticResponse,
  );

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
    measurementImportCsv,
    measurementImportWav,
    measurementList,
    measurementPreview,
    measurementDelete,
    autoEqPropose,
    autoTaManual,
    autoTaAcoustic,
    lifecycleInvalidate: vi.fn(async (request: { reason: string }) => ({
      ok: true as const,
      simulated: true as const,
      transport: "simulator" as const,
      reason: request.reason as "hidden" | "pagehide" | "blur" | "disconnect",
      lifecycleGeneration: 1,
      invalidatedPending: 0,
      writesPerformed: false as const,
      a1Frames: 0,
      a2Frames: 0,
      verification: {
        persistedVerified: false as const,
        dspAudioEffectVerified: false as const,
        hardwareValidated: false as const,
      },
    })),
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
    measurementImportCsv,
    measurementImportWav,
    measurementList,
    measurementPreview,
    measurementDelete,
    autoEqPropose,
    autoTaManual,
    autoTaAcoustic,
  };
}


export function makeMeasurementList(
  overrides: Partial<MeasurementListResponse> = {},
): MeasurementListResponse {
  return {
    ...(clone(measurementListGolden) as unknown as MeasurementListResponse),
    ...overrides,
  };
}

export function makeMeasurementImportCsv(
  overrides: Partial<MeasurementImportResponse> = {},
): MeasurementImportResponse {
  return {
    ...(clone(measurementImportCsvGolden) as unknown as MeasurementImportResponse),
    ...overrides,
  };
}

export function makeMeasurementImportWav(
  overrides: Partial<MeasurementImportResponse> = {},
): MeasurementImportResponse {
  return {
    ...(clone(measurementImportWavGolden) as unknown as MeasurementImportResponse),
    ...overrides,
  };
}

export function makeMeasurementPreviewCsv(
  overrides: Partial<MeasurementPreviewResponse> = {},
): MeasurementPreviewResponse {
  return {
    ...(clone(measurementPreviewCsvGolden) as unknown as MeasurementPreviewResponse),
    ...overrides,
  };
}

export function makeMeasurementPreviewWav(
  overrides: Partial<MeasurementPreviewResponse> = {},
): MeasurementPreviewResponse {
  return {
    ...(clone(measurementPreviewWavGolden) as unknown as MeasurementPreviewResponse),
    ...overrides,
  };
}

export function makeAutoEqProposal(
  overrides: Partial<AutoEqResponse> = {},
): AutoEqResponse {
  return {
    ...(clone(autoEqProposalGolden) as unknown as AutoEqResponse),
    ...overrides,
  };
}

export function makeAutoEqRefusal(
  overrides: Partial<AutoEqResponse> = {},
): AutoEqResponse {
  return {
    ...(clone(autoEqRefusalGolden) as unknown as AutoEqResponse),
    ...overrides,
  };
}

export function makeAutoTaManualProposal(
  overrides: Partial<AutoTaManualResponse> = {},
): AutoTaManualResponse {
  return {
    ...(clone(autoTaManualProposalGolden) as unknown as AutoTaManualResponse),
    ...overrides,
  };
}

export function makeAutoTaManualRefusal(
  overrides: Partial<AutoTaManualResponse> = {},
): AutoTaManualResponse {
  return {
    ...(clone(autoTaManualRefusalGolden) as unknown as AutoTaManualResponse),
    ...overrides,
  };
}

export function makeAutoTaAcousticProposal(
  overrides: Partial<AutoTaAcousticResponse> = {},
): AutoTaAcousticResponse {
  return {
    ...(clone(autoTaAcousticProposalGolden) as unknown as AutoTaAcousticResponse),
    ...overrides,
  };
}

export function makeAutoTaAcousticRefusal(
  overrides: Partial<AutoTaAcousticResponse> = {},
): AutoTaAcousticResponse {
  return {
    ...(clone(autoTaAcousticRefusalGolden) as unknown as AutoTaAcousticResponse),
    ...overrides,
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
