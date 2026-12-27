import { useState } from "react";
import { normalizeStudioError, type StudioWriteClient } from "../api/client";
import type {
  CompareRequest,
  CompareResponse,
  CompareSourceRequest,
  PresetSummaryDto,
  StudioError,
} from "../api/types";
import { hexByte } from "../byteHex";
import {
  formatTimestamp,
  HashValue,
  LoadingNotice,
  SafetyFlagsList,
  StudioErrorPanel,
} from "./PresetShared";

type CompareState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "ready"; data: CompareResponse }
  | { status: "error"; error: StudioError };

function choiceToSource(choice: string): CompareSourceRequest | null {
  if (choice === "current") {
    return { current: true };
  }
  if (choice.startsWith("preset:")) {
    return { presetId: choice.slice("preset:".length) };
  }
  return null;
}

export function CompareSection({
  client,
  presets,
}: {
  client: StudioWriteClient;
  presets: readonly PresetSummaryDto[];
}) {
  const [baseChoice, setBaseChoice] = useState("current");
  const [targetChoice, setTargetChoice] = useState("");
  const [state, setState] = useState<CompareState>({ status: "idle" });

  const runCompare = () => {
    const base = choiceToSource(baseChoice);
    const target = choiceToSource(targetChoice);
    if (!base || !target) {
      return;
    }
    const request: CompareRequest = { base, target };
    setState({ status: "loading" });
    void client.compare(request).then(
      (data) => setState({ status: "ready", data }),
      (error: unknown) =>
        setState({ status: "error", error: normalizeStudioError(error) }),
    );
  };

  return (
    <section className="card" aria-labelledby="compare-heading" id="compare">
      <div className="card-header">
        <div>
          <p className="card-kicker">
            studio_compare · read-only base/target diff · zero writes
          </p>
          <h2 id="compare-heading">Compare presets and current state</h2>
        </div>
        <span className="badge badge-readonly">Read-only</span>
      </div>
      <p className="muted small">
        Compare chooses a base and target from saved local presets or the
        current simulator state. It performs zero writes and sends zero A1
        frames; unknown/padding records are reported raw with `UNKNOWN`
        evidence and never offered as writable controls. Device/preset mode is
        unknown (mode: null) on every side; fixture export mode 2 is capture
        metadata, not a device or preset mode.
      </p>

      <div className="compare-selects">
        <label className="field-label" htmlFor="compare-base-select">
          Compare base
          <select
            id="compare-base-select"
            className="select"
            value={baseChoice}
            onChange={(event) => setBaseChoice(event.target.value)}
          >
            <option value="current">Current simulator state</option>
            {presets.map((preset) => (
              <option
                key={`base-${preset.presetId}`}
                value={`preset:${preset.presetId}`}
              >
                {preset.name} · v{preset.version} · {preset.presetId}
              </option>
            ))}
          </select>
        </label>
        <label className="field-label" htmlFor="compare-target-select">
          Compare target
          <select
            id="compare-target-select"
            className="select"
            value={targetChoice}
            onChange={(event) => setTargetChoice(event.target.value)}
          >
            <option value="">Select target reference…</option>
            <option value="current">Current simulator state</option>
            {presets.map((preset) => (
              <option
                key={`target-${preset.presetId}`}
                value={`preset:${preset.presetId}`}
              >
                {preset.name} · v{preset.version} · {preset.presetId}
              </option>
            ))}
          </select>
        </label>
      </div>
      <div className="actions">
        <button
          type="button"
          className="button button--primary"
          onClick={runCompare}
          disabled={!targetChoice || state.status === "loading"}
        >
          {state.status === "loading"
            ? "Comparing references (read-only)…"
            : "Compare base vs target (read-only)"}
        </button>
      </div>

      {state.status === "loading" && (
        <LoadingNotice label="Comparing references (read-only)…" />
      )}

      {state.status === "error" && (
        <StudioErrorPanel
          title="Compare failed"
          error={state.error}
          note="Compare is read-only and modifies nothing; inspect the reference selection or retry."
        />
      )}

      {state.status === "ready" && <CompareResult data={state.data} />}
    </section>
  );
}

function ReferenceCard({
  label,
  reference,
}: {
  label: string;
  reference: CompareResponse["base"];
}) {
  return (
    <div className="compare-ref-card">
      <p className="card-kicker">{label}</p>
      <h4>
        {reference.kind}
        {reference.name ? ` · ${reference.name}` : ""}
      </h4>
      <dl className="kv-list kv-list--compact">
        <dt>Id</dt>
        <dd>
          {reference.id ? <HashValue value={reference.id} /> : "n/a"}
        </dd>
        <dt>Captured / created</dt>
        <dd>{formatTimestamp(reference.capturedAt)}</dd>
        <dt>Source / fixture</dt>
        <dd>
          {reference.source} · {reference.fixtureSource} · export mode metadata
          is capture metadata, not device/preset mode
        </dd>
        <dt>Identity / firmware / mode</dt>
        <dd>
          {reference.deviceIdentity} · {reference.firmware} ·{" "}
          {reference.serial} · mode{" "}
          {reference.mode === null ? "unknown (null)" : String(reference.mode)}{" "}
          ({reference.modeStatus})
        </dd>
        <dt>Bank03 SHA-256</dt>
        <dd>
          <HashValue value={reference.bank03Sha256} />
        </dd>
        <dt>Bank04 SHA-256</dt>
        <dd>
          <HashValue value={reference.bank04Sha256} />
        </dd>
        <dt>Globals SHA-256</dt>
        <dd>
          <HashValue value={reference.globalsSha256} />
        </dd>
      </dl>
    </div>
  );
}

