import { useCallback, useEffect, useState } from "react";
import type { FormEvent } from "react";
import {
  normalizeStudioError,
  type LoadState,
  type StudioBackendClient,
} from "../api/client";
import type {
  ChannelReadResponse,
  DiagnosticsExportResponse,
  DiagnosticsResponse,
  DiagnosticsTraceResponse,
  OperationHistoryDto,
  RawLogEntryDto,
  StudioError,
} from "../api/types";
import { StudioErrorPanel } from "./PresetShared";
import { SectionJump } from "./SectionJump";

const CHANNELS = ["H1", "H2", "H3", "H4", "H5", "H6", "H7", "H8", "H9", "H10"];

type ReadState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "ready"; data: ChannelReadResponse }
  | { status: "error"; error: StudioError };

type ExportState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "ready"; data: DiagnosticsExportResponse }
  | { status: "error"; error: StudioError };

interface DiagnosticsScreenProps {
  client: StudioBackendClient;
}

function formatOptionalNumber(value: number | null): string {
  return value === null ? "—" : String(value);
}

function formatOptionalBool(value: boolean | null): string {
  return value === null ? "—" : value ? "true" : "false";
}

function formatKind(value: number | null): string {
  if (value === null) {
    return "—";
  }
  const hex = value.toString(16).padStart(2, "0").toUpperCase();
  return `${value} (0x${hex})`;
}

function legacyCopyText(text: string): boolean {
  if (typeof document === "undefined" || !document.body) {
    return false;
  }
  if (typeof document.execCommand !== "function") {
    return false;
  }
  const textarea = document.createElement("textarea");
  textarea.value = text;
  textarea.setAttribute("readonly", "");
  textarea.style.position = "fixed";
  textarea.style.top = "-1000px";
  textarea.style.left = "-1000px";
  document.body.appendChild(textarea);
  let copied = false;
  try {
    textarea.select();
    copied = document.execCommand("copy");
  } catch {
    copied = false;
  }
  document.body.removeChild(textarea);
  return copied;
}

function safeExportFilename(filenameHint: string): string {
  const cleaned = filenameHint.replace(/[\\/]/g, "_").trim();
  return cleaned.length > 0 ? cleaned : "zac-studio-diagnostics.json";
}

