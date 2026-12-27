import { useCallback, useEffect, useState } from "react";
import {
  normalizeStudioError,
  type StudioClient,
} from "../api/client";
import type {
  ChannelReadResponse,
  EvidenceClass,
  StudioError,
  VerificationFlags,
} from "../api/types";
import {
  loadChannelLabels,
  type ChannelLabelMap,
} from "../channelLabels";

export const CHANNELS = [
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

export const EVIDENCE_VOCABULARY: Array<{
  value: EvidenceClass;
  meaning: string;
}> = [
  {
    value: "VERIFIED_RUNTIME",
    meaning: "prior documented bench scope for specific channels/values — not a live measurement taken by this app",
  },
  {
    value: "VERIFIED_STATIC",
    meaning: "static firmware/peer analysis evidence",
  },
  {
    value: "OFFLINE_EMULATED",
    meaning: "offline emulator evidence, not hardware",
  },
  {
    value: "INFERRED",
    meaning: "modeled or inferred encoding — not a calibrated hardware fact",
  },
  {
    value: "UNKNOWN",
    meaning: "raw bytes only; semantics unknown and read-only",
  },
];

export function EvidenceChip({
  field,
  value,
}: {
  field?: string;
  value: string;
}) {
  return (
    <span className="evidence-chip" data-class={value}>
      {field ? `${field}: ${value}` : value}
    </span>
  );
}

export function EvidenceLegend() {
  return (
    <details className="disclosure evidence-legend">
      <summary>Evidence vocabulary legend</summary>
      <ul className="evidence-legend-list">
        {EVIDENCE_VOCABULARY.map((item) => (
          <li key={item.value}>
            <EvidenceChip value={item.value} /> <span>{item.meaning}</span>
          </li>
        ))}
      </ul>
    </details>
  );
}

export function ProofFlags({
  verification,
}: {
  verification: VerificationFlags;
}) {
  return (
    <ul className="flag-grid" aria-label="Verification flags">
      <li className="flag-tile">
        <span className="flag-label">EEPROM persistence</span>
        <span className="flag-value" data-true={verification.persistedVerified}>
          {String(verification.persistedVerified)} · not proven
        </span>
      </li>
      <li className="flag-tile">
        <span className="flag-label">DSP audio effect</span>
        <span className="flag-value" data-true={verification.dspEffectVerified}>
          {String(verification.dspEffectVerified)} · not proven
        </span>
      </li>
      <li className="flag-tile">
        <span className="flag-label">Hardware validation</span>
        <span className="flag-value" data-true={verification.hardwareValidated}>
          {String(verification.hardwareValidated)} · not proven
        </span>
      </li>
    </ul>
  );
}

export function SimulationBanner({
  simulated,
  transport,
  readOnly,
  verification,
}: {
  simulated: boolean;
  transport: string;
  readOnly: boolean;
  verification: VerificationFlags;
}) {
  return (
    <section className="sim-banner" aria-label="Simulation status">
      <div className="tag-row">
        <span className="badge badge-sim">Simulated device</span>
        <span className="badge badge-readonly">Read-only</span>
        <span className="badge badge-neutral">Offline Demo</span>
        <span className="badge badge-neutral">Transport: {transport}</span>
        <span className="badge badge-neutral">
          simulated: {String(simulated)} · readOnly: {String(readOnly)}
        </span>
      </div>
      <p>
        <strong>Offline Demo / Simulator.</strong> Values are decoded from tracked
        fixture bytes in the in-memory simulator session. They are not a live
        device capture and no hardware, HID, USB, UART or network path was
        opened.
      </p>
      <ProofFlags verification={verification} />
    </section>
  );
}

export function ChannelSelector({
  channel,
  onChange,
  labels,
  disabled,
  id = "editor-channel-select",
}: {
  channel: string;
  onChange: (channel: string) => void;
  labels?: ChannelLabelMap;
  disabled?: boolean;
  id?: string;
}) {
  return (
    <label className="field-label" htmlFor={id}>
      Channel
      <select
        id={id}
        className="select"
        value={channel}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value)}
      >
        {CHANNELS.map((item) => {
          const name = labels?.[item]?.name.trim();
          return (
            <option key={item} value={item}>
              {name ? `${item} — ${name}` : item}
            </option>
          );
        })}
      </select>
    </label>
  );
}

export function ChannelLocalLabel({
  channel,
  labels,
}: {
  channel: string;
  labels: ChannelLabelMap;
}) {
  const label = labels[channel];
  const name = label?.name.trim();
  const role = label?.role.trim();
  if (!name && !role) {
    return null;
  }
  return (
    <p className="local-label-display">
      Local label: {channel} · {name || "unnamed"}
      {role ? ` · ${role}` : ""}{" "}
      <span className="tag">not device data</span>
    </p>
  );
}

export function useChannelLabels(): ChannelLabelMap {
  const [labels] = useState<ChannelLabelMap>(() => loadChannelLabels());
  return labels;
}

