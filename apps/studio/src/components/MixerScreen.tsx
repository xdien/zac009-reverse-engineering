import { useEffect, useMemo, useState } from "react";
import { normalizeStudioError, type StudioClient } from "../api/client";
import type { ChannelReadResponse, StudioError } from "../api/types";
import {
  CHANNELS,
  ChannelLocalLabel,
  ChannelSelector,
  EvidenceChip,
  EvidenceLegend,
  LocalDraftBanner,
  ReadErrorPanel,
  SimulationBanner,
  useChannelLabels,
} from "./EditorShared";
import { useStudioDrafts } from "../studioDraftStore";
import {
  buildRoutingContribution,
  type StageContribution,
} from "../presetStaging";
import { hexByte } from "../byteHex";
import {
  ROUTING_LANE_OFF,
  ROUTING_LANE_ON,
  routingBaseLanes,
  routingLaneLabel,
  validateRoutingDraft,
  validateRoutingLaneRaw,
  type RoutingDraft,
} from "../routing";

type BulkState =
  | { status: "loading" }
  | { status: "ready"; entries: Array<{ channel: string; data: ChannelReadResponse }> }
  | { status: "error"; error: StudioError };

function lanesEqual(a: readonly number[], b: readonly number[]): boolean {
  return a.length === b.length && a.every((value, index) => value === b[index]);
}

export function MixerScreen({ client }: { client: StudioClient }) {
  const [channel, setChannel] = useState("H1");
  const labels = useChannelLabels();
  const [state, setState] = useState<BulkState>({ status: "loading" });
  const [reloadCounter, setReloadCounter] = useState(0);
  const { routing: drafts, setContribution } = useStudioDrafts();
  const [rejectedMessage, setRejectedMessage] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setState({ status: "loading" });
    void Promise.all(
      CHANNELS.map(async (target) => ({
        channel: target,
        data: await client.readChannel(target),
      })),
    ).then(
      (entries) => {
        if (!cancelled) {
          setState({ status: "ready", entries });
        }
      },
      (error: unknown) => {
        if (!cancelled) {
          setState({
            status: "error",
            error: normalizeStudioError(error),
          });
        }
      },
    );
    return () => {
      cancelled = true;
    };
  }, [client, reloadCounter]);

  useEffect(() => {
    setRejectedMessage(null);
  }, [channel]);

  return (
    <section className="page" aria-labelledby="mixer-heading">
      <div className="page-header">
        <p className="eyebrow">Read-only r33 routing matrix · local draft</p>
        <h1 id="mixer-heading">Mixer</h1>
        <p className="lede">
          Routing matrix for H1–H10 decoded from read-only r33 records. Observed
          conservative lane values are 0x00 (off) and 0x64 (100% weight
          candidate); the even/odd left/right mapping remains an unverified
          hypothesis. Local draft lane edits apply to the selected channel only
          and are never written to any device.
        </p>
      </div>

      {state.status === "loading" && (
        <div className="card status-card" role="status" aria-live="polite">
          <span className="spinner" aria-hidden="true" />
          <div>
            <h2>Loading routing matrix H1–H10…</h2>
            <p className="muted">
              Reading ten Bank04 r33 records read-only from the in-memory
              simulator session. No hardware is accessed.
            </p>
          </div>
        </div>
      )}

      {state.status === "error" && (
        <ReadErrorPanel
          title="Routing matrix unavailable"
          error={state.error}
          onRetry={() => setReloadCounter((value) => value + 1)}
          retryLabel="Retry routing matrix read"
        />
      )}

      {state.status === "ready" && (
        <MixerContent
          entries={state.entries}
          channel={channel}
          onChannelChange={setChannel}
          labels={labels}
          draftEntry={drafts.entries[channel]}
          onSetDraft={(next, base) => drafts.setDraft(channel, next, base)}
          onUndo={() => drafts.undo(channel)}
          onReset={() => drafts.reset(channel)}
          rejectedMessage={rejectedMessage}
          onReject={(message) => setRejectedMessage(message)}
          onClearReject={() => setRejectedMessage(null)}
          onStage={(contribution) =>
            setContribution(channel, "routing", contribution)
          }
        />
      )}
    </section>
  );
}

