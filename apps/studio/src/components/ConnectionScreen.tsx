import type { LoadState } from "../api/client";
import type { ConnectionResponse, StudioError } from "../api/types";

interface ConnectionScreenProps {
  state: LoadState<ConnectionResponse>;
  onRetry: () => void;
  onOpenDiagnostics: () => void;
}

export function ConnectionScreen({
  state,
  onRetry,
  onOpenDiagnostics,
}: ConnectionScreenProps) {
  return (
    <section className="page" aria-labelledby="connection-heading">
      <div className="page-header">
        <p className="eyebrow">Transport · device identity · offline demo</p>
        <h1 id="connection-heading">Connection</h1>
        <p className="lede">
          Offline Demo runs an in-memory simulator over tracked export-01 fixtures.
          It never opens USB, HID, UART or a device node. Device reads are
          read-only. On the Presets screen you can snapshot and save presets
          locally, dry-run a zero-write plan, explicitly confirm simulator-only
          apply/verify, and run a separate explicit restore. No hardware/HID
          write, device reset, mode-change, EEPROM flush or persistence command
          exists; writes affect only the in-memory simulator and prove no DSP
          audio effect, hardware validation or EEPROM persistence.
        </p>
      </div>

      {state.status === "loading" && (
        <div className="card status-card" role="status" aria-live="polite">
          <span className="spinner" aria-hidden="true" />
          <div>
            <h2>Opening read-only simulator session…</h2>
            <p className="muted">
              No hardware is attached or accessed. Fixture sizes and SHA-256 hashes are
              verified before the session opens.
            </p>
          </div>
        </div>
      )}

      {state.status === "error" && (
        <ErrorPanel error={state.error} onRetry={onRetry} />
      )}

      {state.status === "ready" && (
        <ConnectionDetails
          data={state.data}
          onRetry={onRetry}
          onOpenDiagnostics={onOpenDiagnostics}
        />
      )}
    </section>
  );
}

function ErrorPanel({
  error,
  onRetry,
}: {
  error: StudioError;
  onRetry: () => void;
}) {
  return (
    <div className="card error-card" role="alert">
      <div className="card-header">
        <div>
          <p className="card-kicker">Structured backend error</p>
          <h2>Simulator connection unavailable</h2>
        </div>
        <span className="badge badge-danger">No session</span>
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
      <p className="muted">
        No hardware fallback exists. The app will not open a USB/HID device when
        fixture or session loading fails.
      </p>
      <div className="actions">
        <button type="button" className="button button--primary" onClick={onRetry}>
          Retry simulator connection
        </button>
      </div>
    </div>
  );
}

function FlagTile({ label, value }: { label: string; value: boolean }) {
  return (
    <li className="flag-tile">
      <span className="flag-label">{label}</span>
      <span className="flag-value" data-true={value}>
        {value ? "true" : "false"} · {value ? "claimed" : "not proven"}
      </span>
    </li>
  );
}