export function DiagnosticsScreen({ client }: DiagnosticsScreenProps) {
  const [diagnostics, setDiagnostics] = useState<LoadState<DiagnosticsResponse>>({
    status: "loading",
  });
  const [trace, setTrace] = useState<LoadState<DiagnosticsTraceResponse>>({
    status: "loading",
  });
  const [traceCounter, setTraceCounter] = useState(0);
  const [channel, setChannel] = useState("H1");
  const [readState, setReadState] = useState<ReadState>({ status: "idle" });

  const loadDiagnostics = useCallback(() => {
    setDiagnostics({ status: "loading" });
    void client.diagnostics().then(
      (data) => setDiagnostics({ status: "ready", data }),
      (error: unknown) =>
        setDiagnostics({ status: "error", error: normalizeStudioError(error) }),
    );
  }, [client]);

  useEffect(() => {
    loadDiagnostics();
  }, [loadDiagnostics]);

  const loadTrace = useCallback(() => {
    setTrace({ status: "loading" });
    void client.diagnosticsTrace().then(
      (data) => setTrace({ status: "ready", data }),
      (error: unknown) =>
        setTrace({ status: "error", error: normalizeStudioError(error) }),
    );
  }, [client]);

  useEffect(() => {
    loadTrace();
  }, [loadTrace, traceCounter]);

  const refreshTrace = () => {
    setTraceCounter((value) => value + 1);
  };

  const submitRead = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setReadState({ status: "loading" });
    void client.readChannel(channel).then(
      (data) => setReadState({ status: "ready", data }),
      (error: unknown) =>
        setReadState({ status: "error", error: normalizeStudioError(error) }),
    );
  };

  return (
    <section className="page" aria-labelledby="diagnostics-heading">
      <div className="page-header">
        <p className="eyebrow">Safe diagnostics · evidence status · raw frames</p>
        <h1 id="diagnostics-heading">Diagnostics</h1>
        <p className="lede">
          Host-path-free simulator diagnostics, bounded raw simulator protocol
          log and operation history, sanitized in-memory export, plus a
          read-only channel read console. Everything here comes from the
          in-memory simulator command boundary; raw frames are simulator-only
          and no hardware device, device node, network or personal data is
          accessed.
        </p>
      </div>

      <SectionJump
        links={[
          { href: "#channel-reader", label: "Channel reader" },
          { href: "#diagnostics-trace", label: "Trace" },
          { href: "#diagnostics-export", label: "Export" },
        ]}
      />

      {diagnostics.status === "loading" && (
        <div className="card status-card" role="status" aria-live="polite">
          <span className="spinner" aria-hidden="true" />
          <div>
            <h2>Loading diagnostics…</h2>
            <p className="muted">Reading session, fixture and evidence summary.</p>
          </div>
        </div>
      )}

      {diagnostics.status === "error" && (
        <div className="card error-card" role="alert">
          <div className="card-header">
            <div>
              <p className="card-kicker">studio_diagnostics failed</p>
              <h2>Diagnostics unavailable</h2>
            </div>
            <span className="badge badge-danger">Error</span>
          </div>
          <p className="error-code">
            <code>{diagnostics.error.code}</code>
          </p>
          <p className="error-message">{diagnostics.error.message}</p>
          <div className="actions">
            <button
              type="button"
              className="button button--primary"
              onClick={loadDiagnostics}
            >
              Retry diagnostics
            </button>
          </div>
        </div>
      )}

      {diagnostics.status === "ready" && (
        <div className="stack">
          <DiagnosticsSummary data={diagnostics.data} onRefresh={loadDiagnostics} />

          <TraceSection
            state={trace}
            onRefresh={refreshTrace}
          />

          <ExportSection client={client} />

          <section className="card" aria-labelledby="channel-reader-heading" id="channel-reader">
            <div className="card-header">
              <div>
                <p className="card-kicker">studio_read_channel · H1..H10</p>
                <h2 id="channel-reader-heading">Read-only channel inspector</h2>
              </div>
              <span className="badge badge-readonly">Read-only</span>
            </div>
            <p className="muted">
              Reads one Bank04 block from the in-memory simulator and decodes raw
              records plus typed fields with evidence classes. This inspector is
              read-only and performs no writes; explicit simulator-only
              apply/restore live on the Presets screen.
            </p>
            <form className="channel-form" onSubmit={submitRead}>
              <label className="field-label" htmlFor="channel-select">
                Channel
                <select
                  id="channel-select"
                  className="select"
                  value={channel}
                  disabled={readState.status === "loading"}
                  onChange={(event) => setChannel(event.target.value)}
                >
                  {CHANNELS.map((label) => (
                    <option key={label} value={label}>
                      {label}
                    </option>
                  ))}
                </select>
              </label>
              <button
                type="submit"
                className="button button--primary"
                disabled={readState.status === "loading"}
              >
                {readState.status === "loading"
                  ? "Reading…"
                  : "Read channel (read-only)"}
              </button>
            </form>

            {readState.status === "error" && (
              <div className="alert-panel" role="alert">
                <p>
                  <strong>Channel read failed</strong>{" "}
                  <code>{readState.error.code}</code>
                </p>
                <p>{readState.error.message}</p>
              </div>
            )}

            {readState.status === "ready" && (
              <ChannelResult data={readState.data} />
            )}
          </section>
        </div>
      )}
    </section>
  );
}

function directionClass(direction: string): string {
  if (direction === "wire_tx" || direction === "request") {
    return "trace-dir trace-dir--tx";
  }
  if (direction === "wire_rx" || direction === "reply") {
    return "trace-dir trace-dir--rx";
  }
  if (direction === "fault" || direction === "error") {
    return "trace-dir trace-dir--fault";
  }
  return "trace-dir";
}

