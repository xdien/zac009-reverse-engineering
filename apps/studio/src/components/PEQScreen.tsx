import { useEffect, useMemo, useState } from "react";
import type { StudioClient } from "../api/client";
import type { ChannelReadResponse, PeqBandDto } from "../api/types";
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
  buildPeqContribution,
  type PeqChannelDraft,
  type StageContribution,
} from "../presetStaging";
import {
  PEQ_BANDWIDTH_RAW_MAX,
  PEQ_FREQ_MAX_HZ,
  PEQ_FREQ_MIN_HZ,
  PEQ_Q_FORMULA_NOTE,
  PEQ_RESPONSE_ASSUMPTIONS,
  PEQ_RESPONSE_CLASSIFICATION,
  PEQ_RESPONSE_LABEL,
  PEQ_RESPONSE_MODEL,
  PEQ_RUNTIME_TESTED_BANDWIDTH_RAW,
  PEQ_RUNTIME_TESTED_FREQ_HZ,
  PEQ_RUNTIME_TESTED_GAIN_RAW,
  bandwidthOctToQ,
  bandwidthRawToOct,
  buildLogFreqGrid,
  formatPeqGainDb,
  formatPeqOctaves,
  formatPeqQ,
  initialPeqDraftFields,
  peqBandResponseDb,
  resolvePeqBandDraft,
  summedPeqResponseDb,
  type PeqBandFieldDraft,
  type PeqCurveBand,
  type ResolvedPeqBand,
} from "../peqMath";

function baseBandDraft(band: PeqBandDto): PeqBandFieldDraft {
  return initialPeqDraftFields(band);
}

function buildBaseChannelDraft(data: ChannelReadResponse): PeqChannelDraft {
  const bands: Record<number, PeqBandFieldDraft> = {};
  for (const band of data.peq.bands) {
    bands[band.record] = baseBandDraft(band);
  }
  return { bands };
}

function fieldsEqual(a: PeqBandFieldDraft, b: PeqBandFieldDraft): boolean {
  return (
    a.freqHz === b.freqHz &&
    a.gainDb === b.gainDb &&
    a.bandwidthOct === b.bandwidthOct
  );
}

function channelDraftDirty(
  base: PeqChannelDraft,
  draft: PeqChannelDraft | undefined,
): boolean {
  if (!draft) {
    return false;
  }
  for (const [recordKey, fields] of Object.entries(draft.bands)) {
    const baseFields = base.bands[Number(recordKey)];
    if (!baseFields || !fieldsEqual(baseFields, fields)) {
      return true;
    }
  }
  return false;
}

function bandStatusTags(
  band: PeqBandDto,
  resolved: ResolvedPeqBand,
): string[] {
  const tags: string[] = [];
  if (band.gain.raw === 600 && band.gain.inSoftwareRange) {
    tags.push("flat 0.0 dB");
  }
  const outOfPolicy =
    !band.freq.inStaticCandidateRange ||
    !band.gain.inSoftwareRange ||
    !band.bandwidth.inSoftwareRange ||
    !resolved.valid;
  if (outOfPolicy) {
    tags.push("unknown / outside policy");
  }
  if (band.pad.hex !== "0000") {
    tags.push(`pad ${band.pad.hex}`);
  }
  if (band.runtimeVerifiedScope) {
    tags.push("H3 r17 runtime scope");
  }
  return tags;
}

