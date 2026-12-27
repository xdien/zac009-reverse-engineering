import { invoke } from "@tauri-apps/api/core";
import type {
  ApplyPlanRequest,
  ChannelReadResponse,
  CompareRequest,
  CompareResponse,
  ConnectionResponse,
  DiagnosticsExportResponse,
  DiagnosticsResponse,
  DiagnosticsTraceResponse,
  ExecutePlanRequest,
  ExecutePlanResponse,
  OverviewResponse,
  PlanResponse,
  PlanRestoreRequest,
  PresetDeleteResponse,
  PresetIdRequest,
  PresetListResponse,
  PresetLoadSnapshotResponse,
  PresetResponse,
  PresetSaveRequest,
  SnapshotDto,
  StudioError,
  VerifyStateRequest,
  VerifyStateResponse,
} from "./types";

/** Narrow typed read-only client interface consumed by existing UI/tests. */
export interface StudioClient {
  connection(): Promise<ConnectionResponse>;
  diagnostics(): Promise<DiagnosticsResponse>;
  readChannel(channel: string): Promise<ChannelReadResponse>;
  overview(): Promise<OverviewResponse>;
}

/**
 * Full typed simulator-only client surface for P3-05b screens (snapshots,
 * local presets, dry-run plans, explicit apply/verify/restore). All write
 * calls are simulator-only and require explicit plan confirmation values.
 */
export interface StudioWriteClient extends StudioClient {
  snapshotCapture(): Promise<SnapshotDto>;
  presetsList(): Promise<PresetListResponse>;
  presetSave(request: PresetSaveRequest): Promise<PresetResponse>;
  presetGet(request: PresetIdRequest): Promise<PresetResponse>;
  presetDelete(request: PresetIdRequest): Promise<PresetDeleteResponse>;
  compare(request: CompareRequest): Promise<CompareResponse>;
  planApply(request: ApplyPlanRequest): Promise<PlanResponse>;
  executePlan(request: ExecutePlanRequest): Promise<ExecutePlanResponse>;
  verifyState(request: VerifyStateRequest): Promise<VerifyStateResponse>;
  planRestore(request: PlanRestoreRequest): Promise<PlanResponse>;
  executeRestore(request: ExecutePlanRequest): Promise<ExecutePlanResponse>;
}

/**
 * Extended backend client surface for diagnostics trace/export and persisted
 * preset snapshot loading. Separate from `StudioWriteClient` so existing
 * screen mocks that implement the Phase 3 screen surface stay type-valid until
 * the frontend consumes these new methods.
 */
export interface StudioBackendClient extends StudioWriteClient {
  diagnosticsTrace(): Promise<DiagnosticsTraceResponse>;
  diagnosticsExport(): Promise<DiagnosticsExportResponse>;
  presetLoadSnapshot(request: PresetIdRequest): Promise<PresetLoadSnapshotResponse>;
}

/** Tauri-backed client using only the narrow typed app commands. */
export const tauriStudioClient: StudioBackendClient = {
  connection: () => invoke<ConnectionResponse>("studio_connection"),
  diagnostics: () => invoke<DiagnosticsResponse>("studio_diagnostics"),
  diagnosticsTrace: () =>
    invoke<DiagnosticsTraceResponse>("studio_diagnostics_trace"),
  diagnosticsExport: () =>
    invoke<DiagnosticsExportResponse>("studio_diagnostics_export"),
  readChannel: (channel: string) =>
    invoke<ChannelReadResponse>("studio_read_channel", { channel }),
  overview: () => invoke<OverviewResponse>("studio_overview"),
  snapshotCapture: () => invoke<SnapshotDto>("studio_snapshot_capture"),
  presetsList: () => invoke<PresetListResponse>("studio_presets_list"),
  presetSave: (request: PresetSaveRequest) =>
    invoke<PresetResponse>("studio_preset_save", { request }),
  presetGet: (request: PresetIdRequest) =>
    invoke<PresetResponse>("studio_preset_get", { request }),
  presetDelete: (request: PresetIdRequest) =>
    invoke<PresetDeleteResponse>("studio_preset_delete", { request }),
  presetLoadSnapshot: (request: PresetIdRequest) =>
    invoke<PresetLoadSnapshotResponse>("studio_preset_load_snapshot", {
      request,
    }),
  compare: (request: CompareRequest) =>
    invoke<CompareResponse>("studio_compare", { request }),
  planApply: (request: ApplyPlanRequest) =>
    invoke<PlanResponse>("studio_plan_apply", { request }),
  executePlan: (request: ExecutePlanRequest) =>
    invoke<ExecutePlanResponse>("studio_execute_plan", { request }),
  verifyState: (request: VerifyStateRequest) =>
    invoke<VerifyStateResponse>("studio_verify_state", { request }),
  planRestore: (request: PlanRestoreRequest) =>
    invoke<PlanResponse>("studio_plan_restore", { request }),
  executeRestore: (request: ExecutePlanRequest) =>
    invoke<ExecutePlanResponse>("studio_execute_restore", { request }),
};

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

/** Runtime guard for a backend `StudioError` payload. */
export function isStudioError(value: unknown): value is StudioError {
  if (!isRecord(value)) {
    return false;
  }
  return typeof value.code === "string" && typeof value.message === "string";
}

/** Normalize any thrown/rejected value into the typed error shape. */
export function normalizeStudioError(error: unknown): StudioError {
  if (isStudioError(error)) {
    const normalized: StudioError = {
      code: error.code,
      message: error.message,
    };
    if (isRecord(error.details)) {
      normalized.details = error.details;
    }
    return normalized;
  }
  if (error instanceof Error) {
    return {
      code: "client_error",
      message: error.message || "Unexpected client error.",
    };
  }
  if (typeof error === "string" && error.length > 0) {
    return { code: "client_error", message: error };
  }
  return {
    code: "unknown_error",
    message: "Unexpected backend error.",
  };
}

/** Loading state for one backend command request. */
export type LoadState<T> =
  | { status: "loading" }
  | { status: "ready"; data: T }
  | { status: "error"; error: StudioError };
