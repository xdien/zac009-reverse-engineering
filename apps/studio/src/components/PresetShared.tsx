import type { ReactNode } from "react";
import type { SafetyFlagsDto, StudioError } from "../api/types";

export interface KnownSnapshot {
  id: string;
  label: string;
  origin: string;
  /**
   * False for prior-session preset source snapshots that are not yet in this
   * session's in-memory registry; they must be loaded explicitly with
   * `studio_preset_load_snapshot` (zero writes) before selection.
   */
  available?: boolean;
}

export function formatTimestamp(ms: number | null | undefined): string {
  if (ms === null || ms === undefined || !Number.isFinite(ms) || ms <= 0) {
    return "not recorded";
  }
  try {
    return new Date(ms).toISOString();
  } catch {
    return "not recorded";
  }
}

export function HashValue({
  value,
  label,
}: {
  value: string;
  label?: string;
}) {
  return (
    <code className="value-mono hash-text" aria-label={label}>
      {value}
    </code>
  );
}

/** Compact structured backend error panel (path-free payload rendered safely). */
export function StudioErrorPanel({
  title,
  error,
  note,
  children,
}: {
  title: string;
  error: StudioError;
  note?: string;
  children?: ReactNode;
}) {
  return (
    <div className="alert-panel error-panel" role="alert">
      <p>
        <strong>{title}</strong>
      </p>
      <p className="error-code">
        <code>{error.code}</code>
      </p>
      <p className="error-message">{error.message}</p>
      {note && <p className="small">{note}</p>}
      {error.details && (
        <details className="disclosure">
          <summary>Error details</summary>
          <pre className="hex-block">{JSON.stringify(error.details, null, 2)}</pre>
        </details>
      )}
      {children}
    </div>
  );
}

/** Explicit non-proof safety flags attached to snapshots/presets/plans. */
export function SafetyFlagsList({ flags }: { flags: SafetyFlagsDto }) {
  return (
    <dl className="kv-list kv-list--compact safety-flags" aria-label="Non-proof safety flags">
      <dt>EEPROM persistence</dt>
      <dd>
        persistedVerified: {String(flags.persistedVerified)} · not proven
      </dd>
      <dt>DSP audio effect</dt>
      <dd>
        dspAudioEffectVerified: {String(flags.dspAudioEffectVerified)} · not
        proven
      </dd>
      <dt>Hardware validation</dt>
      <dd>
        hardwareValidated: {String(flags.hardwareValidated)} · not proven
      </dd>
    </dl>
  );
}

export function LoadingNotice({ label }: { label: string }) {
  return (
    <div className="status-card card" role="status" aria-live="polite">
      <span className="spinner" aria-hidden="true" />
      <div>
        <h2>{label}</h2>
        <p className="muted small">Simulator-only local operation; no hardware access.</p>
      </div>
    </div>
  );
}