function CompareResult({ data }: { data: CompareResponse }) {
  const changedChannels = data.channels.filter(
    (channel) => channel.changedRecordCount > 0,
  );
  const unchangedChannels = data.channels.filter(
    (channel) => channel.changedRecordCount === 0,
  );

  return (
    <div className="compare-result" aria-label="Read-only compare result">
      <div className="callout-note" role="note">
        <p>
          <strong>Read-only compare — zero writes.</strong> No A1 write frame
          was sent and neither reference was modified. Unknown/opaque records
          and padding bytes are reported raw with `UNKNOWN` evidence and are
          never presented as writable controls.
        </p>
      </div>

      <div className="compare-refs">
        <ReferenceCard label="Base reference" reference={data.base} />
        <ReferenceCard label="Target reference" reference={data.target} />
      </div>

      {data.metadataWarnings.length > 0 && (
        <div
          className="alert-panel alert-panel--warn"
          role="note"
          aria-label="Compare metadata warnings"
        >
          <p>
            <strong>Metadata warnings</strong> (identity/firmware/mode
            differences; mode is always unknown)
          </p>
          <ul className="bullet-list">
            {data.metadataWarnings.map((warning) => (
              <li key={warning}>{warning}</li>
            ))}
          </ul>
        </div>
      )}

      <dl className="kv-list kv-list--compact">
        <dt>Total records compared</dt>
        <dd>{data.totalRecords}</dd>
        <dt>Unchanged records</dt>
        <dd>{data.unchangedRecords}</dd>
        <dt>Changed records</dt>
        <dd>{data.changedRecords}</dd>
        <dt>Bank03 equal</dt>
        <dd>
          {String(data.bank03Equal)}
          {data.bank03Equal
            ? ""
            : " — Bank03 diagnostic bytes differ (read-only; not writable)"}
        </dd>
        <dt>Globals equal</dt>
        <dd>
          {String(data.globalsEqual)}
          {data.globalsEqual
            ? ""
            : " — globals bytes differ (not writable via narrow change set)"}
        </dd>
      </dl>

      {changedChannels.length === 0 ? (
        <p role="status">
          No record differences between base and target across all{" "}
          {data.totalRecords} records.
        </p>
      ) : (
        <div className="compare-channels">
          <h4>
            Changed channels ({changedChannels.length}) · per-record before/after
            diffs
          </h4>
          {changedChannels.map((channel) => (
            <section
              key={channel.channel}
              className="compare-channel"
              aria-labelledby={`compare-channel-${channel.channel}`}
            >
              <div className="section-head">
                <div>
                  <p className="card-kicker">
                    {channel.channel} · block {channel.blockIndex} ·{" "}
                    {channel.changedRecordCount} changed /{" "}
                    {channel.unchangedRecordCount} unchanged
                  </p>
                  <h5 id={`compare-channel-${channel.channel}`}>
                    {channel.channel} differences
                  </h5>
                </div>
                <span className="badge badge-danger">
                  {channel.changedRecordCount} changed
                </span>
              </div>
              <ul className="compare-record-list">
                {channel.changedRecords.map((record) => (
                  <li
                    key={`${channel.channel}-${record.record}`}
                    className="compare-record"
                  >
                    <div className="compare-record-head">
                      <strong>
                        r{String(record.record).padStart(2, "0")} · {record.kind}
                      </strong>
                      <span className="tag">record {record.record}</span>
                    </div>
                    <dl className="kv-list kv-list--compact">
                      <dt>Base raw hex</dt>
                      <dd>
                        <HashValue value={record.baseRawHex} />
                      </dd>
                      <dt>Target raw hex</dt>
                      <dd>
                        <HashValue value={record.targetRawHex} />
                      </dd>
                      <dt>Byte diffs</dt>
                      <dd>
                        <ul className="byte-diff-list">
                          {record.byteDiffs.map((diff) => (
                            <li key={`${diff.recordOffset}-${diff.blockOffset}`}>
                              byte {diff.recordOffset} (block offset{" "}
                              {diff.blockOffset}): base{" "}
                              {hexByte(diff.base)} → target{" "}
                              {hexByte(diff.target)}
                            </li>
                          ))}
                        </ul>
                      </dd>
                      <dt>Decoded field diffs</dt>
                      <dd>
                        {record.decodedDiff.length === 0 ? (
                          <span className="muted small">
                            No decoded field diff reported for this record.
                          </span>
                        ) : (
                          <ul className="decoded-diff-list">
                            {record.decodedDiff.map((diff, index) => (
                              <li key={`${diff.field}-${index}`}>
                                <code>{diff.field}</code>{" "}
                                <span className="evidence-chip" data-class={diff.evidenceClass}>
                                  {diff.evidenceClass}
                                </span>{" "}
                                {diff.base} → {diff.target}
                              </li>
                            ))}
                          </ul>
                        )}
                      </dd>
                    </dl>
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
      )}

      {unchangedChannels.length > 0 && (
        <p className="muted small">
          Unchanged channels:{" "}
          {unchangedChannels
            .map(
              (channel) =>
                `${channel.channel} (${channel.unchangedRecordCount} records)`,
            )
            .join(", ")}
          .
        </p>
      )}

      <details className="disclosure">
        <summary>Compare verification flags, warnings &amp; limitations</summary>
        <SafetyFlagsList flags={data.verification} />
        <ul className="bullet-list">
          {data.warnings.map((warning) => (
            <li key={warning}>{warning}</li>
          ))}
          {data.limitations.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
      </details>
    </div>
  );
}