export function LocalDraftBanner({
  dirty,
  valid,
  errors,
  canUndo,
  onUndo,
  onReset,
  extraNotes,
}: {
  dirty: boolean;
  valid: boolean;
  errors: readonly string[];
  canUndo: boolean;
  onUndo: () => void;
  onReset: () => void;
  extraNotes?: readonly string[];
}) {
  const stateLabel = !dirty
    ? "No draft changes"
    : valid
      ? "Valid draft (local only)"
      : "Not valid for apply";
  const stateBadgeClass = !dirty
    ? "badge badge-neutral"
    : valid
      ? "badge badge-readonly"
      : "badge badge-danger";
  return (
    <section className="draft-banner" aria-label="Local draft status" aria-live="polite">
      <div className="draft-banner-head">
        <div>
          <p className="card-kicker">Local draft · validation only</p>
          <h2>Local draft — not written to device; validation only</h2>
        </div>
        <span className={stateBadgeClass}>{stateLabel}</span>
      </div>
      <p className="muted small">
        Edits on this screen stay in this app session&apos;s memory only and are
        never written directly. Use the Presets screen to stage valid drafts as
        narrow typed changes, review a zero-write dry-run plan, and explicitly
        confirm simulator-only apply/verify or a separate explicit restore. No
        hardware write, device reset, mode-change, EEPROM flush or persistence
        path exists; Undo last change and Reset draft affect only this in-memory
        local draft.
      </p>
      {extraNotes && extraNotes.length > 0 && (
        <ul className="bullet-list">
          {extraNotes.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
      )}
      {dirty && errors.length > 0 && (
        <div className="alert-panel" role="alert">
          <p>
            <strong>Local draft is invalid — not valid for apply.</strong>
          </p>
          <ul className="bullet-list">
            {errors.map((error) => (
              <li key={error}>{error}</li>
            ))}
          </ul>
        </div>
      )}
      <div className="actions">
        <button
          type="button"
          className="button"
          onClick={onUndo}
          disabled={!canUndo}
        >
          Undo last change
        </button>
        <button
          type="button"
          className="button"
          onClick={onReset}
          disabled={!dirty}
        >
          Reset draft
        </button>
      </div>
    </section>
  );
}

export function ReadErrorPanel({
  title,
  error,
  onRetry,
  retryLabel,
}: {
  title: string;
  error: StudioError;
  onRetry: () => void;
  retryLabel: string;
}) {
  return (
    <div className="card error-card" role="alert">
      <div className="card-header">
        <div>
          <p className="card-kicker">Structured backend error</p>
          <h2>{title}</h2>
        </div>
        <span className="badge badge-danger">No data</span>
      </div>
      <p className="error-code">
        <code>{error.code}</code>
      </p>
      <p className="error-message">{error.message}</p>
      {error.details && (
        <details className="disclosure">
          <summary>Error details</summary>
          <pre className="hex-block">{JSON.stringify(error.details, null, 2)}</pre>
        </details>
      )}
      <p className="muted small">
        No hardware fallback exists. This screen stays read-only and will not open
        a USB/HID/UART/network path when fixture or session loading fails.
      </p>
      <div className="actions">
        <button type="button" className="button button--primary" onClick={onRetry}>
          {retryLabel}
        </button>
      </div>
    </div>
  );
}

export function LoadingCard({ label }: { label: string }) {
  return (
    <div className="card status-card" role="status" aria-live="polite">
      <span className="spinner" aria-hidden="true" />
      <div>
        <h2>Loading {label}…</h2>
        <p className="muted">
          Reading one Bank04 block read-only from the in-memory simulator
          session. No hardware is accessed.
        </p>
      </div>
    </div>
  );
}

export type ChannelReadView =
  | { status: "loading" }
  | { status: "ready"; data: ChannelReadResponse }
  | { status: "error"; error: StudioError };

/**
 * Read-only per-channel fetch with an in-memory cache, cancellation handling
 * and retry. Only `client.readChannel` is ever called.
 */
export function useChannelRead(client: StudioClient, channel: string) {
  const [cache, setCache] = useState<Record<string, ChannelReadResponse>>({});
  const [view, setView] = useState<{
    channel: string;
    state: ChannelReadView;
  }>({ channel, state: { status: "loading" } });
  const [retryCounter, setRetryCounter] = useState(0);

  useEffect(() => {
    const cached = cache[channel];
    if (cached) {
      setView({ channel, state: { status: "ready", data: cached } });
      return;
    }
    let cancelled = false;
    setView({ channel, state: { status: "loading" } });
    void client.readChannel(channel).then(
      (data) => {
        if (cancelled) {
          return;
        }
        setCache((current) => ({ ...current, [channel]: data }));
        setView({ channel, state: { status: "ready", data } });
      },
      (error: unknown) => {
        if (cancelled) {
          return;
        }
        setView({
          channel,
          state: { status: "error", error: normalizeStudioError(error) },
        });
      },
    );
    return () => {
      cancelled = true;
    };
  }, [client, channel, cache, retryCounter]);

  const retry = useCallback(() => {
    setCache((current) => {
      if (!(channel in current)) {
        return current;
      }
      const next = { ...current };
      delete next[channel];
      return next;
    });
    setRetryCounter((value) => value + 1);
  }, [channel]);

  const state: ChannelReadView =
    view.channel === channel ? view.state : { status: "loading" };
  return {
    state,
    retry,
    cached: cache[channel],
  };
}
