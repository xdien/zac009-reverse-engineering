import { useEffect, useMemo, useState, type ChangeEvent } from "react";
import type { StudioClient } from "../api/client";
import type { ChannelReadResponse } from "../api/types";
import {
  ChannelLocalLabel,
  ChannelSelector,
  EvidenceChip,
  EvidenceLegend,
  LoadingCard,
  LocalDraftBanner,
  ReadErrorPanel,
  SimulationBanner,
  useChannelLabels,
  useChannelRead,
} from "./EditorShared";
import { useStudioDrafts } from "../studioDraftStore";
import {
  buildCrossoverContribution,
  type StageContribution,
} from "../presetStaging";
import {
  CROSSOVER_PRESERVED_OFFSETS,
  initialCrossoverDraft,
  resolveCrossoverDraft,
  type CrossoverDraft,
} from "../crossover";
import { selectBytesHex } from "../byteHex";

export function CrossoverScreen({ client }: { client: StudioClient }) {
  const [channel, setChannel] = useState("H1");
  const labels = useChannelLabels();
  const { state, retry } = useChannelRead(client, channel);
  const { crossover: drafts, setContribution } = useStudioDrafts();

  return (
    <section className="page" aria-labelledby="crossover-heading">
      <div className="page-header">
        <p className="eyebrow">Read-only r32 decode · supported frequency fields only</p>
        <h1 id="crossover-heading">Crossover</h1>
        <p className="lede">
          Per-output HPF/LPF frequency words decoded from r32. Type and
          slope/filter-code bytes are UNKNOWN or INFERRED for ZAC-009 and remain
          visibly disabled; no predicted response curve is fabricated while the
          response model is undocumented. Local draft frequency edits are never
          written to any device.
        </p>
      </div>

      <section className="card" aria-labelledby="crossover-channel-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">studio_read_channel · r32 read-only source</p>
            <h2 id="crossover-channel-heading">Channel selection</h2>
          </div>
          <span className="badge badge-readonly">Read-only</span>
        </div>
        <div className="channel-form">
          <ChannelSelector
            channel={channel}
            onChange={setChannel}
            labels={labels}
            disabled={state.status === "loading"}
            id="crossover-channel-select"
          />
        </div>
        <ChannelLocalLabel channel={channel} labels={labels} />
      </section>

      {state.status === "loading" && <LoadingCard label="crossover r32" />}

      {state.status === "error" && (
        <ReadErrorPanel
          title="Crossover channel read unavailable"
          error={state.error}
          onRetry={retry}
          retryLabel="Retry crossover channel read"
        />
      )}

      {state.status === "ready" && (
        <CrossoverContent
          data={state.data}
          channel={channel}
          draftEntry={drafts.entries[channel]}
          onSetDraft={(next, base, edit) =>
            drafts.setDraft(channel, next, base, edit)
          }
          onUndo={() => drafts.undo(channel)}
          onReset={() => drafts.reset(channel)}
          onStage={(contribution) =>
            setContribution(channel, "crossover", contribution)
          }
        />
      )}
    </section>
  );
}