export function PEQScreen({ client }: { client: StudioClient }) {
  const [channel, setChannel] = useState("H1");
  const [selectedRecord, setSelectedRecord] = useState(0);
  const labels = useChannelLabels();
  const { state, retry } = useChannelRead(client, channel);
  const { peq: drafts, setContribution } = useStudioDrafts();

  useEffect(() => {
    setSelectedRecord(0);
  }, [channel]);

  return (
    <section className="page" aria-labelledby="peq-heading">
      <div className="page-header">
        <p className="eyebrow">Read-only decode · 31 slots r00..r30 · local draft</p>
        <h1 id="peq-heading">PEQ</h1>
        <p className="lede">
          Per-output 31-slot parametric EQ representation with selected-band
          numeric controls and a nominal modeled frequency response. Encodings are
          INFERRED and only H3 Bank04 block 2 r17 is inside the documented
          runtime-verified scope. Edits are local drafts only — nothing is written
          to any device.
        </p>
      </div>

      <section className="card" aria-labelledby="peq-channel-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">studio_read_channel · read-only source</p>
            <h2 id="peq-channel-heading">Channel selection</h2>
          </div>
          <span className="badge badge-readonly">Read-only</span>
        </div>
        <div className="channel-form">
          <ChannelSelector
            channel={channel}
            onChange={setChannel}
            labels={labels}
            disabled={state.status === "loading"}
            id="peq-channel-select"
          />
        </div>
        <ChannelLocalLabel channel={channel} labels={labels} />
        {state.status === "ready" && (
          <div className="tag-row chip-row">
            <EvidenceChip
              field="PEQ functional"
              value={state.data.peq.bands[0]?.freq.evidenceClass ?? "UNKNOWN"}
            />
            <EvidenceChip
              field="PEQ encoding"
              value={state.data.peq.bands[0]?.gain.encodingEvidenceClass ?? "INFERRED"}
            />
            <EvidenceChip
              field="pad"
              value={state.data.peq.bands[0]?.pad.evidenceClass ?? "UNKNOWN"}
            />
          </div>
        )}
      </section>

      {state.status === "loading" && <LoadingCard label="PEQ channel r00..r30" />}

      {state.status === "error" && (
        <ReadErrorPanel
          title="PEQ channel read unavailable"
          error={state.error}
          onRetry={retry}
          retryLabel="Retry PEQ channel read"
        />
      )}

      {state.status === "ready" && (
        <PeqContent
          data={state.data}
          channel={channel}
          selectedRecord={selectedRecord}
          onSelectRecord={setSelectedRecord}
          draftEntry={drafts.entries[channel]}
          onSetDraft={(next, base, edit) =>
            drafts.setDraft(channel, next, base, edit)
          }
          onUndo={() => drafts.undo(channel)}
          onReset={() => drafts.reset(channel)}
          onStage={(contribution) =>
            setContribution(channel, "peq", contribution)
          }
        />
      )}
    </section>
  );
}

