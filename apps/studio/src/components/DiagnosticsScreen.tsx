import { useCallback, useEffect, useState } from "react";
import type { FormEvent } from "react";
import {
  normalizeStudioError,
  type LoadState,
  type StudioClient,
} from "../api/client";
import type {
  ChannelReadResponse,
  DiagnosticsResponse,
  StudioError,
} from "../api/types";

const CHANNELS = ["H1", "H2", "H3", "H4", "H5", "H6", "H7", "H8", "H9", "H10"];

type ReadState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "ready"; data: ChannelReadResponse }
  | { status: "error"; error: StudioError };

interface DiagnosticsScreenProps {
  client: StudioClient;
}

export function DiagnosticsScreen({ client }: DiagnosticsScreenProps) {
  const [diagnostics, setDiagnostics] = useState<LoadState<DiagnosticsResponse>>({
    status: "loading",
  });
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
          Host-path-free scaffold diagnostics plus a read-only channel read console.
          Everything here comes from the in-memory simulator command boundary; no
          hardware device, device node, network or personal data is accessed.
        </p>
      </div>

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

          <section className="card" aria-labelledby="channel-reader-heading">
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