function RawLogTable({ entries }: { entries: readonly RawLogEntryDto[] }) {
  if (entries.length === 0) {
    return (
      <p className="muted" role="status">
        No raw simulator log entries recorded yet.
      </p>
    );
  }
  return (
    <div>
      <p className="table-scroll-hint" aria-hidden="true">
        Scroll sideways to see the full trace row.
      </p>
    <div
      className="table-scroll table-scroll--trace"
      role="region"
      aria-label="Raw simulator log entries, scroll sideways"
      tabIndex={0}
    >
      <table className="data-table trace-table">
        <caption>
          Bounded raw simulator protocol log ({entries.length} entries shown).
          Raw frames are simulator-only, never hardware traffic.
        </caption>
        <thead>
          <tr>
            <th scope="col">Seq</th>
            <th scope="col">Direction</th>
            <th scope="col">Kind</th>
            <th scope="col">Address / slot / group</th>
            <th scope="col">Index / selector</th>
            <th scope="col">Echo</th>
            <th scope="col">Payload</th>
            <th scope="col">Length</th>
            <th scope="col">Hex</th>
            <th scope="col">Note</th>
          </tr>
        </thead>
        <tbody>
          {entries.map((entry) => (
            <tr key={`raw-${entry.seq}`}>
              <td>{entry.seq}</td>
              <td>
                <span className={directionClass(entry.direction)}>
                  {entry.direction}
                </span>
              </td>
              <td>{formatKind(entry.kind)}</td>
              <td>
                {formatOptionalNumber(entry.address)} /{" "}
                {formatOptionalNumber(entry.slot)} /{" "}
                {formatOptionalNumber(entry.group)}
              </td>
              <td>
                {formatOptionalNumber(entry.index)} /{" "}
                {formatOptionalNumber(entry.selector)}
              </td>
              <td>{entry.echo ?? "—"}</td>
              <td>{formatOptionalNumber(entry.payloadLen)}</td>
              <td>{entry.length}</td>
              <td>
                <code className="trace-hex">{entry.hex}</code>
              </td>
              <td>{entry.note || "—"}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
    </div>
  );
}

function OperationHistoryTable({
  entries,
}: {
  entries: readonly OperationHistoryDto[];
}) {
  if (entries.length === 0) {
    return (
      <p className="muted" role="status">
        No operation history entries recorded yet.
      </p>
    );
  }
  return (
    <div>
      <p className="table-scroll-hint" aria-hidden="true">
        Scroll sideways to see the full history row.
      </p>
    <div
      className="table-scroll table-scroll--trace"
      role="region"
      aria-label="Simulator operation history, scroll sideways"
      tabIndex={0}
    >
      <table className="data-table trace-table">
        <caption>
          Bounded simulator operation history ({entries.length} entries shown).
          ACK, readback and state mutation are distinct classes.
        </caption>
        <thead>
          <tr>
            <th scope="col">Seq</th>
            <th scope="col">Action</th>
            <th scope="col">Summary</th>
            <th scope="col">Channel / plan</th>
            <th scope="col">Result / error</th>
            <th scope="col">A1 / A2 frames</th>
            <th scope="col">Writes</th>
            <th scope="col">ACK / readback</th>
          </tr>
        </thead>
        <tbody>
          {entries.map((entry) => (
            <tr key={`history-${entry.seq}`}>
              <td>{entry.seq}</td>
              <td>
                <code>{entry.action}</code>
              </td>
              <td>{entry.summary}</td>
              <td>
                {entry.channel ?? "—"}
                {entry.planKind ? ` · ${entry.planKind}` : ""}
              </td>
              <td>
                {entry.result ?? "—"}
                {entry.errorCode ? (
                  <>
                    {" "}
                    · <code>{entry.errorCode}</code>
                  </>
                ) : null}
              </td>
              <td>
                {entry.a1Frames} / {entry.a2Frames}
              </td>
              <td>
                attempted {entry.writesAttempted} · performed{" "}
                {formatOptionalBool(entry.writesPerformed)}
              </td>
              <td>
                ack {formatOptionalBool(entry.ackReceived)} · readback{" "}
                {formatOptionalBool(entry.readbackPerformed)} (matches{" "}
                {formatOptionalBool(entry.readbackMatches)})
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
    </div>
  );
}

function TraceSection({
  state,
  onRefresh,
}: {
  state: LoadState<DiagnosticsTraceResponse>;
  onRefresh: () => void;
}) {
  return (
    <section
      className="card"
      aria-labelledby="diag-trace-heading"
      id="diagnostics-trace"
    >
      <div className="card-header">
        <div>
          <p className="card-kicker">
            studio_diagnostics_trace · read-only simulator log · zero writes
          </p>
          <h2 id="diag-trace-heading">
            Raw simulator trace &amp; operation history
          </h2>
        </div>
        <div className="tag-row">
          <span className="badge badge-sim">Simulator-only raw frames</span>
          <button
            type="button"
            className="button"
            onClick={onRefresh}
            disabled={state.status === "loading"}
          >
            {state.status === "loading"
              ? "Refreshing trace…"
              : "Refresh trace (read-only)"}
          </button>
        </div>
      </div>
      <p className="muted small">
        Bounded raw simulator protocol log entries and bounded operation
        history from this in-memory simulator session only. Reading the trace is
        read-only (zero A1 frames, zero mutations); entries are sanitized and
        truncated, contain no host paths or secrets, and are not hardware
        traffic, EEPROM evidence or audio proof.
      </p>

      {state.status === "loading" && (
        <div className="status-card" role="status" aria-live="polite">
          <span className="spinner" aria-hidden="true" />
          <div>
            <p>
              <strong>Loading raw simulator trace…</strong>
            </p>
            <p className="muted small">
              Reading simulator log entries and operation history read-only.
            </p>
          </div>
        </div>
      )}

      {state.status === "error" && (
        <StudioErrorPanel
          title="Diagnostics trace unavailable"
          error={state.error}
          note="Trace reads are read-only and performed zero writes; no simulator state was modified. Retry is safe."
        >
          <div className="actions">
            <button
              type="button"
              className="button button--primary"
              onClick={onRefresh}
            >
              Retry trace (read-only)
            </button>
          </div>
        </StudioErrorPanel>
      )}

      {state.status === "ready" && (
        <div className="stack">
          <section
            className="card trace-counts"
            aria-labelledby="diag-trace-counts-heading"
          >
            <div className="card-header">
              <div>
                <p className="card-kicker">
                  Bounds · totals · truncation indicators
                </p>
                <h3 id="diag-trace-counts-heading">Trace counts</h3>
              </div>
              <span
                className={
                  state.data.logTruncated || state.data.historyTruncated
                    ? "badge badge-sim"
                    : "badge badge-readonly"
                }
              >
                {state.data.logTruncated || state.data.historyTruncated
                  ? "Bounded — older entries omitted"
                  : "Complete within limits"}
              </span>
            </div>
            <dl className="kv-list kv-list--compact">
              <dt>Raw log entries</dt>
              <dd>
                showing {state.data.rawLog.length} of {state.data.logTotal} ·
                limit {state.data.logLimit} · truncated:{" "}
                {String(state.data.logTruncated)}
              </dd>
              <dt>Operation history</dt>
              <dd>
                showing {state.data.operationHistory.length} of{" "}
                {state.data.historyTotal} · limit {state.data.historyLimit} ·
                truncated: {String(state.data.historyTruncated)}
              </dd>
              <dt>Frame totals</dt>
              <dd>
                A1 write requests: {state.data.a1FramesTotal} · A2 read
                requests: {state.data.a2FramesTotal}
              </dd>
              <dt>Scope flags</dt>
              <dd>
                simulated: {String(state.data.simulated)} · readOnly:{" "}
                {String(state.data.readOnly)} · hardwareAccess:{" "}
                {String(state.data.hardwareAccess)} · networkAccess:{" "}
                {String(state.data.networkAccess)} · persistenceEnabled:{" "}
                {String(state.data.persistenceEnabled)}
              </dd>
              <dt>Proof flags</dt>
              <dd>
                persistedVerified:{" "}
                {String(state.data.verification.persistedVerified)} ·
                dspEffectVerified:{" "}
                {String(state.data.verification.dspEffectVerified)} ·
                hardwareValidated:{" "}
                {String(state.data.verification.hardwareValidated)}
              </dd>
            </dl>
            <details className="disclosure">
              <summary>Trace warnings &amp; limitations</summary>
              <h4>Warnings</h4>
              <ul className="bullet-list">
                {state.data.warnings.map((warning) => (
                  <li key={warning}>{warning}</li>
                ))}
              </ul>
              <h4>Limitations</h4>
              <ul className="bullet-list">
                {state.data.limitations.map((item) => (
                  <li key={item}>{item}</li>
                ))}
              </ul>
            </details>
          </section>

          <div>
            <h3>Raw simulator log ({state.data.rawLog.length})</h3>
            <RawLogTable entries={state.data.rawLog} />
          </div>

          <div>
            <h3>Operation history ({state.data.operationHistory.length})</h3>
            <OperationHistoryTable entries={state.data.operationHistory} />
          </div>
        </div>
      )}
    </section>
  );
}

function ExportSection({ client }: { client: StudioBackendClient }) {
  const [exportState, setExportState] = useState<ExportState>({
    status: "idle",
  });
  const [copyStatus, setCopyStatus] = useState<{
    ok: boolean;
    message: string;
  } | null>(null);
  const [downloadStatus, setDownloadStatus] = useState<string | null>(null);

  const generateExport = () => {
    setExportState({ status: "loading" });
    setCopyStatus(null);
    setDownloadStatus(null);
    void client.diagnosticsExport().then(
      (data) => setExportState({ status: "ready", data }),
      (error: unknown) =>
        setExportState({
          status: "error",
          error: normalizeStudioError(error),
        }),
    );
  };

  const copyExport = async () => {
    if (exportState.status !== "ready") {
      return;
    }
    const data = exportState.data;
    let copied = false;
    if (
      typeof navigator !== "undefined" &&
      typeof navigator.clipboard?.writeText === "function"
    ) {
      try {
        await navigator.clipboard.writeText(data.content);
        copied = true;
      } catch {
        copied = false;
      }
    }
    if (!copied) {
      copied = legacyCopyText(data.content);
    }
    setCopyStatus(
      copied
        ? {
            ok: true,
            message: `Copied ${data.contentBytes} bytes of sanitized diagnostics JSON to the clipboard.`,
          }
        : {
            ok: false,
            message:
              "Clipboard unavailable — select the bundle preview and copy it manually.",
          },
    );
  };

  const downloadExport = () => {
    if (exportState.status !== "ready") {
      return;
    }
    const data = exportState.data;
    const filename = safeExportFilename(data.filenameHint);
    if (
      typeof URL === "undefined" ||
      typeof URL.createObjectURL !== "function" ||
      typeof Blob === "undefined"
    ) {
      setDownloadStatus(
        "Browser download unavailable in this environment — use Copy and save the sanitized JSON manually.",
      );
      return;
    }
    const blob = new Blob([data.content], { type: data.mimeType });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = filename;
    document.body.appendChild(anchor);
    anchor.click();
    anchor.remove();
    if (typeof URL.revokeObjectURL === "function") {
      URL.revokeObjectURL(url);
    }
    setDownloadStatus(
      `Download prepared: ${filename} (${data.contentBytes} bytes).`,
    );
  };

  const data = exportState.status === "ready" ? exportState.data : null;

  return (
    <section
      className="card"
      aria-labelledby="diag-export-heading"
      id="diagnostics-export"
    >
      <div className="card-header">
        <div>
          <p className="card-kicker">
            studio_diagnostics_export · in-memory sanitized bundle · no app
            file write
          </p>
          <h2 id="diag-export-heading">Sanitized diagnostics export</h2>
        </div>
        <div className="tag-row">
          <span className="badge badge-readonly">Path-free JSON</span>
          <button
            type="button"
            className="button button--primary"
            onClick={generateExport}
            disabled={exportState.status === "loading"}
          >
            {exportState.status === "loading"
              ? "Generating sanitized export…"
              : data
                ? "Regenerate sanitized export (in-memory)"
                : "Generate sanitized export (in-memory)"}
          </button>
        </div>
      </div>
      <p className="muted small">
        Generates a deterministic, sanitized, path-free JSON bundle in memory
        (no file is written by the app and no filesystem plugin is used).
        Copy or browser download transfers only the returned string; the bundle
        is simulator-only and is not hardware, EEPROM or audio proof.
      </p>

      {exportState.status === "loading" && (
        <div className="status-card" role="status" aria-live="polite">
          <span className="spinner" aria-hidden="true" />
          <div>
            <p>
              <strong>Generating sanitized diagnostics bundle…</strong>
            </p>
            <p className="muted small">
              Read-only (zero A1 frames); no file is written by the app.
            </p>
          </div>
        </div>
      )}

      {exportState.status === "error" && (
        <StudioErrorPanel
          title="Sanitized diagnostics export failed"
          error={exportState.error}
          note="Export generation is read-only and performed zero writes; no file was created. Retry is safe."
        >
          <div className="actions">
            <button
              type="button"
              className="button button--primary"
              onClick={generateExport}
            >
              Retry sanitized export
            </button>
          </div>
        </StudioErrorPanel>
      )}

      {data && (
        <div className="export-result">
          <dl className="kv-list kv-list--compact">
            <dt>Schema</dt>
            <dd className="value-mono">{data.exportSchema}</dd>
            <dt>MIME type</dt>
            <dd className="value-mono">{data.mimeType}</dd>
            <dt>Filename hint</dt>
            <dd className="value-mono">{data.filenameHint}</dd>
            <dt>Byte length</dt>
            <dd>{data.contentBytes} bytes</dd>
            <dt>SHA-256</dt>
            <dd className="value-mono">{data.contentSha256}</dd>
            <dt>Versions</dt>
            <dd>
              app v{data.appVersion} · contract v{data.contractVersion} ·
              protocol v{data.protocolVersion}
            </dd>
            <dt>Safety flags</dt>
            <dd>
              simulated: {String(data.simulated)} · readOnly:{" "}
              {String(data.readOnly)} · hardwareAccess:{" "}
              {String(data.hardwareAccess)} · networkAccess:{" "}
              {String(data.networkAccess)} · persistenceEnabled:{" "}
              {String(data.persistenceEnabled)} · persistedVerified:{" "}
              {String(data.verification.persistedVerified)} ·
              dspEffectVerified:{" "}
              {String(data.verification.dspEffectVerified)} ·
              hardwareValidated:{" "}
              {String(data.verification.hardwareValidated)}
            </dd>
          </dl>

          <div className="actions">
            <button
              type="button"
              className="button"
              onClick={() => void copyExport()}
              disabled={data.content.length === 0}
            >
              Copy sanitized JSON
            </button>
            <button
              type="button"
              className="button"
              onClick={downloadExport}
              disabled={data.content.length === 0}
            >
              Download sanitized JSON ({safeExportFilename(data.filenameHint)})
            </button>
          </div>
          {copyStatus && (
            <p
              className={
                copyStatus.ok ? "muted small" : "field-error"
              }
              role="status"
              aria-live="polite"
            >
              {copyStatus.message}
            </p>
          )}
          {downloadStatus && (
            <p className="muted small" role="status" aria-live="polite">
              {downloadStatus}
            </p>
          )}

          <details className="disclosure">
            <summary>Export warnings &amp; limitations</summary>
            <h4>Warnings</h4>
            <ul className="bullet-list">
              {data.warnings.map((warning) => (
                <li key={warning}>{warning}</li>
              ))}
            </ul>
            <h4>Limitations</h4>
            <ul className="bullet-list">
              {data.limitations.map((item) => (
                <li key={item}>{item}</li>
              ))}
            </ul>
          </details>

          <h3>Sanitized bundle preview</h3>
          {data.content.length === 0 ? (
            <p className="muted" role="status">
              Export bundle content is empty.
            </p>
          ) : (
            <pre
              className="hex-block export-preview"
              aria-label="Sanitized diagnostic bundle preview"
              tabIndex={0}
            >
              {data.content}
            </pre>
          )}
        </div>
      )}
    </section>
  );
}

function VerificationTiles({
  verification,
}: {
  verification: DiagnosticsResponse["verification"];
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

function DiagnosticsSummary({
  data,
  onRefresh,
}: {
  data: DiagnosticsResponse;
  onRefresh: () => void;
}) {
  return (
    <>
      {!data.serviceReady && (
        <div className="card error-card" role="alert">
          <div className="card-header">
            <div>
              <p className="card-kicker">Service not ready</p>
              <h2>Simulator session unavailable</h2>
            </div>
            <span className="badge badge-danger">Not ready</span>
          </div>
          {data.failure && (
            <>
              <p className="error-code">
                <code>{data.failure.code}</code>
              </p>
              <p className="error-message">{data.failure.message}</p>
            </>
          )}
        </div>
      )}

      <div className="grid-2">
        <section className="card" aria-labelledby="diag-service-heading">
          <div className="card-header">
            <div>
              <p className="card-kicker">
                contract v{data.contractVersion} · app v{data.appVersion}
              </p>
              <h2 id="diag-service-heading">Service &amp; transport</h2>
            </div>
            <span
              className={
                data.serviceReady
                  ? "badge badge-readonly"
                  : "badge badge-danger"
              }
            >
              {data.serviceReady ? "Service ready" : "Service not ready"}
            </span>
          </div>
          <dl className="kv-list">
            <dt>Simulated</dt>
            <dd>{String(data.simulated)}</dd>
            <dt>Transport</dt>
            <dd className="value-mono">{data.transport}</dd>
            <dt>Read-only</dt>
            <dd>{String(data.readOnly)}</dd>
            <dt>Hardware access</dt>
            <dd>{String(data.hardwareAccess)}</dd>
            <dt>Network access</dt>
            <dd>{String(data.networkAccess)}</dd>
            <dt>Persistence enabled</dt>
            <dd>{String(data.persistenceEnabled)}</dd>
            <dt>Fixture source</dt>
            <dd className="value-mono">{data.fixtureSource}</dd>
            <dt>Loaded fixtures</dt>
            <dd>{data.fixtures.length}</dd>
          </dl>
          <div className="actions">
            <button type="button" className="button" onClick={onRefresh}>
              Refresh diagnostics
            </button>
          </div>
        </section>

        <section className="card" aria-labelledby="diag-session-heading">
          <div className="card-header">
            <div>
              <p className="card-kicker">Read-only session state</p>
              <h2 id="diag-session-heading">Session</h2>
            </div>
          </div>
          {data.session ? (
            <dl className="kv-list">
              <dt>Write policy</dt>
              <dd className="value-mono">{data.session.writePolicy}</dd>
              <dt>Version verified</dt>
              <dd>{String(data.session.verified)}</dd>
              <dt>Faulted</dt>
              <dd>{String(data.session.faulted)}</dd>
              <dt>Closed</dt>
              <dd>{String(data.session.closed)}</dd>
              <dt>Identity matches</dt>
              <dd>{String(data.session.deviceIdentityMatches)}</dd>
              <dt>Write recovery</dt>
              <dd className="value-mono">{data.session.writeRecoveryState}</dd>
              <dt>Read calls served</dt>
              <dd>{data.session.readCalls}</dd>
              <dt>DSP effect verified</dt>
              <dd>{String(data.session.dspEffectVerified)}</dd>
              <dt>Persistence verified</dt>
              <dd>{String(data.session.persistedVerified)}</dd>
            </dl>
          ) : (
            <p className="muted">No open simulator session.</p>
          )}
          <div className="verification-block">
            <h3>Proof flags</h3>
            <VerificationTiles verification={data.verification} />
          </div>
        </section>
      </div>

      <div className="grid-2">
        <section className="card" aria-labelledby="diag-evidence-heading">
          <div className="card-header">
            <div>
              <p className="card-kicker">ADR-0003 vocabulary</p>
              <h2 id="diag-evidence-heading">Evidence classes</h2>
            </div>
          </div>
          <div className="tag-row">
            {data.evidence.classes.map((evidenceClass) => (
              <span
                className="evidence-chip"
                data-class={evidenceClass}
                key={evidenceClass}
              >
                {evidenceClass}
              </span>
            ))}
          </div>
          <p className="muted small">
            Auxiliary markers: {data.evidence.auxiliaryMarkers.join(", ")}
          </p>
          <p className="muted small">{data.evidence.note}</p>
          <p className="muted small">Source: {data.evidence.source}</p>
        </section>

        <section className="card" aria-labelledby="diag-unsupported-heading">
          <div className="card-header">
            <div>
              <p className="card-kicker">Explicitly out of scope</p>
              <h2 id="diag-unsupported-heading">Unsupported &amp; read-only</h2>
            </div>
          </div>
          <ul className="bullet-list">
            {data.unsupported.map((item) => (
              <li key={item}>{item}</li>
            ))}
          </ul>
        </section>
      </div>

      <section className="card" aria-labelledby="diag-limits-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">Backend-reported scope</p>
            <h2 id="diag-limits-heading">Warnings &amp; limitations</h2>
          </div>
        </div>
        <div className="grid-2">
          <div>
            <h3>Warnings</h3>
            <ul className="bullet-list">
              {data.warnings.map((warning) => (
                <li key={warning}>{warning}</li>
              ))}
            </ul>
          </div>
          <div>
            <h3>Limitations</h3>
            <ul className="bullet-list">
              {data.limitations.map((limitation) => (
                <li key={limitation}>{limitation}</li>
              ))}
            </ul>
          </div>
        </div>
      </section>
    </>
  );
}

function ChannelResult({ data }: { data: ChannelReadResponse }) {
  const firstBand = data.peq.bands[0];
  return (
    <div className="channel-result" aria-live="polite">
      <div className="card-header">
        <div>
          <p className="card-kicker">Decoded Bank04 block</p>
          <h3>
            {data.channel} · block {data.blockIndex}
          </h3>
        </div>
        <div className="tag-row">
          <span className="badge badge-sim">Simulated</span>
          <span className="badge badge-readonly">Read-only</span>
        </div>
      </div>

      <dl className="kv-list kv-list--compact">
        <dt>Channel</dt>
        <dd className="value-mono">
          {data.channel} (number {data.channelNumber}, block {data.blockIndex},
          group {data.group})
        </dd>
        <dt>Block size</dt>
        <dd>{data.blockSize} bytes</dd>
        <dt>Block SHA-256</dt>
        <dd className="value-mono">{data.blockSha256}</dd>
        <dt>Output r31</dt>
        <dd>
          <span className="value-mono">
            enable {data.output.enable.rawHex} (
            {data.output.enable.enabled === null
              ? "unknown"
              : data.output.enable.enabled
                ? "enabled"
                : "muted"}
            ) · polarity {data.output.polarity.label} · gain{" "}
            {data.output.gain.gainDb} dB (raw {data.output.gain.raw}) · time raw{" "}
            {data.output.time.raw} ({data.output.time.inferredDelayMs} ms
            inferred)
          </span>
        </dd>
        <dt>PEQ</dt>
        <dd>
          {data.peq.bandCount} bands · runtime-verified scope:{" "}
          {data.peq.verifiedScope.channel} block {data.peq.verifiedScope.block} r
          {data.peq.verifiedScope.record}
          {firstBand && (
            <span className="muted">
              {" "}
              · first band {firstBand.freq.hz} Hz / {firstBand.gain.db} dB /{" "}
              {firstBand.bandwidth.octaves} Oct
            </span>
          )}
        </dd>
        <dt>Crossover r32</dt>
        <dd>
          HPF {data.crossover.hpfFreq.hz} Hz ({data.crossover.hpfFreq.evidenceClass})
          {" · "}LPF {data.crossover.lpfFreq.hz} Hz (
          {data.crossover.lpfFreq.evidenceClass}) · toggles{" "}
          {data.crossover.togglesSupported ? "supported" : "unsupported"}
        </dd>
        <dt>Routing r33</dt>
        <dd>
          active lanes [{data.routing.activeLanes.join(", ") || "none"}] · off
          lanes [{data.routing.offLanes.join(", ") || "none"}] · outside verified
          [{data.routing.outsideVerifiedValues.map((lane) => lane.lane).join(", ")}
          ]
        </dd>
      </dl>

      <div className="tag-row evidence-row" aria-label="Key evidence classes">
        <span className="evidence-chip" data-class={data.output.gain.evidenceClass}>
          output.gain {data.output.gain.evidenceClass}
        </span>
        <span
          className="evidence-chip"
          data-class={data.output.time.functionalEvidenceClass}
        >
          output.time {data.output.time.functionalEvidenceClass}
        </span>
        <span
          className="evidence-chip"
          data-class={data.output.time.encodingEvidenceClass}
        >
          time encoding {data.output.time.encodingEvidenceClass}
        </span>
        <span
          className="evidence-chip"
          data-class={data.peq.bands[0]?.freq.evidenceClass ?? "UNKNOWN"}
        >
          eq.freq {data.peq.bands[0]?.freq.evidenceClass ?? "UNKNOWN"}
        </span>
        <span
          className="evidence-chip"
          data-class={data.output.unknownBytes.eqOnEvidenceClass}
        >
          r31 bytes 6..7 {data.output.unknownBytes.eqOnEvidenceClass}
        </span>
      </div>

      <h4>Unknown records (read-only)</h4>
      <ul className="bullet-list">
        {data.unknownRecords.map((record) => (
          <li key={record.record}>
            <code>r{record.record}</code>{" "}
            <span className="value-mono">{record.rawHex}</span>{" "}
            <span className="evidence-chip" data-class={record.evidenceClass}>
              {record.evidenceClass}
            </span>{" "}
            read-only
            <span className="muted small"> — {record.note}</span>
          </li>
        ))}
      </ul>

      <h4>Unsupported notes</h4>
      <ul className="bullet-list">
        {data.unsupported.map((note) => (
          <li key={note}>{note}</li>
        ))}
      </ul>

      <details className="disclosure">
        <summary>Raw block hex (296 bytes)</summary>
        <pre className="hex-block">{data.rawHex}</pre>
      </details>

      <details className="disclosure">
        <summary>Raw records (37 × 8-byte)</summary>
        <ul className="raw-record-list">
          {data.records.map((record) => (
            <li key={record.record}>
              <span className="raw-record-index">
                r{String(record.record).padStart(2, "0")} · {record.kind} · +
                {record.offset}
              </span>
              <code>{record.rawHex}</code>
            </li>
          ))}
        </ul>
      </details>

      <details className="disclosure">
        <summary>Evidence entries ({data.evidence.length})</summary>
        <ul className="evidence-list">
          {data.evidence.map((entry) => (
            <li key={entry.field}>
              <div className="tag-row">
                <code>{entry.field}</code>
                <span
                  className="evidence-chip"
                  data-class={entry.evidenceClass}
                >
                  {entry.evidenceClass}
                </span>
                {entry.encodingEvidenceClass && (
                  <span
                    className="evidence-chip"
                    data-class={entry.encodingEvidenceClass}
                  >
                    encoding {entry.encodingEvidenceClass}
                  </span>
                )}
              </div>
              <p className="muted small">{entry.basis}</p>
            </li>
          ))}
        </ul>
      </details>

      <p className="muted small">
        persistedVerified: {String(data.verification.persistedVerified)} ·
        dspEffectVerified: {String(data.verification.dspEffectVerified)} ·
        hardwareValidated: {String(data.verification.hardwareValidated)}
      </p>
    </div>
  );
}