function ConnectionDetails({
  data,
  onRetry,
  onOpenDiagnostics,
}: {
  data: ConnectionResponse;
  onRetry: () => void;
  onOpenDiagnostics: () => void;
}) {
  return (
    <div className="stack">
      <section className="sim-banner" aria-label="Simulation status">
        <div className="tag-row">
          <span className="badge badge-sim">Simulated device</span>
          <span className="badge badge-readonly">Read-only</span>
          <span className="badge badge-neutral">Offline Demo</span>
        </div>
        <p>
          <strong>Offline Demo / Simulator.</strong> This is not real hardware. The
          identity markers are supplied by <code>SimulatorTransport</code>, and all
          readback is in-memory simulator state, not a captured or live device.
        </p>
      </section>

      <div className="grid-2">
        <section className="card" aria-labelledby="device-heading">
          <div className="card-header">
            <div>
              <p className="card-kicker">Simulated endpoint</p>
              <h2 id="device-heading">Device identity</h2>
            </div>
            <span className="badge badge-sim">Simulator</span>
          </div>
          <dl className="kv-list">
            <dt>Identity</dt>
            <dd className="value-mono">{data.device.identity}</dd>
            <dt>Firmware</dt>
            <dd className="value-mono">{data.device.firmware}</dd>
            <dt>Serial</dt>
            <dd className="value-mono">{data.device.serial}</dd>
            <dt>Transport state</dt>
            <dd>{data.device.state}</dd>
            <dt>Device / preset mode</dt>
            <dd>
              <span className="flag-unknown">unknown</span>{" "}
              <code>mode: null</code>{" "}
              <span className="muted">
                (mode mapping is not decoded; no value is invented. The fixture
                &ldquo;export mode&rdquo; label below is capture metadata, not device
                or preset mode.)
              </span>
            </dd>
            <dt>Access</dt>
            <dd>
              <span className="badge badge-readonly">Read-only</span>{" "}
              <span className="muted">write policy: {data.device.writePolicy}</span>
            </dd>
          </dl>
        </section>

        <section className="card" aria-labelledby="protocol-heading">
          <div className="card-header">
            <div>
              <p className="card-kicker">
                contract v{data.contractVersion} · app v{data.appVersion}
              </p>
              <h2 id="protocol-heading">Session &amp; protocol</h2>
            </div>
            <span className="badge badge-neutral">Transport: {data.transport}</span>
          </div>
          <dl className="kv-list">
            <dt>Protocol</dt>
            <dd>{data.protocol.name}</dd>
            <dt>Report size</dt>
            <dd>{data.protocol.reportSize} bytes per report</dd>
            <dt>Framing</dt>
            <dd>{data.protocol.framing}</dd>
            <dt>Expected firmware</dt>
            <dd>
              <span className="value-mono">{data.protocol.expectedFirmware}</span>{" "}
              {data.protocol.firmwareMatchesExpected ? "· matches" : "· mismatch"}
            </dd>
            <dt>Expected identity</dt>
            <dd>
              <span className="value-mono">{data.protocol.expectedIdentity}</span>{" "}
              {data.protocol.identityMatchesExpected ? "· matches" : "· mismatch"}
            </dd>
            <dt>Version handshake</dt>
            <dd>
              {data.protocol.sessionVersionVerified
                ? "verified by session open (A2/09/04)"
                : "not verified"}
            </dd>
          </dl>
          <div className="verification-block">
            <h3>Evidence &amp; proof flags</h3>
            <p className="muted small">
              ACK, RAM readback, DSP audio effect and EEPROM persistence are distinct
              states. Simulator reads prove none of the following:
            </p>
            <ul className="flag-grid" aria-label="Verification flags">
              <FlagTile
                label="EEPROM persistence"
                value={data.verification.persistedVerified}
              />
              <FlagTile
                label="DSP audio effect"
                value={data.verification.dspEffectVerified}
              />
              <FlagTile
                label="Hardware validation"
                value={data.verification.hardwareValidated}
              />
            </ul>
          </div>
        </section>
      </div>

      <section className="card" aria-labelledby="fixtures-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">Fixture provenance · {data.fixtureSource}</p>
            <h2 id="fixtures-heading">Tracked fixture bundle</h2>
          </div>
          <span className="tag">{data.fixtures.length} fixtures loaded</span>
        </div>
        <ul className="fixture-list">
          {data.fixtures.map((fixture) => (
            <li className="fixture-item" key={fixture.name}>
              <div className="fixture-head">
                <span className="fixture-name">{fixture.name}</span>
                <div className="tag-row">
                  <span
                    className="evidence-chip"
                    data-class={fixture.evidenceClass}
                  >
                    {fixture.evidenceClass}
                  </span>
                  <span className="tag">export mode {fixture.mode}</span>
                  <span className="tag">{fixture.size} B</span>
                  <span className="tag">fw {fixture.firmwareVersion}</span>
                </div>
              </div>
              <dl className="kv-list kv-list--compact">
                <dt>SHA-256</dt>
                <dd className="value-mono">{fixture.sha256}</dd>
                <dt>Expected</dt>
                <dd className="value-mono">
                  {fixture.expectedSha256}
                  {fixture.sha256 === fixture.expectedSha256 ? (
                    <span className="hash-match"> · verified against manifest</span>
                  ) : (
                    <span className="hash-mismatch"> · mismatch</span>
                  )}
                </dd>
                <dt>Provenance</dt>
                <dd>{fixture.provenance}</dd>
                <dt>Limitations</dt>
                <dd>{fixture.limitations}</dd>
              </dl>
            </li>
          ))}
        </ul>
      </section>

      <div className="grid-2">
        <section className="card" aria-labelledby="globals-heading">
          <div className="card-header">
            <div>
              <p className="card-kicker">G0 / G1 / G2 defaults</p>
              <h2 id="globals-heading">Simulator default globals</h2>
            </div>
            <span className="badge badge-neutral">Not a device capture</span>
          </div>
          <p className="muted">{data.globals.note}</p>
          <dl className="kv-list kv-list--compact">
            <dt>Source</dt>
            <dd className="value-mono">{data.globals.source}</dd>
            <dt>Size</dt>
            <dd>{data.globals.size} bytes</dd>
            <dt>Raw hex</dt>
            <dd className="value-mono">{data.globals.rawHex}</dd>
            <dt>SHA-256</dt>
            <dd className="value-mono">{data.globals.sha256}</dd>
          </dl>
        </section>

        <section className="card" aria-labelledby="boundary-heading">
          <div className="card-header">
            <div>
              <p className="card-kicker">Safety boundary</p>
              <h2 id="boundary-heading">Read-only source · simulator-only explicit writes</h2>
            </div>
            <span className="badge badge-readonly">No hardware write path</span>
          </div>
          <ul className="check-list">
            <li>This connection screen and all device reads are read-only; no hardware write, reset, mode-change, EEPROM flush or persistence path exists.</li>
            <li>Simulator-only dry-run plans, explicit confirmed apply/verify and separate restore live on the Presets screen; mutations are in-memory and ephemeral.</li>
            <li>No HID, USB, UART, device-node or network access path exists.</li>
            <li>Hardware gates H1/H2 remain unauthorized; no hardware validation, EEPROM persistence or DSP audio-effect proof is claimed.</li>
          </ul>
          <div className="actions">
            <button
              type="button"
              className="button button--primary"
              onClick={onOpenDiagnostics}
            >
              Open diagnostics console
            </button>
            <button type="button" className="button" onClick={onRetry}>
              Refresh connection
            </button>
          </div>
        </section>
      </div>

      <section className="card" aria-labelledby="limits-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">Backend-reported scope</p>
            <h2 id="limits-heading">Warnings &amp; limitations</h2>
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
    </div>
  );
}
