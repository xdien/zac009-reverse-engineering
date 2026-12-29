import { useCallback, useEffect, useState } from "react";
import {
  normalizeStudioError,
  type LoadState,
  type StudioClient,
} from "../api/client";
import type {
  ChannelSummaryDto,
  OverviewResponse,
  StudioError,
} from "../api/types";
import {
  CHANNEL_LABEL_MAX_LENGTH,
  loadChannelLabels,
  saveChannelLabels,
  type ChannelLabelMap,
  type LocalChannelLabel,
} from "../channelLabels";

const EXPECTED_CHANNELS = ["H1", "H2", "H3", "H4", "H5", "H6", "H7", "H8", "H9", "H10"];
const EMPTY_LABEL: LocalChannelLabel = { name: "", role: "" };

interface OverviewScreenProps {
  client: StudioClient;
}

export function OverviewScreen({ client }: OverviewScreenProps) {
  const [state, setState] = useState<LoadState<OverviewResponse>>({
    status: "loading",
  });
  const [labels, setLabels] = useState<ChannelLabelMap>(() =>
    loadChannelLabels(),
  );

  const loadOverview = useCallback(() => {
    setState({ status: "loading" });
    void client.overview().then(
      (data) => setState({ status: "ready", data }),
      (error: unknown) =>
        setState({ status: "error", error: normalizeStudioError(error) }),
    );
  }, [client]);

  useEffect(() => {
    loadOverview();
  }, [loadOverview]);

  const updateLabel = (
    channel: string,
    field: keyof LocalChannelLabel,
    value: string,
  ) => {
    const current = labels[channel] ?? EMPTY_LABEL;
    const next: ChannelLabelMap = {
      ...labels,
      [channel]: { ...current, [field]: value },
    };
    setLabels(next);
    saveChannelLabels(next);
  };

  return (
    <section className="page" aria-labelledby="overview-heading">
      <div className="page-header">
        <p className="eyebrow">Read-only summary · G0/G1/G2 · H1–H10</p>
        <h1 id="overview-heading">Overview</h1>
        <p className="lede">
          Concise read-only summary of simulator globals and all ten outputs decoded
          from tracked export-01 fixtures. Every value is labeled with its evidence
          class; nothing here is a live measurement, a hardware readback or a
          write path. Explicit simulator-only apply/restore live on the Presets
          screen.
        </p>
      </div>

      {state.status === "loading" && (
        <div className="card status-card" role="status" aria-live="polite">
          <span className="spinner" aria-hidden="true" />
          <div>
            <h2>Loading read-only overview…</h2>
            <p className="muted">
              Reading G0/G1/G2 and H1–H10 summaries from the in-memory simulator
              session. No hardware is accessed.
            </p>
          </div>
        </div>
      )}

      {state.status === "error" && (
        <OverviewErrorPanel error={state.error} onRetry={loadOverview} />
      )}

      {state.status === "ready" && (
        <OverviewContent
          data={state.data}
          labels={labels}
          onLabelChange={updateLabel}
          onRefresh={loadOverview}
        />
      )}
    </section>
  );
}

function OverviewErrorPanel({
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
          <h2>Overview unavailable</h2>
        </div>
        <span className="badge badge-danger">No summary</span>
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
        No hardware fallback exists. The overview stays read-only and will not open a
        USB/HID device when fixture or session loading fails.
      </p>
      <div className="actions">
        <button type="button" className="button button--primary" onClick={onRetry}>
          Retry overview
        </button>
      </div>
    </div>
  );
}

function EvidenceChip({ field, value }: { field?: string; value: string }) {
  return (
    <span className="evidence-chip" data-class={value}>
      {field ? `${field}: ${value}` : value}
    </span>
  );
}

