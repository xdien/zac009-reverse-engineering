import { invoke } from "@tauri-apps/api/core";
import type {
  ChannelReadResponse,
  ConnectionResponse,
  DiagnosticsResponse,
  OverviewResponse,
  StudioError,
} from "./types";

/** Narrow typed client interface consumed by the UI and injected in tests. */
export interface StudioClient {
  connection(): Promise<ConnectionResponse>;
  diagnostics(): Promise<DiagnosticsResponse>;
  readChannel(channel: string): Promise<ChannelReadResponse>;
  overview(): Promise<OverviewResponse>;
}

/** Tauri-backed client using only the four narrow app commands. */
export const tauriStudioClient: StudioClient = {
  connection: () => invoke<ConnectionResponse>("studio_connection"),
  diagnostics: () => invoke<DiagnosticsResponse>("studio_diagnostics"),
  readChannel: (channel: string) =>
    invoke<ChannelReadResponse>("studio_read_channel", { channel }),
  overview: () => invoke<OverviewResponse>("studio_overview"),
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