function CrossoverContent({
  data,
  channel,
  draftEntry,
  onSetDraft,
  onUndo,
  onReset,
  onStage,
}: {
  data: ChannelReadResponse;
  channel: string;
  draftEntry: { current: CrossoverDraft; history: CrossoverDraft[] } | undefined;
  onSetDraft: (
    next: CrossoverDraft,
    base: CrossoverDraft,
    edit?: { key: string; newSession?: boolean },
  ) => void;
  onUndo: () => void;
  onReset: () => void;
  onStage: (contribution: StageContribution) => void;
}) {
  const { crossover } = data;
  const baseDraft = initialCrossoverDraft(crossover);
  const currentDraft = draftEntry?.current ?? baseDraft;
  const dirty =
    draftEntry !== undefined &&
    (currentDraft.hpfHz !== baseDraft.hpfHz ||
      currentDraft.lpfHz !== baseDraft.lpfHz);
  const canUndo = draftEntry !== undefined && draftEntry.history.length > 0;
  const stageContribution = useMemo(
    () => buildCrossoverContribution(data, currentDraft, dirty),
    [currentDraft, data, dirty],
  );
  useEffect(() => {
    onStage(stageContribution);
  }, [onStage, stageContribution]);

  const resolution = resolveCrossoverDraft(crossover.rawHex, {
    hpfRaw: crossover.hpfFreq.raw,
    lpfRaw: crossover.lpfFreq.raw,
  }, currentDraft);
  const errors = [resolution.errors.hpfHz, resolution.errors.lpfHz].filter(
    (message): message is string => Boolean(message),
  );

  const updateField = (field: keyof CrossoverDraft, value: string) => {
    onSetDraft({ ...currentDraft, [field]: value }, baseDraft, {
      key: `crossover-${field}`,
      newSession: value.trim().length === 0,
    });
  };

  const preservedCurrent = selectBytesHex(
    crossover.rawHex,
    CROSSOVER_PRESERVED_OFFSETS,
  );
  const preservedProposed = resolution.proposedRawHex
    ? selectBytesHex(resolution.proposedRawHex, CROSSOVER_PRESERVED_OFFSETS)
    : null;

  const updateHpf = (event: ChangeEvent<HTMLInputElement>) =>
    updateField("hpfHz", event.target.value);
  const updateLpf = (event: ChangeEvent<HTMLInputElement>) =>
    updateField("lpfHz", event.target.value);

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
        valid={resolution.valid}
        errors={dirty ? errors : []}
        canUndo={canUndo}
        onUndo={onUndo}
        onReset={onReset}
        extraNotes={[
          "Only decoded HPF/LPF frequencies are editable. Type, slope/filter-code bytes 2, 3, 6 and 7 are UNKNOWN/INFERRED and preserved byte-for-byte.",
          "Frequency policy range is 1..=20000 Hz; out-of-range values are flagged and never clamped.",
        ]}
      />

      <section className="card" aria-labelledby="crossover-current-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              {data.channel} · block {data.blockIndex} · r32 at offset{" "}
              {crossover.offset}
            </p>
            <h2 id="crossover-current-heading">Crossover r32 current values</h2>
          </div>
          <span className="badge badge-neutral">Toggles unsupported</span>
        </div>
        <dl className="kv-list kv-list--compact">
          <dt>HPF frequency</dt>
          <dd>
            {crossover.hpfFreq.hz} Hz (raw {crossover.hpfFreq.raw}) ·{" "}
            {crossover.hpfFreq.runtimeVerifiedValue
              ? "runtime-tested value on this side"
              : "not in runtime-tested values (HPF 60/1000 Hz tested on H8 only)"}{" "}
            <EvidenceChip
              field="HPF freq"
              value={crossover.hpfFreq.evidenceClass}
            />
          </dd>
          <dt>LPF frequency</dt>
          <dd>
            {crossover.lpfFreq.hz} Hz (raw {crossover.lpfFreq.raw}) ·{" "}
            {crossover.lpfFreq.runtimeVerifiedValue
              ? "runtime-tested value on this side"
              : "not in runtime-tested values (LPF 100/16000 Hz tested on H8 only)"}{" "}
            <EvidenceChip
              field="LPF freq"
              value={crossover.lpfFreq.evidenceClass}
            />
          </dd>
          <dt>Record note</dt>
          <dd>{crossover.note}</dd>
          <dt>Raw r32 record</dt>
          <dd className="value-mono">{crossover.rawHex}</dd>
        </dl>
        <details className="disclosure">
          <summary>Technical: r32 byte layout &amp; evidence</summary>
          <dl className="kv-list kv-list--compact">
            <dt>Layout</dt>
            <dd>
              [u16 hpf_hz LE][u8 hpf_type][u8 hpf_slope][u16 lpf_hz LE][u8
              lpf_type][u8 lpf_slope] — DCP680 static layout hypothesis
            </dd>
            <dt>HPF type</dt>
            <dd>
              {crossover.hpfType.rawHex} · {crossover.hpfType.evidenceClass} ·
              DCP680 candidate {crossover.hpfType.dcp680CandidateLabel ?? "none"} ·{" "}
              {crossover.hpfType.note}
            </dd>
            <dt>HPF slope</dt>
            <dd>
              {crossover.hpfSlope.rawHex} · {crossover.hpfSlope.evidenceClass} ·
              DCP680 candidate {crossover.hpfSlope.dcp680CandidateLabel ?? "none"} ·{" "}
              {crossover.hpfSlope.note}
            </dd>
            <dt>LPF type</dt>
            <dd>
              {crossover.lpfType.rawHex} · {crossover.lpfType.evidenceClass} ·
              DCP680 candidate {crossover.lpfType.dcp680CandidateLabel ?? "none"} ·{" "}
              {crossover.lpfType.note}
            </dd>
            <dt>LPF slope</dt>
            <dd>
              {crossover.lpfSlope.rawHex} · {crossover.lpfSlope.evidenceClass} ·
              {crossover.lpfSlope.note}
            </dd>
          </dl>
        </details>
      </section>

      <section className="card" aria-labelledby="crossover-draft-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              Local draft · editable decoded frequencies · preserve unknown bytes
            </p>
            <h2 id="crossover-draft-heading">
              Frequency draft for {channel}
            </h2>
          </div>
          <span className="badge badge-readonly">Local only</span>
        </div>

        <div className="peq-field-grid">
          <div className="peq-field">
            <label className="field-label" htmlFor="crossover-hpf-input">
              HPF frequency (Hz)
              <input
                id="crossover-hpf-input"
                className="text-input"
                type="number"
                inputMode="numeric"
                step={1}
                value={currentDraft.hpfHz}
                aria-invalid={resolution.errors.hpfHz ? "true" : undefined}
                aria-describedby={
                  resolution.errors.hpfHz
                    ? "crossover-hpf-help crossover-hpf-error"
                    : "crossover-hpf-help"
                }
                onChange={updateHpf}
              />
            </label>
            <p id="crossover-hpf-help" className="muted small">
              Policy range 1..=20000 Hz (integer). Current {crossover.hpfFreq.hz}{" "}
              Hz; proposed{" "}
              {resolution.hpfRaw !== null ? `${resolution.hpfRaw} Hz` : "invalid"}.
              No clamp.
            </p>
            {resolution.errors.hpfHz && (
              <p id="crossover-hpf-error" className="field-error">
                {resolution.errors.hpfHz}
              </p>
            )}
          </div>

          <div className="peq-field">
            <label className="field-label" htmlFor="crossover-lpf-input">
              LPF frequency (Hz)
              <input
                id="crossover-lpf-input"
                className="text-input"
                type="number"
                inputMode="numeric"
                step={1}
                value={currentDraft.lpfHz}
                aria-invalid={resolution.errors.lpfHz ? "true" : undefined}
                aria-describedby={
                  resolution.errors.lpfHz
                    ? "crossover-lpf-help crossover-lpf-error"
                    : "crossover-lpf-help"
                }
                onChange={updateLpf}
              />
            </label>
            <p id="crossover-lpf-help" className="muted small">
              Policy range 1..=20000 Hz (integer). Current {crossover.lpfFreq.hz}{" "}
              Hz; proposed{" "}
              {resolution.lpfRaw !== null ? `${resolution.lpfRaw} Hz` : "invalid"}.
              No clamp.
            </p>
            {resolution.errors.lpfHz && (
              <p id="crossover-lpf-error" className="field-error">
                {resolution.errors.lpfHz}
              </p>
            )}
          </div>
        </div>

        <div className="diff-panel" aria-label="Current vs proposed crossover diff">
          <h3>Current vs proposed frequencies (local draft)</h3>
          {!resolution.changed ? (
            <p className="muted small">
              No frequency changes; proposed equals current read-only values.
            </p>
          ) : (
            <ul className="bullet-list">
              {resolution.hpfRaw !== null &&
                resolution.hpfRaw !== crossover.hpfFreq.raw && (
                  <li>
                    HPF: current {crossover.hpfFreq.raw} Hz → proposed{" "}
                    {resolution.hpfRaw} Hz
                  </li>
                )}
              {resolution.lpfRaw !== null &&
                resolution.lpfRaw !== crossover.lpfFreq.raw && (
                  <li>
                    LPF: current {crossover.lpfFreq.raw} Hz → proposed{" "}
                    {resolution.lpfRaw} Hz
                  </li>
                )}
            </ul>
          )}
          <dl className="kv-list kv-list--compact">
            <dt>Current r32 hex</dt>
            <dd className="value-mono">{crossover.rawHex}</dd>
            <dt>Proposed r32 hex (local)</dt>
            <dd className="value-mono">
              {resolution.proposedRawHex ??
                "unavailable while draft fields are invalid"}
            </dd>
            <dt>Preserved bytes 2, 3, 6, 7</dt>
            <dd className="value-mono">
              {preservedCurrent ?? "n/a"} →{" "}
              {preservedProposed ?? (resolution.valid ? "n/a" : "unchanged")} (UNKNOWN/INFERRED
              type/slope/filter codes; never edited)
            </dd>
          </dl>
        </div>

        <fieldset className="disabled-fieldset" aria-label="Unsupported crossover fields">
          <legend>Type, slope and toggle controls — disabled (not decoded/unsupported)</legend>
          <p className="muted small">
            These fields are shown for transparency only. Buttons/selects are
            disabled because the ZAC-009 semantics are UNKNOWN or INFERRED and no
            value is fabricated.
          </p>
          <div className="disabled-field-grid">
            <label className="field-label" htmlFor="crossover-hpf-type">
              HPF type — not decoded / unsupported
              <select
                id="crossover-hpf-type"
                className="select"
                disabled
                value={crossover.hpfType.rawHex}
                onChange={() => undefined}
              >
                <option value={crossover.hpfType.rawHex}>
                  {crossover.hpfType.rawHex} · not decoded ({crossover.hpfType.evidenceClass})
                </option>
              </select>
            </label>
            <label className="field-label" htmlFor="crossover-hpf-slope">
              HPF slope — not decoded / unsupported
              <select
                id="crossover-hpf-slope"
                className="select"
                disabled
                value={crossover.hpfSlope.rawHex}
                onChange={() => undefined}
              >
                <option value={crossover.hpfSlope.rawHex}>
                  {crossover.hpfSlope.rawHex} · not decoded ({crossover.hpfSlope.evidenceClass})
                </option>
              </select>
            </label>
            <label className="field-label" htmlFor="crossover-lpf-type">
              LPF type — not decoded / unsupported
              <select
                id="crossover-lpf-type"
                className="select"
                disabled
                value={crossover.lpfType.rawHex}
                onChange={() => undefined}
              >
                <option value={crossover.lpfType.rawHex}>
                  {crossover.lpfType.rawHex} · not decoded ({crossover.lpfType.evidenceClass})
                </option>
              </select>
            </label>
            <label className="field-label" htmlFor="crossover-lpf-slope">
              LPF slope — not decoded / unsupported
              <select
                id="crossover-lpf-slope"
                className="select"
                disabled
                value={crossover.lpfSlope.rawHex}
                onChange={() => undefined}
              >
                <option value={crossover.lpfSlope.rawHex}>
                  {crossover.lpfSlope.rawHex} · not decoded ({crossover.lpfSlope.evidenceClass})
                </option>
              </select>
            </label>
            <label className="field-label" htmlFor="crossover-toggles">
              Crossover on/off toggles — not decoded / unsupported
              <input
                id="crossover-toggles"
                type="checkbox"
                disabled
                checked={false}
                readOnly
              />
            </label>
          </div>
          <p className="muted small">
            Code bytes: HPF type {crossover.hpfType.rawHex} ({crossover.hpfType.evidenceClass}
            {crossover.hpfType.dcp680CandidateLabel
              ? `; DCP680 candidate only: ${crossover.hpfType.dcp680CandidateLabel}`
              : ""}
            ) · HPF slope {crossover.hpfSlope.rawHex} ({crossover.hpfSlope.evidenceClass}
            {crossover.hpfSlope.dcp680CandidateLabel
              ? `; DCP680 candidate only: ${crossover.hpfSlope.dcp680CandidateLabel}`
              : ""}
            ) · LPF type {crossover.lpfType.rawHex} ({crossover.lpfType.evidenceClass}
            {crossover.lpfType.dcp680CandidateLabel
              ? `; DCP680 candidate only: ${crossover.lpfType.dcp680CandidateLabel}`
              : ""}
            ) · LPF slope {crossover.lpfSlope.rawHex} ({crossover.lpfSlope.evidenceClass};
            mode selector absent from r32).
          </p>
          <p className="muted small">
            togglesSupported: {String(crossover.togglesSupported)} · type/slope and
            toggle controls are never exposed as writable.
          </p>
        </fieldset>
      </section>

      <section className="card" aria-labelledby="crossover-response-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">Predicted response model status</p>
            <h2 id="crossover-response-heading">Predicted response</h2>
          </div>
          <span className="badge badge-neutral">No curve</span>
        </div>
        <div className="callout-note">
          <p>
            <strong>
              predicted response model not documented — no curve.
            </strong>{" "}
            A crossover filter family, order/slope mapping and response model are
            not established for ZAC-009, so this screen does not draw a guessed
            frequency-response curve.
          </p>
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