function OverviewContent({
  data,
  labels,
  onLabelChange,
  onRefresh,
}: {
  data: OverviewResponse;
  labels: ChannelLabelMap;
  onLabelChange: (
    channel: string,
    field: keyof LocalChannelLabel,
    value: string,
  ) => void;
  onRefresh: () => void;
}) {
  const partial = data.channels.length > 0 && data.channels.length < 10;
  const missingChannels = EXPECTED_CHANNELS.filter(
    (channel) => !data.channels.some((item) => item.channel === channel),
  );

  return (
    <div className="stack">
      <section className="sim-banner" aria-label="Simulation status">
        <div className="tag-row">
          <span className="badge badge-sim">Simulated device</span>
          <span className="badge badge-readonly">Read-only</span>
          <span className="badge badge-neutral">Offline Demo</span>
          <span className="badge badge-neutral">
            Transport: {data.transport}
          </span>
        </div>
        <p>
          <strong>Offline Demo / Simulator.</strong> Overview values are decoded from
          tracked fixture bytes and simulator session defaults. They are not a live
          device capture and no hardware, HID, USB, UART or network path was opened.
        </p>
      </section>

      <section className="card" aria-labelledby="overview-status-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              contract v{data.contractVersion} · app v{data.appVersion} ·{" "}
              {data.fixtureSource}
            </p>
            <h2 id="overview-status-heading">Overview status</h2>
          </div>
          <button type="button" className="button button--primary" onClick={onRefresh}>
            Refresh overview
          </button>
        </div>
        <dl className="kv-list kv-list--compact">
          <dt>Simulated</dt>
          <dd>{String(data.simulated)} · no hardware path</dd>
          <dt>Transport</dt>
          <dd className="value-mono">{data.transport}</dd>
          <dt>Read-only</dt>
          <dd>{String(data.readOnly)} · no writes from this read-only source</dd>
          <dt>Device / preset mode</dt>
          <dd>
            <span className="flag-unknown">unknown</span>{" "}
            <code>deviceMode: null</code>{" "}
            <span className="muted">({data.deviceModeStatus})</span>
          </dd>
          <dt>Fixture mode note</dt>
          <dd>{data.fixtureModeNote}</dd>
          <dt>Limiter</dt>
          <dd>
            <span className="badge badge-neutral">
              {data.limiterSupported ? "Supported" : "Unsupported"}
            </span>{" "}
            <span className="muted">LIMITER_SUPPORTED=false · r34..r36 read-only UNKNOWN</span>
          </dd>
        </dl>
        <div className="verification-block">
          <h3>Evidence &amp; proof flags</h3>
          <p className="muted small">
            Modeled/unverified values are labeled explicitly. Evidence classes describe
            prior documented verification scope, not a measurement taken by this app.
            ACK, RAM readback, DSP audio effect and EEPROM persistence remain distinct
            states.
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

      <GlobalsCard data={data} />

      <section className="overview-channels" aria-labelledby="channels-heading">
        <div className="section-head">
          <div>
            <p className="card-kicker">
              studio_overview · {data.channels.length} of 10 channels returned
            </p>
            <h2 id="channels-heading">Channel summary H1–H10</h2>
          </div>
          <span className="badge badge-readonly">Read-only</span>
        </div>
        <div className="callout-note">
          <p>
            <strong>Evidence legend:</strong> VERIFIED_RUNTIME is a prior documented
            bench scope (for example H8 gain/enable or H3 polarity/time alignment), not
            a live measurement from this simulator; VERIFIED_STATIC is firmware/peer
            evidence; INFERRED means modeled/inferred encoding; UNKNOWN means raw bytes
            only. Full per-band PEQ data is not duplicated here — use the Diagnostics
            read-only channel inspector for raw records.
          </p>
        </div>
        <div className="callout-note">
          <p>
            <strong>Local labels are UI metadata only.</strong> Channel names and roles
            are stored in this browser profile (localStorage), are not device data, are
            never read from the device and are never written to the device or sent as a
            backend command.
          </p>
        </div>

        {data.channels.length === 0 && (
          <div className="card" role="status" aria-live="polite">
            <div className="card-header">
              <div>
                <p className="card-kicker">No channel summaries returned</p>
                <h3>Empty overview</h3>
              </div>
              <span className="badge badge-neutral">0 / 10</span>
            </div>
            <p className="muted">
              The overview response contained no channel summaries. Refresh to retry;
              no values are invented.
            </p>
          </div>
        )}

        {partial && (
          <div className="alert-panel alert-panel--warn" role="status" aria-live="polite">
            <p>
              <strong>Partial overview:</strong> only {data.channels.length} of 10
              channel summaries were returned.
              {missingChannels.length > 0
                ? ` Missing: ${missingChannels.join(", ")}.`
                : ""}
            </p>
          </div>
        )}

        <div className="channel-grid">
          {data.channels.map((channel) => (
            <ChannelCard
              key={channel.channel}
              channel={channel}
              label={labels[channel.channel] ?? EMPTY_LABEL}
              onLabelChange={onLabelChange}
            />
          ))}
        </div>
      </section>

      <div className="grid-2">
        <section className="card" aria-labelledby="overview-unsupported-heading">
          <div className="card-header">
            <div>
              <p className="card-kicker">Explicitly out of scope</p>
              <h2 id="overview-unsupported-heading">Unsupported &amp; read-only</h2>
            </div>
          </div>
          <ul className="bullet-list">
            {data.unsupported.map((item) => (
              <li key={item}>{item}</li>
            ))}
          </ul>
        </section>

        <section className="card" aria-labelledby="overview-limits-heading">
          <div className="card-header">
            <div>
              <p className="card-kicker">Backend-reported scope</p>
              <h2 id="overview-limits-heading">Warnings &amp; limitations</h2>
            </div>
          </div>
          <h3>Warnings</h3>
          <ul className="bullet-list">
            {data.warnings.map((warning) => (
              <li key={warning}>{warning}</li>
            ))}
          </ul>
          <h3>Limitations</h3>
          <ul className="bullet-list">
            {data.limitations.map((limitation) => (
              <li key={limitation}>{limitation}</li>
            ))}
          </ul>
        </section>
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

function GlobalsCard({ data }: { data: OverviewResponse }) {
  const { globals } = data;
  return (
    <section className="card" aria-labelledby="overview-globals-heading">
      <div className="card-header">
        <div>
          <p className="card-kicker">
            G0 / G1 / G2 · source {globals.source}
          </p>
          <h2 id="overview-globals-heading">Global state summary</h2>
        </div>
        <span className="badge badge-neutral">Not a device capture</span>
      </div>
      <p className="muted">{globals.note}</p>
      <div className="globals-grid">
        <div className="global-block">
          <h3>
            G0 <span className="value-mono">{globals.g0.rawHex}</span>
          </h3>
          <dl className="kv-list kv-list--compact">
            <dt>Mode/source byte</dt>
            <dd>
              <span className="value-mono">{globals.g0.mode.rawHex}</span>{" "}
              <span className="flag-unknown">{globals.g0.mode.label}</span>{" "}
              <EvidenceChip
                field="G0[0]"
                value={globals.g0.mode.evidenceClass}
              />
              <span className="muted small"> — no source name is invented.</span>
            </dd>
            <dt>Flags byte</dt>
            <dd>
              <span className="value-mono">{globals.g0.flags.rawHex}</span> · boot/ready
              bit0 {String(globals.g0.flags.bootReadyBit0)} · peer status bit1{" "}
              {String(globals.g0.flags.peerStatusBit1)}{" "}
              <EvidenceChip
                field="G0[2]"
                value={globals.g0.flags.evidenceClass}
              />
            </dd>
            <dt>Unknown bytes</dt>
            <dd>
              <span className="value-mono">{globals.g0.unknownBytesHex}</span>{" "}
              <EvidenceChip value="UNKNOWN" />
            </dd>
          </dl>
        </div>
        <div className="global-block">
          <h3>
            G1 <span className="value-mono">{globals.g1.rawHex}</span>
          </h3>
          <dl className="kv-list kv-list--compact">
            <dt>Master volume</dt>
            <dd>
              <span className="value-mono">{globals.g1.level.rawHex}</span> (raw{" "}
              {globals.g1.level.raw}) · panel {globals.g1.level.panelLevel} · approx{" "}
              {globals.g1.level.gainDbApproximation} dB ·{" "}
              {globals.g1.level.inRuntimeVerifiedWindow
                ? "inside verified window 48..=66"
                : "outside verified window 48..=66"}{" "}
              <EvidenceChip
                field="master_volume"
                value={globals.g1.level.evidenceClass}
              />
            </dd>
            <dt>Gate byte</dt>
            <dd>
              <span className="value-mono">{globals.g1.gate.rawHex}</span> ·{" "}
              {globals.g1.gate.open ? "open (nonzero)" : "closed (zero)"}{" "}
              <EvidenceChip field="G1[6]" value={globals.g1.gate.evidenceClass} />
            </dd>
            <dt>Unknown bytes</dt>
            <dd>
              <span className="value-mono">{globals.g1.unknownBytesHex}</span>{" "}
              <EvidenceChip value="UNKNOWN" />
            </dd>
          </dl>
        </div>
        <div className="global-block">
          <h3>
            G2 <span className="value-mono">{globals.g2.rawHex}</span>
          </h3>
          <p className="muted small">{globals.g2.note}</p>
          <div className="tag-row chip-row">
            <EvidenceChip field="G2" value={globals.g2.evidenceClass} />
          </div>
        </div>
      </div>
      <dl className="kv-list kv-list--compact overview-globals-raw">
        <dt>Combined raw hex</dt>
        <dd className="value-mono">{globals.rawHex}</dd>
        <dt>SHA-256</dt>
        <dd className="value-mono">{globals.sha256}</dd>
        <dt>Size</dt>
        <dd>{globals.size} bytes</dd>
      </dl>
    </section>
  );
}

function formatGain(value: number): string {
  return Number.isInteger(value) ? `${value}.0` : String(value);
}

function ChannelCard({
  channel,
  label,
  onLabelChange,
}: {
  channel: ChannelSummaryDto;
  label: LocalChannelLabel;
  onLabelChange: (
    channel: string,
    field: keyof LocalChannelLabel,
    value: string,
  ) => void;
}) {
  // Default wide viewports keep the full listing; narrow (≤860px) starts
  // collapsed so mobile users get status + summary first, one tap to detail.
  const [expanded, setExpanded] = useState(
    () => typeof window === "undefined" || window.innerWidth >= 861,
  );
  const headingId = `channel-${channel.channel}-heading`;
  const bodyId = `channel-${channel.channel}-body`;
  const toggleId = `channel-${channel.channel}-toggle`;
  const nameInputId = `channel-${channel.channel}-local-name`;
  const roleInputId = `channel-${channel.channel}-role`;
  const displayName = label.name.trim();
  const displayRole = label.role.trim();
  const enableLabel =
    channel.output.enable.enabled === null
      ? "enable unknown"
      : channel.output.enable.enabled
        ? "enabled"
        : "muted";
  const outsideText =
    channel.routing.outsideVerifiedValues.length === 0
      ? "none"
      : channel.routing.outsideVerifiedValues
          .map((lane) => `lane ${lane.lane}=${lane.rawHex}`)
          .join(", ");

  return (
    <article className="card channel-card" aria-labelledby={headingId}>
      <div className="card-header channel-card-header">
        <div>
          <p className="card-kicker">
            Block {channel.blockIndex} · r31 output · r32 crossover · r33 routing
          </p>
          <h3 id={headingId}>{channel.channel}</h3>
        </div>
        <button
          id={toggleId}
          type="button"
          className="button channel-disclosure-toggle"
          aria-expanded={expanded}
          aria-controls={bodyId}
          onClick={() => setExpanded((value) => !value)}
        >
          {expanded ? `Hide ${channel.channel} detail` : `Show ${channel.channel} detail`}
        </button>
        <div className="tag-row">
          <span
            className={
              channel.output.enable.enabled
                ? "badge badge-readonly"
                : "badge badge-neutral"
            }
          >
            {enableLabel}
          </span>
          <span className="badge badge-sim">Simulated</span>
          <span className="badge badge-readonly">Read-only</span>
        </div>
      </div>

      <div id={bodyId} aria-labelledby={toggleId} hidden={!expanded}>
      {(displayName || displayRole) && (
        <p className="local-label-display">
          Local label: {displayName || "unnamed"}
          {displayRole ? ` · ${displayRole}` : ""}{" "}
          <span className="tag">not device data</span>
        </p>
      )}

      <div className="local-label-panel">
        <div className="local-label-panel-head">
          <h4>Local label &amp; role</h4>
          <span className="tag">Local UI metadata</span>
        </div>
        <p className="muted small">
          Stored in this browser profile only. Not device data and never written to the
          device.
        </p>
        <div className="local-field-grid">
          <label className="field-label" htmlFor={nameInputId}>
            Local label for {channel.channel}
            <input
              id={nameInputId}
              className="text-input"
              type="text"
              maxLength={CHANNEL_LABEL_MAX_LENGTH}
              placeholder="e.g. Front Left"
              value={label.name}
              onChange={(event) =>
                onLabelChange(channel.channel, "name", event.target.value)
              }
            />
          </label>
          <label className="field-label" htmlFor={roleInputId}>
            Role for {channel.channel}
            <input
              id={roleInputId}
              className="text-input"
              type="text"
              maxLength={CHANNEL_LABEL_MAX_LENGTH}
              placeholder="e.g. Subwoofer"
              value={label.role}
              onChange={(event) =>
                onLabelChange(channel.channel, "role", event.target.value)
              }
            />
          </label>
        </div>
      </div>

      <dl className="kv-list kv-list--compact channel-summary-list">
        <dt>Output r31</dt>
        <dd>
          <span className="value-mono">{channel.output.rawHex}</span> ·{" "}
          {enableLabel} (raw {channel.output.enable.rawHex}
          {channel.output.enable.enabled === null
            ? ""
            : channel.output.enable.enabled
              ? " → enabled"
              : " → muted"}
          )
          <div className="tag-row chip-row">
            <EvidenceChip
              field="enable"
              value={channel.output.enable.evidenceClass}
            />
            <EvidenceChip
              field="polarity"
              value={channel.output.polarity.evidenceClass}
            />
            <EvidenceChip field="gain" value={channel.output.gain.evidenceClass} />
          </div>
        </dd>

        <dt>Polarity</dt>
        <dd>
          {channel.output.polarity.label} (raw {channel.output.polarity.rawHex}
          {channel.output.polarity.inverted === null
            ? ""
            : channel.output.polarity.inverted
              ? " → inverted"
              : " → normal"}
          )
        </dd>

        <dt>Gain</dt>
        <dd>
          {formatGain(channel.output.gain.gainDb)} dB (raw{" "}
          {channel.output.gain.raw}, window {channel.output.gain.verifiedWindowMin}
          ..={channel.output.gain.verifiedWindowMax}
          {channel.output.gain.inVerifiedWindow
            ? ", in verified window"
            : ", outside verified window"}
          )
        </dd>

        <dt>Time alignment</dt>
        <dd>
          raw {channel.output.time.raw} · {channel.output.time.inferredDelayMs} ms
          modeled (48 kHz inferred, not measured) · DCP680 hypothesis{" "}
          {channel.output.time.dcp680Display}
          <div className="tag-row chip-row">
            <EvidenceChip
              field="time"
              value={channel.output.time.functionalEvidenceClass}
            />
            <EvidenceChip
              field="time encoding"
              value={channel.output.time.encodingEvidenceClass}
            />
            <EvidenceChip
              field="DCP680"
              value={channel.output.time.dcp680EvidenceClass}
            />
            <EvidenceChip
              field="max delay"
              value={channel.output.time.maxDelayEvidenceClass}
            />
            <EvidenceChip
              field="persistence"
              value={channel.output.time.persistenceEvidenceClass}
            />
          </div>
          <p className="muted small">
            {channel.output.time.runtimeVerifiedValue
              ? "Raw value is in the documented tested set."
              : "Raw value is outside the documented tested set (0/5/10/20)."}{" "}
            Tested raw values: {channel.output.time.testedSafeRawValues.join(", ")}.
          </p>
        </dd>

        <dt>PEQ r00..r30</dt>
        <dd>
          {channel.peq.slotCount} slots · {channel.peq.decodedBandCount} decoded ·{" "}
          {channel.peq.nonFlatGainBandCount} non-flat gain bands · gain range{" "}
          {formatGain(channel.peq.minGainDb)}..{formatGain(channel.peq.maxGainDb)} dB
          <div className="tag-row chip-row">
            <EvidenceChip
              field="PEQ functional"
              value={channel.peq.functionalEvidenceClass}
            />
            <EvidenceChip
              field="PEQ encoding"
              value={channel.peq.encodingEvidenceClass}
            />
            <EvidenceChip field="PEQ pad" value={channel.peq.padEvidenceClass} />
          </div>
          <p className="muted small">
            Runtime-verified scope bands in this channel:{" "}
            {channel.peq.runtimeVerifiedScopeBandCount} (only{" "}
            {channel.peq.verifiedScope.channel} block {channel.peq.verifiedScope.block}{" "}
            r{channel.peq.verifiedScope.record} is in scope). {channel.peq.note}
          </p>
        </dd>

        <dt>Crossover r32</dt>
        <dd>
          HPF {channel.crossover.hpf.freqHz} Hz (raw {channel.crossover.hpf.freqRaw}
          {channel.crossover.hpf.freqRuntimeVerifiedValue
            ? ", runtime-tested value"
            : ", not in tested values"}
          ) · LPF {channel.crossover.lpf.freqHz} Hz (raw{" "}
          {channel.crossover.lpf.freqRaw}
          {channel.crossover.lpf.freqRuntimeVerifiedValue
            ? ", runtime-tested value"
            : ", not in tested values"}
          )
          <div className="tag-row chip-row">
            <EvidenceChip
              field="HPF freq"
              value={channel.crossover.hpf.freqEvidenceClass}
            />
            <EvidenceChip
              field="HPF type"
              value={channel.crossover.hpf.typeEvidenceClass}
            />
            <EvidenceChip
              field="HPF slope"
              value={channel.crossover.hpf.slopeEvidenceClass}
            />
            <EvidenceChip
              field="LPF freq"
              value={channel.crossover.lpf.freqEvidenceClass}
            />
            <EvidenceChip
              field="LPF type"
              value={channel.crossover.lpf.typeEvidenceClass}
            />
            <EvidenceChip
              field="LPF slope"
              value={channel.crossover.lpf.slopeEvidenceClass}
            />
          </div>
          <p className="muted small">
            Code bytes: HPF type {channel.crossover.hpf.typeRawHex}, HPF slope{" "}
            {channel.crossover.hpf.slopeRawHex}, LPF type{" "}
            {channel.crossover.lpf.typeRawHex}, LPF slope{" "}
            {channel.crossover.lpf.slopeRawHex}. Toggles{" "}
            {channel.crossover.togglesSupported ? "supported" : "unsupported"}; type
            and slope bytes are UNKNOWN/INFERRED, not writable controls.
          </p>
        </dd>

        <dt>Routing r33</dt>
        <dd>
          Active lanes [{channel.routing.activeLanes.join(", ") || "none"}] · off lanes
          [{channel.routing.offLanes.join(", ") || "none"}] · outside verified [
          {outsideText}]
          <div className="tag-row chip-row">
            <EvidenceChip
              field="routing lanes"
              value={channel.routing.laneEvidenceClass}
            />
            <EvidenceChip
              field="lane semantics"
              value={channel.routing.laneSemanticsEvidenceClass}
            />
          </div>
          <p className="muted small">
            {channel.routing.runtimeVerifiedScope
              ? "Runtime-verified routing scope (H8 block 7)."
              : "Outside the runtime-verified routing scope."}{" "}
            {channel.routing.hypothesis}
          </p>
        </dd>

        <dt>Unknown bytes</dt>
        <dd>
          r31 bytes 6..7: <span className="value-mono">{channel.output.unknownBytes.hex}</span>{" "}
          (eq_on {channel.output.unknownBytes.eqOnHex}, eq_preset{" "}
          {channel.output.unknownBytes.eqPresetHex}) — preserved raw, never EQ controls.
          <div className="tag-row chip-row">
            <EvidenceChip
              field="r31[6]"
              value={channel.output.unknownBytes.eqOnEvidenceClass}
            />
            <EvidenceChip
              field="r31[7]"
              value={channel.output.unknownBytes.eqPresetEvidenceClass}
            />
          </div>
        </dd>
      </dl>

      <div>
        <p className="channel-subhead">Unknown records r34..r36 (read-only)</p>
        <ul className="unknown-list" aria-label={`${channel.channel} unknown records`}>
          {channel.unknown.records.map((record) => (
            <li key={record.record}>
              <code>r{record.record}</code>
              <span className="value-mono">{record.rawHex}</span>
              <EvidenceChip value={record.evidenceClass} />
              <span className="muted small">read-only</span>
            </li>
          ))}
        </ul>
        <p className="muted small">
          {channel.unknown.note} Limiter supported:{" "}
          {channel.unknown.limiterSupported ? "true" : "false"}.
        </p>
      </div>

      <details className="disclosure">
        <summary>Provenance &amp; raw record hex</summary>
        <dl className="kv-list kv-list--compact">
          <dt>Block SHA-256</dt>
          <dd className="value-mono">{channel.blockSha256}</dd>
          <dt>r31 output hex</dt>
          <dd className="value-mono">{channel.output.rawHex}</dd>
          <dt>r32 crossover hex</dt>
          <dd className="value-mono">{channel.crossover.rawHex}</dd>
          <dt>r33 routing hex</dt>
          <dd className="value-mono">{channel.routing.rawHex}</dd>
        </dl>
      </details>
      </div>
    </article>
  );
}