function MixerContent({
  entries,
  channel,
  onChannelChange,
  labels,
  draftEntry,
  onSetDraft,
  onUndo,
  onReset,
  rejectedMessage,
  onReject,
  onClearReject,
  onStage,
}: {
  entries: Array<{ channel: string; data: ChannelReadResponse }>;
  channel: string;
  onChannelChange: (channel: string) => void;
  labels: ReturnType<typeof useChannelLabels>;
  draftEntry: { current: RoutingDraft; history: RoutingDraft[] } | undefined;
  onSetDraft: (next: RoutingDraft, base: RoutingDraft) => void;
  onUndo: () => void;
  onReset: () => void;
  rejectedMessage: string | null;
  onReject: (message: string) => void;
  onClearReject: () => void;
  onStage: (contribution: StageContribution) => void;
}) {
  const selectedEntry =
    entries.find((entry) => entry.channel === channel) ?? entries[0];
  const baseLanes = selectedEntry
    ? routingBaseLanes(selectedEntry.data.routing.lanes)
    : [];
  const baseDraft: RoutingDraft = { lanes: baseLanes };
  const draft = selectedEntry ? (draftEntry?.current ?? baseDraft) : baseDraft;
  const dirty =
    selectedEntry !== undefined &&
    draftEntry !== undefined &&
    !lanesEqual(draft.lanes, baseLanes);
  const stageContribution = useMemo(
    () =>
      selectedEntry
        ? buildRoutingContribution(selectedEntry.data, draft, dirty)
        : null,
    [dirty, draft, selectedEntry],
  );
  useEffect(() => {
    if (stageContribution) {
      onStage(stageContribution);
    }
  }, [onStage, stageContribution]);
  if (!selectedEntry) {
    return (
      <div className="card" role="status">
        <h2>No channel reads returned</h2>
        <p className="muted">The routing matrix has no channel records.</p>
      </div>
    );
  }
  const data = selectedEntry.data;
  const canUndo = draftEntry !== undefined && draftEntry.history.length > 0;

  const validation = validateRoutingDraft(baseLanes, draft);
  const currentUnsupported = validation.errors.filter((error) =>
    error.includes("outside conservative verified values"),
  );
  const liveErrors = dirty || currentUnsupported.length > 0 ? validation.errors : [];
  const valid = validation.errors.length === 0;

  const updateLane = (laneIndex: number, raw: number) => {
    const check = validateRoutingLaneRaw(raw);
    if (!check.ok) {
      onReject(check.error);
      return;
    }
    onClearReject();
    const nextLanes = baseLanes.map((value, index) =>
      index === laneIndex ? check.value : draft.lanes[index] ?? value,
    );
    onSetDraft({ lanes: nextLanes }, baseDraft);
  };

  const firstLanes = entries[0]?.data.routing.lanes ?? [];
  const sideByLane = new Map<number, string>();
  for (const lane of firstLanes) {
    sideByLane.set(lane.lane, lane.sideHypothesis);
  }

  return (
    <div className="stack">
      <SimulationBanner
        simulated={data.simulated}
        transport={data.transport}
        readOnly={data.readOnly}
        verification={data.verification}
      />

      <LocalDraftBanner
        dirty={dirty}
        valid={valid}
        errors={liveErrors}
        canUndo={canUndo}
        onUndo={onUndo}
        onReset={onReset}
        extraNotes={[
          "Only the selected channel's r33 lanes are editable. Other channels are never changed implicitly and always show their read-only current lanes.",
          "Allowed lane values are strictly conservative verified values {0x00, 0x64}; unsupported values are rejected, never clamped.",
        ]}
      />

      <section className="card" aria-labelledby="mixer-matrix-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              Current read-only r33 values · H1–H10 · lanes 0..7
            </p>
            <h2 id="mixer-matrix-heading">Routing matrix (current)</h2>
          </div>
          <span className="badge badge-readonly">Read-only current</span>
        </div>
        <p className="muted small">
          Verified conservative lane modes: 0x00 = Off, 0x64 = On (100% weight
          candidate). Any other byte is unsupported/unverified and displayed raw,
          never treated as a valid control value.
        </p>
        <p className="table-scroll-hint" aria-hidden="true">
          Scroll sideways to see all lanes; the Output column stays pinned.
        </p>
        <div className="table-scroll" role="region" aria-label="Routing matrix table" tabIndex={0}>
          <table className="data-table routing-matrix-table">
            <caption>
              Routing r33 lane bytes per output H1–H10 (current read-only values)
            </caption>
            <thead>
              <tr>
                <th scope="col">Output</th>
                {Array.from({ length: 8 }, (_, lane) => (
                  <th key={lane} scope="col">
                    Lane {lane}
                    <span className="table-subhead">
                      {sideByLane.get(lane) ?? (lane % 2 === 0 ? "left-hypothesis" : "right-hypothesis")}
                    </span>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {entries.map((entry) => (
                <tr
                  key={entry.channel}
                  className={
                    entry.channel === channel
                      ? "routing-matrix-row routing-matrix-row--selected"
                      : "routing-matrix-row"
                  }
                >
                  <th scope="row">
                    {entry.channel}
                    {entry.data.routing.runtimeVerifiedScope && (
                      <span className="tag table-tag">runtime scope</span>
                    )}
                  </th>
                  {Array.from({ length: 8 }, (_, laneIndex) => {
                    const lane = entry.data.routing.lanes.find(
                      (item) => item.lane === laneIndex,
                    );
                    if (!lane) {
                      return (
                        <td key={laneIndex} className="routing-cell routing-cell--missing">
                          missing
                        </td>
                      );
                    }
                    const stateLabel =
                      lane.raw === ROUTING_LANE_OFF
                        ? "off"
                        : lane.raw === ROUTING_LANE_ON
                          ? "on"
                          : "unsupported";
                    return (
                      <td
                        key={laneIndex}
                        className={
                          lane.inConservativeVerifiedValues
                            ? lane.raw === ROUTING_LANE_ON
                              ? "routing-cell routing-cell--on"
                              : "routing-cell routing-cell--off"
                            : "routing-cell routing-cell--outside"
                        }
                      >
                        <span className="value-mono">{lane.rawHex}</span>
                        <span className="routing-cell-state">{stateLabel}</span>
                        {!lane.inConservativeVerifiedValues && (
                          <span className="tag routing-cell-tag">UNVERIFIED</span>
                        )}
                      </td>
                    );
                  })}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p className="muted small">
          Hypothesis (preserved from backend): {data.routing.hypothesis}
        </p>
        <ul className="bullet-list routing-scope-list">
          {entries.map((entry) => {
            const outside = entry.data.routing.outsideVerifiedValues;
            return (
              <li key={entry.channel}>
                <strong>{entry.channel}</strong> r33{" "}
                <span className="value-mono">{entry.data.routing.rawHex}</span> ·{" "}
                {entry.data.routing.runtimeVerifiedScope
                  ? "inside runtime-verified scope (H8 block 7)"
                  : "outside runtime-verified scope (H8 block 7 only)"}
                {outside.length > 0
                  ? ` · outside verified values: ${outside
                      .map((item) => `lane ${item.lane}=${item.rawHex}`)
                      .join(", ")} (UNKNOWN/unsupported)`
                  : " · all lanes in {0x00, 0x64}"}
              </li>
            );
          })}
        </ul>
      </section>

      <section className="card" aria-labelledby="mixer-editor-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              studio_read_channel r33 · local draft edit (selected channel only)
            </p>
            <h2 id="mixer-editor-heading">Selected channel routing draft</h2>
          </div>
          <span className="badge badge-readonly">Local only</span>
        </div>

        <div className="channel-form">
          <ChannelSelector
            channel={channel}
            onChange={onChannelChange}
            labels={labels}
            id="mixer-channel-select"
          />
        </div>
        <ChannelLocalLabel channel={channel} labels={labels} />

        <dl className="kv-list kv-list--compact">
          <dt>Channel</dt>
          <dd>
            {selectedEntry.channel} · block {data.blockIndex} · r33 at offset{" "}
            {data.routing.offset}
          </dd>
          <dt>Current r33 record</dt>
          <dd>
            <span className="value-mono">{data.routing.rawHex}</span>{" "}
            <EvidenceChip
              field="routing lanes"
              value={
                data.routing.lanes[0]?.evidenceClass ?? "UNKNOWN"
              }
            />{" "}
            <EvidenceChip
              field="lane semantics"
              value={data.routing.lanes[0]?.semanticsEvidenceClass ?? "INFERRED"}
            />
          </dd>
          <dt>Verified scope</dt>
          <dd>
            {data.routing.runtimeVerifiedScope
              ? "Inside runtime-verified routing scope (H8 block 7)."
              : "Outside runtime-verified routing scope (runtime evidence is H8 block 7 only)."}
          </dd>
          <dt>Lane hypothesis</dt>
          <dd>{data.routing.hypothesis}</dd>
        </dl>

        {currentUnsupported.length > 0 && (
          <div className="alert-panel" role="alert">
            <p>
              <strong>
                Current read-only r33 contains unsupported lane value(s).
              </strong>
            </p>
            <ul className="bullet-list">
              {currentUnsupported.map((error) => (
                <li key={error}>{error}</li>
              ))}
            </ul>
            <p>
              Unsupported values cannot be kept in a valid local draft; choose
              0x00 (Off) or 0x64 (On) explicitly. Nothing is clamped.
            </p>
          </div>
        )}

        {rejectedMessage && (
          <div className="alert-panel" role="alert">
            <p>
              <strong>Lane edit rejected:</strong> {rejectedMessage}
            </p>
          </div>
        )}

        <div className="lane-editor-grid" role="group" aria-label="Routing lane draft controls">
          {Array.from({ length: 8 }, (_, laneIndex) => {
            const baseRaw = baseLanes[laneIndex];
            const draftRaw = draft.lanes[laneIndex] ?? baseRaw;
            const selectId = `mixer-lane-${channel}-${laneIndex}`;
            const unsupportedBase =
              Number.isInteger(baseRaw) &&
              baseRaw !== ROUTING_LANE_OFF &&
              baseRaw !== ROUTING_LANE_ON;
            const unsupportedDraft =
              Number.isInteger(draftRaw) &&
              draftRaw !== ROUTING_LANE_OFF &&
              draftRaw !== ROUTING_LANE_ON;
            const unsupportedValue = unsupportedDraft
              ? draftRaw
              : unsupportedBase
                ? baseRaw
                : null;
            return (
              <div className="lane-editor-cell" key={laneIndex}>
                <label className="field-label" htmlFor={selectId}>
                  Lane {laneIndex} ({sideByLane.get(laneIndex) ?? "side hypothesis"})
                  <select
                    id={selectId}
                    className="select"
                    value={String(draftRaw)}
                    onChange={(event) =>
                      updateLane(laneIndex, Number(event.target.value))
                    }
                  >
                    <option value={String(ROUTING_LANE_OFF)}>0x00 · Off</option>
                    <option value={String(ROUTING_LANE_ON)}>
                      0x64 · On (100% candidate)
                    </option>
                    {unsupportedValue !== null && (
                      <option value={String(unsupportedValue)}>
                        {hexByte(unsupportedValue)} · unsupported / unverified
                      </option>
                    )}
                  </select>
                </label>
                <p className="muted small">
                  Current: {Number.isInteger(baseRaw) ? hexByte(baseRaw) : "missing"} ·{" "}
                  {unsupportedBase
                    ? "not a verified lane value"
                    : baseRaw === ROUTING_LANE_ON
                      ? "on (verified value)"
                      : "off (verified value)"}
                </p>
                <p className="muted small">
                  Proposed:{" "}
                  {Number.isInteger(draftRaw)
                    ? routingLaneLabel(draftRaw)
                    : "missing"}
                </p>
              </div>
            );
          })}
        </div>

        <div className="diff-panel" aria-label="Current vs proposed routing diff">
          <h3>Current vs proposed (selected channel {selectedEntry.channel})</h3>
          {validation.changedLanes.length === 0 ? (
            <p className="muted small">
              No lane changes; proposed equals current read-only values.
            </p>
          ) : (
            <ul className="bullet-list">
              {validation.changedLanes.map((change) => (
                <li key={change.lane}>
                  Lane {change.lane}: current {hexByte(change.from)} → proposed{" "}
                  {hexByte(change.to)}
                </li>
              ))}
            </ul>
          )}
          <dl className="kv-list kv-list--compact">
            <dt>Current r33 hex</dt>
            <dd className="value-mono">{data.routing.rawHex}</dd>
            <dt>Proposed r33 hex (local)</dt>
            <dd className="value-mono">
              {validation.proposedRawHex ??
                "unavailable while draft contains unsupported values"}
            </dd>
            <dt>Isolation</dt>
            <dd>
              Draft covers only {selectedEntry.channel} r33. Other channels H1–H10
              keep their current read-only lane values; no implicit change is made.
            </dd>
          </dl>
        </div>
      </section>

      <details className="disclosure">
        <summary>Backend unsupported, limitations &amp; evidence notes</summary>
        <h3>Unsupported / read-only</h3>
        <ul className="bullet-list">
          {data.unsupported.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
        <h3>Limitations</h3>
        <ul className="bullet-list">
          {data.limitations.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
      </details>

      <EvidenceLegend />
    </div>
  );
}