function PeqContent({
  data,
  channel,
  selectedRecord,
  onSelectRecord,
  draftEntry,
  onSetDraft,
  onUndo,
  onReset,
  onStage,
}: {
  data: ChannelReadResponse;
  channel: string;
  selectedRecord: number;
  onSelectRecord: (record: number) => void;
  draftEntry: { current: PeqChannelDraft; history: PeqChannelDraft[] } | undefined;
  onSetDraft: (
    next: PeqChannelDraft,
    base: PeqChannelDraft,
    edit?: { key: string; newSession?: boolean },
  ) => void;
  onUndo: () => void;
  onReset: () => void;
  onStage: (contribution: StageContribution) => void;
}) {
  const baseDraft = useMemo(() => buildBaseChannelDraft(data), [data]);
  const currentDraft = draftEntry?.current ?? baseDraft;
  const dirty = channelDraftDirty(baseDraft, draftEntry?.current);
  const canUndo = draftEntry !== undefined && draftEntry.history.length > 0;
  const stageContribution = useMemo(
    () => buildPeqContribution(data, currentDraft, dirty),
    [data, currentDraft, dirty],
  );
  useEffect(() => {
    onStage(stageContribution);
  }, [onStage, stageContribution]);

  const resolved = useMemo(() => {
    const map = new Map<number, ResolvedPeqBand>();
    for (const band of data.peq.bands) {
      const fields =
        currentDraft.bands[band.record] ?? baseBandDraft(band);
      map.set(band.record, resolvePeqBandDraft(band.rawHex, fields));
    }
    return map;
  }, [data.peq.bands, currentDraft]);

  const errors = useMemo(() => {
    const list: string[] = [];
    for (const band of data.peq.bands) {
      const item = resolved.get(band.record);
      if (!item) {
        continue;
      }
      for (const message of Object.values(item.errors)) {
        if (message) {
          list.push(`r${formatRecord(band.record)}: ${message}`);
        }
      }
    }
    return list;
  }, [data.peq.bands, resolved]);

  const valid = errors.length === 0;
  const selectedBand =
    data.peq.bands.find((band) => band.record === selectedRecord) ??
    data.peq.bands[0];
  const selectedResolved = selectedBand
    ? resolved.get(selectedBand.record)
    : undefined;

  if (!selectedBand || !selectedResolved) {
    return (
      <div className="card" role="status">
        <h2>No PEQ bands returned</h2>
        <p className="muted">The channel response contained no PEQ band records.</p>
      </div>
    );
  }

  const updateSelectedField = (
    field: keyof PeqBandFieldDraft,
    value: string,
  ) => {
    const baseFields =
      currentDraft.bands[selectedBand.record] ?? baseBandDraft(selectedBand);
    const next: PeqChannelDraft = {
      bands: {
        ...currentDraft.bands,
        [selectedBand.record]: { ...baseFields, [field]: value },
      },
    };
    onSetDraft(next, baseDraft, {
      key: `band-${selectedBand.record}-${field}`,
      newSession: value.trim().length === 0,
    });
  };

  const curveBands: PeqCurveBand[] = [];
  const excludedCurveBands: number[] = [];
  for (const band of data.peq.bands) {
    const item = resolved.get(band.record);
    if (
      item &&
      item.valid &&
      item.freqHz !== null &&
      item.gainDb !== null &&
      item.bandwidthRaw !== null
    ) {
      curveBands.push({
        freqHz: item.freqHz,
        gainDb: item.gainDb,
        bandwidthRaw: item.bandwidthRaw,
      });
    } else {
      excludedCurveBands.push(band.record);
    }
  }

  const individualCurve:
    | { freqs: number[]; values: number[] }
    | undefined =
    selectedResolved.valid &&
    selectedResolved.freqHz !== null &&
    selectedResolved.gainDb !== null &&
    selectedResolved.bandwidthRaw !== null
      ? buildCurve(
          buildLogFreqGrid(PEQ_FREQ_MIN_HZ, PEQ_FREQ_MAX_HZ, 121),
          selectedResolved.freqHz,
          selectedResolved.gainDb,
          selectedResolved.bandwidthRaw,
        )
      : undefined;

  const summedFreqs = buildLogFreqGrid(PEQ_FREQ_MIN_HZ, PEQ_FREQ_MAX_HZ, 121);
  const summedCurve = curveBands.length
    ? {
        freqs: summedFreqs,
        values: summedFreqs.map((freq) =>
          summedPeqResponseDb(freq, curveBands),
        ),
      }
    : undefined;

  const noteText = selectedBand.runtimeVerifiedScope
    ? "This band is inside the documented runtime-verified scope (H3 block 2 r17); numerical encodings remain INFERRED."
    : "This band/channel is outside the documented runtime-verified scope; numerical encodings are INFERRED and not calibrated.";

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
        errors={errors}
        canUndo={canUndo}
        onUndo={onUndo}
        onReset={onReset}
        extraNotes={[
          "Validation matches Phase 1 safety policy without clamping: frequency 20..=20000 Hz, gain raw 0..=1200, bandwidth raw 0..=1000; pad bytes +6..+7 are preserved.",
          "Peak/boost values in fixtures are decoded data, not a recommendation to write them to hardware.",
        ]}
      />

      <section className="card" aria-labelledby="peq-summary-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              {data.channel} · block {data.blockIndex} · {data.peq.bandCount} slots
              decoded
            </p>
            <h2 id="peq-summary-heading">PEQ channel summary</h2>
          </div>
          <span className="badge badge-neutral">Encodings INFERRED</span>
        </div>
        <dl className="kv-list kv-list--compact">
          <dt>Slot count</dt>
          <dd>{data.peq.bandCount} (r00..r30)</dd>
          <dt>Runtime-verified scope</dt>
          <dd>
            {data.peq.verifiedScope.channel} block {data.peq.verifiedScope.block} r
            {formatRecord(data.peq.verifiedScope.record)} only —{" "}
            {data.peq.verifiedScope.note}
          </dd>
          <dt>Runtime-tested values</dt>
          <dd>
            freq {PEQ_RUNTIME_TESTED_FREQ_HZ.join("/")} Hz, gain raw{" "}
            {PEQ_RUNTIME_TESTED_GAIN_RAW.join("/")}, bandwidth raw{" "}
            {PEQ_RUNTIME_TESTED_BANDWIDTH_RAW.join("/")} (H3 block 2 r17 only)
          </dd>
          <dt>Bandwidth model</dt>
          <dd>
            oct = raw × 0.01 + 0.05 (INFERRED/HYPOTHESIS_STRONGLY_SUPPORTED); Q ={" "}
            sqrt(2^N) / (2^N − 1)
          </dd>
          <dt>Gain encoding</dt>
          <dd>dB = raw × 0.1 − 60 (INFERRED; raw 600 → 0.0 dB)</dd>
          <dt>Pad bytes</dt>
          <dd>
            r00..r30 bytes +6..+7 are UNKNOWN and preserved byte-for-byte by any
            RMW; shown raw only.
          </dd>
        </dl>
        <p className="muted small">{PEQ_Q_FORMULA_NOTE}</p>
      </section>

      <section className="card" aria-labelledby="peq-slots-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">31 slots · r00..r30</p>
            <h2 id="peq-slots-heading">Band slots for {channel}</h2>
          </div>
          <span className="badge badge-readonly">Select a band</span>
        </div>
        <p className="muted small">
          Flat = decoded gain 0.0 dB (raw 600). “unknown / outside policy” means
          decoded raw words fall outside the policy range; such values are shown
          raw and never clamped. Padding shows nonzero UNKNOWN bytes +6..+7.
        </p>
        <div className="peq-band-grid" role="group" aria-label="PEQ band slots">
          {data.peq.bands.map((band) => {
            const item = resolved.get(band.record);
            const baseFields = baseBandDraft(band);
            const fields = currentDraft.bands[band.record] ?? baseFields;
            const edited = !fieldsEqual(fields, baseFields);
            const tags = item ? bandStatusTags(band, item) : [];
            return (
              <button
                key={band.record}
                type="button"
                className={
                  band.record === selectedBand.record
                    ? "peq-slot peq-slot--selected"
                    : "peq-slot"
                }
                aria-pressed={band.record === selectedBand.record}
                onClick={() => onSelectRecord(band.record)}
              >
                <span className="peq-slot-index">r{formatRecord(band.record)}</span>
                <span className="peq-slot-freq">
                  {band.freq.raw} Hz
                </span>
                <span className="peq-slot-gain">
                  {formatPeqGainDb(band.gain.db)} dB
                </span>
                <span className="peq-slot-tags">
                  {tags.map((tag) => (
                    <span key={tag} className="tag peq-slot-tag">
                      {tag}
                    </span>
                  ))}
                  {edited && <span className="tag peq-slot-tag">edited</span>}
                </span>
              </button>
            );
          })}
        </div>
      </section>

      <PeqChart
        selectedRecord={selectedBand.record}
        individualCurve={individualCurve}
        summedCurve={summedCurve}
        excludedCurveBands={excludedCurveBands}
        selectedValid={selectedResolved.valid}
        selectedCurveAvailable={individualCurve !== undefined}
        curveBands={curveBands}
        selectedBandForCurve={
          selectedResolved.valid &&
          selectedResolved.freqHz !== null &&
          selectedResolved.gainDb !== null &&
          selectedResolved.bandwidthRaw !== null
            ? {
                freqHz: selectedResolved.freqHz,
                gainDb: selectedResolved.gainDb,
                bandwidthRaw: selectedResolved.bandwidthRaw,
              }
            : null
        }
      />

      <section className="card" aria-labelledby="peq-band-detail-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              Selected band · r{formatRecord(selectedBand.record)} · offset{" "}
              {selectedBand.offset}
            </p>
            <h2 id="peq-band-detail-heading">
              Band r{formatRecord(selectedBand.record)} detail &amp; local draft
            </h2>
          </div>
          <div className="tag-row">
            {selectedBand.runtimeVerifiedScope && (
              <span className="badge badge-readonly">Runtime scope</span>
            )}
            <EvidenceChip value={selectedBand.pad.evidenceClass} />
          </div>
        </div>

        <p className="muted small">{noteText}</p>

        <dl className="kv-list kv-list--compact">
          <dt>Current frequency</dt>
          <dd>
            {selectedBand.freq.hz} Hz (raw {selectedBand.freq.raw}){" "}
            <EvidenceChip
              field="freq"
              value={selectedBand.freq.evidenceClass}
            />{" "}
            <EvidenceChip
              field="freq encoding"
              value={selectedBand.freq.encodingEvidenceClass}
            />{" "}
            {selectedBand.freq.runtimeVerifiedValue && (
              <span className="tag">runtime-tested value</span>
            )}
          </dd>
          <dt>Current gain</dt>
          <dd>
            {formatPeqGainDb(selectedBand.gain.db)} dB (raw{" "}
            {selectedBand.gain.raw}){" "}
            <EvidenceChip
              field="gain"
              value={selectedBand.gain.evidenceClass}
            />{" "}
            <EvidenceChip
              field="gain encoding"
              value={selectedBand.gain.encodingEvidenceClass}
            />{" "}
            {selectedBand.gain.runtimeVerifiedValue && (
              <span className="tag">runtime-tested value</span>
            )}
          </dd>
          <dt>Current bandwidth</dt>
          <dd>
            {formatPeqOctaves(selectedBand.bandwidth.octaves)} Oct (raw{" "}
            {selectedBand.bandwidth.raw}) · Q{" "}
            {formatPeqQ(
              bandwidthOctToQ(
                bandwidthRawToOct(selectedBand.bandwidth.raw),
              ),
            )}{" "}
            <EvidenceChip
              field="bandwidth"
              value={selectedBand.bandwidth.evidenceClass}
            />{" "}
            <EvidenceChip
              field="bandwidth encoding"
              value={selectedBand.bandwidth.encodingEvidenceClass}
            />{" "}
            <span className="tag">{selectedBand.bandwidth.encodingStatus}</span>
          </dd>
          <dt>Pad bytes (+6..+7)</dt>
          <dd>
            <span className="value-mono">{selectedBand.pad.hex}</span>{" "}
            <EvidenceChip value={selectedBand.pad.evidenceClass} /> UNKNOWN —
            preserved, never interpreted.
          </dd>
        </dl>

        <div className="peq-field-grid">
          <div className="peq-field">
            <label className="field-label" htmlFor="peq-freq-input">
              Frequency (Hz)
              <input
                id="peq-freq-input"
                className="text-input"
                type="number"
                inputMode="numeric"
                step={1}
                value={selectedResolved.draft.freqHz}
                aria-invalid={selectedResolved.errors.freqHz ? "true" : undefined}
                aria-describedby={
                  selectedResolved.errors.freqHz
                    ? "peq-freq-help peq-freq-error"
                    : "peq-freq-help"
                }
                onChange={(event) =>
                  updateSelectedField("freqHz", event.target.value)
                }
              />
            </label>
            <p id="peq-freq-help" className="muted small">
              Policy range 20..=20000 Hz (integer, raw = Hz identity). No clamp.
              {selectedResolved.freqRaw !== null
                ? ` Draft raw ${selectedResolved.freqRaw}.`
                : ""}
            </p>
            {selectedResolved.errors.freqHz && (
              <p id="peq-freq-error" className="field-error">
                {selectedResolved.errors.freqHz}
              </p>
            )}
          </div>

          <div className="peq-field">
            <label className="field-label" htmlFor="peq-gain-input">
              Gain (dB)
              <input
                id="peq-gain-input"
                className="text-input"
                type="number"
                inputMode="decimal"
                step={0.1}
                value={selectedResolved.draft.gainDb}
                aria-invalid={selectedResolved.errors.gainDb ? "true" : undefined}
                aria-describedby={
                  selectedResolved.errors.gainDb
                    ? "peq-gain-help peq-gain-error"
                    : "peq-gain-help"
                }
                onChange={(event) =>
                  updateSelectedField("gainDb", event.target.value)
                }
              />
            </label>
            <p id="peq-gain-help" className="muted small">
              dB = raw × 0.1 − 60 (rounded 1 decimal for display); raw =
              round_ties_even((dB + 60) / 0.1). Policy raw 0..=1200 (= −60.0..60.0
              dB). No clamp.
              {selectedResolved.gainRaw !== null &&
              selectedResolved.gainDb !== null
                ? ` Draft raw ${selectedResolved.gainRaw} → ${formatPeqGainDb(selectedResolved.gainDb)} dB.`
                : ""}
            </p>
            {selectedResolved.errors.gainDb && (
              <p id="peq-gain-error" className="field-error">
                {selectedResolved.errors.gainDb}
              </p>
            )}
          </div>

          <div className="peq-field">
            <label className="field-label" htmlFor="peq-bandwidth-input">
              Bandwidth (Oct)
              <input
                id="peq-bandwidth-input"
                className="text-input"
                type="number"
                inputMode="decimal"
                step={0.01}
                value={selectedResolved.draft.bandwidthOct}
                aria-invalid={
                  selectedResolved.errors.bandwidthOct ? "true" : undefined
                }
                aria-describedby={
                  selectedResolved.errors.bandwidthOct
                    ? "peq-bandwidth-help peq-bandwidth-error"
                    : "peq-bandwidth-help"
                }
                onChange={(event) =>
                  updateSelectedField("bandwidthOct", event.target.value)
                }
              />
            </label>
            <p id="peq-bandwidth-help" className="muted small">
              Oct = raw × 0.01 + 0.05; raw = round_ties_even((Oct − 0.05) / 0.01).
              Policy raw 0..={PEQ_BANDWIDTH_RAW_MAX} (0.05..=10.05 Oct). Derived Q
              = sqrt(2^N) / (2^N − 1). No clamp.
              {selectedResolved.bandwidthRaw !== null &&
              selectedResolved.bandwidthOct !== null
                ? ` Draft raw ${selectedResolved.bandwidthRaw} → ${formatPeqOctaves(selectedResolved.bandwidthOct)} Oct, Q ${formatPeqQ(selectedResolved.q)}.`
                : ""}
            </p>
            {selectedResolved.errors.bandwidthOct && (
              <p id="peq-bandwidth-error" className="field-error">
                {selectedResolved.errors.bandwidthOct}
              </p>
            )}
          </div>
        </div>

        <details className="disclosure">
          <summary>Technical: raw record RMW preview &amp; preserved pad bytes</summary>
          <dl className="kv-list kv-list--compact">
            <dt>Record mapping</dt>
            <dd>
              bytes 0..1 freq u16 LE · bytes 2..3 gain raw u16 LE · bytes 4..5
              bandwidth raw u16 LE · bytes 6..7 UNKNOWN pad preserved byte-for-byte
            </dd>
            <dt>Current record hex</dt>
            <dd className="value-mono">{selectedBand.rawHex}</dd>
            <dt>Proposed record hex (local only)</dt>
            <dd className="value-mono">
              {selectedResolved.proposedRawHex ??
                "unavailable while draft fields are invalid"}
            </dd>
            <dt>Preserved pad (+6..+7)</dt>
            <dd className="value-mono">
              {selectedBand.pad.hex} →{" "}
              {selectedResolved.proposedRawHex
                ? selectedResolved.proposedRawHex.slice(12, 16)
                : "unchanged"}
            </dd>
          </dl>
        </details>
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

function formatRecord(record: number): string {
  return String(record).padStart(2, "0");
}

function buildCurve(
  freqs: number[],
  centerHz: number,
  gainDb: number,
  bandwidthRaw: number,
): { freqs: number[]; values: number[] } {
  const values = freqs.map((freq) =>
    peqBandResponseDb(freq, centerHz, gainDb, bandwidthRaw),
  );
  return { freqs, values };
}

function PeqChart({
  selectedRecord,
  individualCurve,
  summedCurve,
  excludedCurveBands,
  selectedValid,
  selectedCurveAvailable,
  curveBands,
  selectedBandForCurve,
}: {
  selectedRecord: number;
  individualCurve: { freqs: number[]; values: number[] } | undefined;
  summedCurve: { freqs: number[]; values: number[] } | undefined;
  excludedCurveBands: number[];
  selectedValid: boolean;
  selectedCurveAvailable: boolean;
  curveBands: PeqCurveBand[];
  selectedBandForCurve: PeqCurveBand | null;
}) {
  const width = 720;
  const height = 280;
  const margin = { top: 18, right: 18, bottom: 38, left: 48 };
  const plotWidth = width - margin.left - margin.right;
  const plotHeight = height - margin.top - margin.bottom;

  const allValues = [
    ...(individualCurve?.values ?? []),
    ...(summedCurve?.values ?? []),
  ].filter((value) => Number.isFinite(value));
  const maxAbs = allValues.reduce(
    (max, value) => Math.max(max, Math.abs(value)),
    0,
  );
  const yMax = Math.max(6, Math.ceil(maxAbs * 1.15));
  const yMin = -yMax;

  const xScale = (freq: number) =>
    margin.left +
    (Math.log10(freq / PEQ_FREQ_MIN_HZ) /
      Math.log10(PEQ_FREQ_MAX_HZ / PEQ_FREQ_MIN_HZ)) *
      plotWidth;
  const yScale = (db: number) =>
    margin.top +
    ((yMax - Math.max(yMin, Math.min(yMax, db))) / (yMax - yMin)) * plotHeight;

  const pathFor = (curve: { freqs: number[]; values: number[] }): string =>
    curve.freqs
      .map((freq, index) => {
        const value = curve.values[index] ?? 0;
        const x = xScale(freq).toFixed(1);
        const y = yScale(value).toFixed(1);
        return `${index === 0 ? "M" : "L"}${x} ${y}`;
      })
      .join(" ");

  const freqTicks = [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000];
  const dbTicks = [yMax, yMax / 2, 0, -yMax / 2, -yMax];
  const sampleFreqs = [20, 50, 100, 500, 1000, 5000, 10000, 20000];

  const summedValues = allValues.length > 0 && summedCurve ? summedCurve.values : [];
  const peakIndex = summedValues.reduce(
    (best, value, index) => (value > (summedValues[best] ?? -Infinity) ? index : best),
    0,
  );
  const minIndex = summedValues.reduce(
    (best, value, index) => (value < (summedValues[best] ?? Infinity) ? index : best),
    0,
  );
  const peakText =
    summedCurve && summedValues.length > 0
      ? `Summed nominal model peak ${summedValues[peakIndex]?.toFixed(2)} dB at ${summedCurve.freqs[peakIndex]?.toFixed(0)} Hz; minimum ${summedValues[minIndex]?.toFixed(2)} dB at ${summedCurve.freqs[minIndex]?.toFixed(0)} Hz.`
      : "No valid bands available for a summed nominal curve.";

  return (
    <section className="card" aria-labelledby="peq-chart-heading">
      <div className="card-header">
        <div>
          <p className="card-kicker">
            Nominal model · {PEQ_RESPONSE_CLASSIFICATION} ·{" "}
            {PEQ_RESPONSE_LABEL}
          </p>
          <h2 id="peq-chart-heading">
            Nominal modeled response (not measured, not calibrated)
          </h2>
        </div>
        <span className="badge badge-neutral">Not a measurement</span>
      </div>
      <div className="callout-note">
        <p>
          <strong>Nominal modeled response — not measured, not calibrated.</strong>{" "}
          {PEQ_RESPONSE_ASSUMPTIONS}
        </p>
        <p className="small">
          Model: {PEQ_RESPONSE_MODEL}; fs = 48 kHz assumed. Individual band curve
          uses the selected band r{formatRecord(selectedRecord)}; summed curve adds
          all valid bands in this channel.
        </p>
        <p className="small">
          <strong>X axis:</strong> logarithmic frequency from {PEQ_FREQ_MIN_HZ} Hz
          (left) to {PEQ_FREQ_MAX_HZ / 1000} kHz (right). The dashed 0 dB line is
          the nominal model baseline, not a measurement.
        </p>
        <p className="small">
          <strong>Caution:</strong> the summed nominal boost can become large
          when multiple bands overlap. Headroom and clipping are not modeled
          here (and this is not a measurement or DSP-effect prediction).
        </p>
      </div>

      <figure className="peq-figure">
        <svg
          className="peq-chart-svg"
          viewBox={`0 0 ${width} ${height}`}
          role="img"
          aria-labelledby="peq-chart-title peq-chart-desc"
          preserveAspectRatio="xMidYMid meet"
        >
          <title id="peq-chart-title">
            Nominal modeled PEQ frequency response for selected band and summed
            bands
          </title>
          <desc id="peq-chart-desc">
            Log frequency axis 20 Hz to 20 kHz (20 to 20000 Hz), linear dB axis
            ±{yMax} dB with dashed 0 dB nominal baseline.{" "}
            {peakText}{" "}
            {individualCurve
              ? `Selected band r${formatRecord(selectedRecord)} nominal curve shown.`
              : `Selected band r${formatRecord(selectedRecord)} has no valid nominal curve.`}{" "}
            Nominal modeled response, not measured and not calibrated.
          </desc>
          <rect
            x={margin.left}
            y={margin.top}
            width={plotWidth}
            height={plotHeight}
            className="peq-chart-plot"
          />
          {dbTicks.map((db) => (
            <g key={`db-${db}`}>
              <line
                x1={margin.left}
                x2={margin.left + plotWidth}
                y1={yScale(db)}
                y2={yScale(db)}
                className={db === 0 ? "peq-grid-line peq-grid-line--zero" : "peq-grid-line"}
              />
              <text
                x={margin.left - 8}
                y={yScale(db) + 4}
                textAnchor="end"
                className="peq-axis-label"
              >
                {db.toFixed(0)}
              </text>
            </g>
          ))}
          {freqTicks.map((freq) => (
            <g key={`freq-${freq}`}>
              <line
                x1={xScale(freq)}
                x2={xScale(freq)}
                y1={margin.top}
                y2={margin.top + plotHeight}
                className="peq-grid-line"
              />
              <text
                x={xScale(freq)}
                y={margin.top + plotHeight + 18}
                textAnchor="middle"
                className="peq-axis-label"
              >
                {freq >= 1000 ? `${freq / 1000}k` : String(freq)}
              </text>
            </g>
          ))}
          {summedCurve && (
            <path
              d={pathFor(summedCurve)}
              className="peq-curve peq-curve--sum"
            />
          )}
          {individualCurve && (
            <path
              d={pathFor(individualCurve)}
              className="peq-curve peq-curve--band"
            />
          )}
          <text
            x={margin.left + plotWidth / 2}
            y={height - 6}
            textAnchor="middle"
            className="peq-axis-label"
          >
            Frequency (Hz, log scale · 20 Hz → 20 kHz)
          </text>
          <text
            x={12}
            y={margin.top + plotHeight / 2}
            textAnchor="middle"
            transform={`rotate(-90 12 ${margin.top + plotHeight / 2})`}
            className="peq-axis-label"
          >
            Nominal response (dB)
          </text>
        </svg>
        <figcaption className="muted small">
          <span className="chart-legend">
            <span className="chart-legend-item">
              <span className="swatch swatch--band" aria-hidden="true" /> Selected
              band r{formatRecord(selectedRecord)} contribution (nominal)
            </span>
            <span className="chart-legend-item">
              <span className="swatch swatch--sum" aria-hidden="true" /> Summed
              nominal model (all valid bands)
            </span>
            <span className="chart-legend-item">
              <span className="swatch swatch--zero" aria-hidden="true" /> 0 dB
              baseline (model reference)
            </span>
          </span>
          {!selectedValid || !selectedCurveAvailable
            ? " Selected band values are invalid or outside policy; its individual curve is not plotted."
            : ""}
          {excludedCurveBands.length > 0
            ? ` Bands excluded from summed curve (outside policy or invalid): ${excludedCurveBands.map((record) => `r${formatRecord(record)}`).join(", ")}.`
            : ""}
          {" "}Nominal modeled response (not measured, not calibrated). Headroom
          and clipping are not modeled.
        </figcaption>
      </figure>

      <p className="muted small" role="note" aria-label="Curve accessible summary">
        {peakText}
      </p>

      <details className="disclosure">
        <summary>Accessible curve summary &amp; sampled nominal table</summary>
        <table className="data-table peq-curve-table">
          <caption>
            Nominal modeled response at sampled frequencies (not measured, not
            calibrated)
          </caption>
          <thead>
            <tr>
              <th scope="col">Frequency (Hz)</th>
              <th scope="col">Summed nominal (dB)</th>
              <th scope="col">
                Band r{formatRecord(selectedRecord)} nominal (dB)
              </th>
            </tr>
          </thead>
          <tbody>
            {sampleFreqs.map((freq) => {
              const summedSample = curveBands.length
                ? summedPeqResponseDb(freq, curveBands)
                : null;
              const bandSample = selectedBandForCurve
                ? peqBandResponseDb(
                    freq,
                    selectedBandForCurve.freqHz,
                    selectedBandForCurve.gainDb,
                    selectedBandForCurve.bandwidthRaw,
                  )
                : null;
              return (
                <tr key={freq}>
                  <th scope="row">{freq}</th>
                  <td>
                    {summedSample !== null && Number.isFinite(summedSample)
                      ? `${summedSample.toFixed(2)} dB`
                      : "n/a"}
                  </td>
                  <td>
                    {bandSample !== null && Number.isFinite(bandSample)
                      ? `${bandSample.toFixed(2)} dB`
                      : "n/a"}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
        <p className="muted small">
          Sampled values are direct evaluations of the nominal RBJ biquad model at
          the listed frequencies; they are model output, not a measurement.
        </p>
      </details>
    </section>
  );
}
