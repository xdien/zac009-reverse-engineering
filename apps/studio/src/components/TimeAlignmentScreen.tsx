import {
  useEffect,
  useMemo,
  useState,
  type Dispatch,
  type SetStateAction,
} from "react";
import type { StudioClient } from "../api/client";
import type { ChannelReadResponse } from "../api/types";
import {
  CHANNELS,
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
  buildTimeContribution,
  type StageContribution,
  type TimeRawDraft,
} from "../presetStaging";
import { patchU16LeHex, selectBytesHex } from "../byteHex";
import {
  CM_PER_MS_AT_20C,
  CORE_48K_MODEL_NOTE,
  DCP680_HYPOTHESIS,
  DCP680_MODEL_NOTE,
  DELAY_CALCULATOR_NOTE,
  DELAY_ROUNDING_RULE,
  DISTANCE_HYPOTHESIS_NOTE,
  SPEED_OF_SOUND_FORMULA,
  TIME_ALIGNMENT_VERIFIED_RAW_VALUES,
  TIME_ENCODING_MODEL_LABELS,
  computeProposedDelays,
  coreInferredDelayMsFromRaw,
  dcp680DelayMsFromRaw,
  formatDelayValue,
  isPolicyVerifiedTimeRaw,
  parseFiniteNumber,
  rawFromDelayMs,
  validateTimeRawText,
  type DelayCalculatorInputs,
  type DelayDisplayUnit,
  type DistanceUnit,
  type TimeEncodingModel,
} from "../timeAlignment";

interface CalculatorState {
  delayInput: string;
  setDelayInput: Dispatch<SetStateAction<string>>;
  encodingModel: TimeEncodingModel;
  setEncodingModel: Dispatch<SetStateAction<TimeEncodingModel>>;
  conversionError: string | null;
  setConversionError: Dispatch<SetStateAction<string | null>>;
  temperature: string;
  setTemperature: Dispatch<SetStateAction<string>>;
  distanceUnit: DistanceUnit;
  setDistanceUnit: Dispatch<SetStateAction<DistanceUnit>>;
  outputUnit: DelayDisplayUnit;
  setOutputUnit: Dispatch<SetStateAction<DelayDisplayUnit>>;
  reference: string;
  setReference: Dispatch<SetStateAction<string>>;
  distances: Record<string, string>;
  setDistances: Dispatch<SetStateAction<Record<string, string>>>;
}

const INITIAL_DISTANCES: Record<string, string> = Object.fromEntries(
  CHANNELS.map((channel) => [channel, "0"]),
);

function policyBadge(
  transportValid: boolean,
  policyValid: boolean,
): { className: string; label: string } {
  if (!transportValid) {
    return { className: "badge badge-danger", label: "Invalid u16 raw" };
  }
  if (!policyValid) {
    return {
      className: "badge badge-danger",
      label: "Not valid for apply",
    };
  }
  return { className: "badge badge-readonly", label: "Policy-valid draft" };
}

export function TimeAlignmentScreen({ client }: { client: StudioClient }) {
  const [channel, setChannel] = useState("H1");
  const labels = useChannelLabels();
  const { state, retry } = useChannelRead(client, channel);
  const { time: drafts, setContribution } = useStudioDrafts();
  const [delayInput, setDelayInput] = useState("");
  const [encodingModel, setEncodingModel] =
    useState<TimeEncodingModel>("core48k");
  const [conversionError, setConversionError] = useState<string | null>(null);
  const [temperature, setTemperature] = useState("20");
  const [distanceUnit, setDistanceUnit] = useState<DistanceUnit>("cm");
  const [outputUnit, setOutputUnit] = useState<DelayDisplayUnit>("ms");
  const [reference, setReference] = useState("auto");
  const [distances, setDistances] =
    useState<Record<string, string>>(INITIAL_DISTANCES);

  useEffect(() => {
    setDelayInput("");
    setConversionError(null);
  }, [channel]);

  const calculatorState: CalculatorState = {
    delayInput,
    setDelayInput,
    encodingModel,
    setEncodingModel,
    conversionError,
    setConversionError,
    temperature,
    setTemperature,
    distanceUnit,
    setDistanceUnit,
    outputUnit,
    setOutputUnit,
    reference,
    setReference,
    distances,
    setDistances,
  };

  return (
    <section className="page" aria-labelledby="time-alignment-heading">
      <div className="page-header">
        <p className="eyebrow">
          Read-only r31 time field · local proposed-delay calculator · local draft
        </p>
        <h1 id="time-alignment-heading">Time Alignment</h1>
        <p className="lede">
          Per-output time-alignment raw values from r31[4:6] with both documented
          INFERRED interpretations shown separately, plus a local proposed-delay
          calculator. Values from the calculator are local model inputs, not
          device values. Local draft edits are validated against the H3-tested
          policy set {"{0, 5, 10, 20}"} without clamping and are never written to
          any device.
        </p>
      </div>

      <section className="card" aria-labelledby="ta-channel-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">studio_read_channel · r31[4:6] read-only</p>
            <h2 id="ta-channel-heading">Channel selection</h2>
          </div>
          <span className="badge badge-readonly">Read-only</span>
        </div>
        <div className="channel-form">
          <ChannelSelector
            channel={channel}
            onChange={setChannel}
            labels={labels}
            disabled={state.status === "loading"}
            id="ta-channel-select"
          />
        </div>
        <ChannelLocalLabel channel={channel} labels={labels} />
      </section>

      {state.status === "loading" && <LoadingCard label="time-alignment r31" />}

      {state.status === "error" && (
        <ReadErrorPanel
          title="Time-alignment channel read unavailable"
          error={state.error}
          onRetry={retry}
          retryLabel="Retry time-alignment channel read"
        />
      )}

      {state.status === "ready" && (
        <TimeAlignmentContent
          data={state.data}
          channel={channel}
          draftEntry={drafts.entries[channel]}
          onSetDraft={(next, base, edit) =>
            drafts.setDraft(channel, next, base, edit)
          }
          onUndo={() => drafts.undo(channel)}
          onReset={() => drafts.reset(channel)}
          calc={calculatorState}
          onStage={(contribution) =>
            setContribution(channel, "time", contribution)
          }
        />
      )}
    </section>
  );
}

function TimeAlignmentContent({
  data,
  channel,
  draftEntry,
  onSetDraft,
  onUndo,
  onReset,
  calc,
  onStage,
}: {
  data: ChannelReadResponse;
  channel: string;
  draftEntry: { current: TimeRawDraft; history: TimeRawDraft[] } | undefined;
  onSetDraft: (
    next: TimeRawDraft,
    base: TimeRawDraft,
    edit?: { key: string; newSession?: boolean },
  ) => void;
  onUndo: () => void;
  onReset: () => void;
  calc: CalculatorState;
  onStage: (contribution: StageContribution) => void;
}) {
  const {
    delayInput,
    setDelayInput,
    encodingModel,
    setEncodingModel,
    conversionError,
    setConversionError,
    temperature,
    setTemperature,
    distanceUnit,
    setDistanceUnit,
    outputUnit,
    setOutputUnit,
    reference,
    setReference,
    distances,
    setDistances,
  } = calc;
  const { time, unknownBytes } = data.output;
  const baseDraft: TimeRawDraft = { rawText: String(time.raw) };
  const draft = draftEntry?.current ?? baseDraft;
  const dirty = draftEntry !== undefined && draft.rawText !== baseDraft.rawText;
  const canUndo = draftEntry !== undefined && draftEntry.history.length > 0;

  const rawValidation = validateTimeRawText(draft.rawText);
  const draftErrors = [...rawValidation.errors, ...rawValidation.policyErrors];
  const stageContribution = useMemo(
    () => buildTimeContribution(data, draft, dirty),
    [data, dirty, draft],
  );
  useEffect(() => {
    onStage(stageContribution);
  }, [onStage, stageContribution]);
  const draftValid = draftErrors.length === 0;
  const currentValidation = validateTimeRawText(baseDraft.rawText);

  const proposedRawHex =
    rawValidation.transportValid && rawValidation.raw !== null
      ? patchU16LeHex(data.output.rawHex, [
          { offset: 4, value: rawValidation.raw },
        ])
      : null;
  const preservedUnknown = selectBytesHex(data.output.rawHex, [6, 7]);
  const proposedUnknown = proposedRawHex
    ? selectBytesHex(proposedRawHex, [6, 7])
    : null;

  const draftCoreMs =
    rawValidation.raw !== null
      ? coreInferredDelayMsFromRaw(rawValidation.raw)
      : null;
  const draftDcpMs =
    rawValidation.raw !== null ? dcp680DelayMsFromRaw(rawValidation.raw) : null;
  const currentDcpDistanceCm = time.dcp680HypothesisMs * CM_PER_MS_AT_20C;

  const setDraftRaw = (raw: number) => {
    onSetDraft({ rawText: String(raw) }, baseDraft);
  };

  const convertDelayToDraft = () => {
    const parsed = parseFiniteNumber(delayInput, "Delay");
    if ("error" in parsed) {
      setConversionError(parsed.error);
      return;
    }
    const encoded = rawFromDelayMs(parsed.value, encodingModel);
    if ("error" in encoded) {
      setConversionError(encoded.error);
      return;
    }
    setConversionError(null);
    setDraftRaw(encoded.value);
  };

  const calculatorInputs: DelayCalculatorInputs = {
    distances,
    distanceUnit,
    outputUnit,
    temperatureC: temperature,
    reference,
    encodingModel,
  };
  const calculator = computeProposedDelays(CHANNELS, calculatorInputs);
  const speedDisplay =
    calculator.speedOfSoundMps !== null
      ? `${calculator.speedOfSoundMps.toFixed(3)} m/s`
      : "invalid temperature";
  const distanceUnitLabel = distanceUnit;

  const updateDistance = (target: string, value: string) => {
    setDistances((current) => ({ ...current, [target]: value }));
  };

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
        valid={draftValid}
        errors={dirty ? draftErrors : []}
        canUndo={canUndo}
        onUndo={onUndo}
        onReset={onReset}
        extraNotes={[
          "Local draft covers only the selected channel's r31[4:6] time word. Bytes 6..7 are UNKNOWN and preserved; no other channel is modified.",
          "Phase 1 r31 policy allows only raw {0, 5, 10, 20}; transport-valid u16 values outside the set are flagged and never clamped.",
        ]}
      />

      <section className="card" aria-labelledby="ta-current-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              {data.channel} · block {data.blockIndex} · r31 at offset{" "}
              {data.output.offset}
            </p>
            <h2 id="ta-current-heading">Current r31 time-alignment decode</h2>
          </div>
          <div className="tag-row">
            <span className="badge badge-neutral">Read-only JSON</span>
            <span className="badge badge-sim">Simulated</span>
          </div>
        </div>
        <dl className="kv-list kv-list--compact">
          <dt>Raw time word</dt>
          <dd>
            {time.raw} (0x{time.raw.toString(16).padStart(4, "0")}) ·{" "}
            {time.runtimeVerifiedValue
              ? "inside H3-tested runtime set"
              : "outside H3-tested safe set"} · tested raw values{" "}
            {time.testedSafeRawValues.join(", ")}{" "}
            <EvidenceChip
              field="functional"
              value={time.functionalEvidenceClass}
            />
          </dd>
          <dt>Core provisional delay</dt>
          <dd>
            {formatDelayValue(time.inferredDelayMs, "ms")} ms (
            {time.inferredDelayMs} ms full precision) ·{" "}
            {time.inferredDelaySeconds.toExponential(6)} s ·{" "}
            {time.inferredDelayUs.toFixed(2)} µs —{" "}
            <strong>INFERRED</strong> raw / 48000 s{" "}
            <EvidenceChip
              field="encoding"
              value={time.encodingEvidenceClass}
            />
          </dd>
          <dt>DCP680 hypothesis</dt>
          <dd>
            {time.dcp680Display} ({time.dcp680HypothesisMs} ms) · legacy
            confidence {time.dcp680LegacyConfidence}{" "}
            <EvidenceChip
              field="DCP680"
              value={time.dcp680EvidenceClass}
            />
          </dd>
          <dt>Distance hypothesis</dt>
          <dd>
            {formatDelayValue(currentDcpDistanceCm, "cm")} cm at 20 °C hypothesis
            (1 ms = 34.3 cm) — INFERRED hypothesis only, not measured or
            calibrated.
          </dd>
          <dt>Max delay</dt>
          <dd>
            <EvidenceChip
              field="max delay"
              value={time.maxDelayEvidenceClass}
            />{" "}
            UNKNOWN — no hardware max delay claim is made.
          </dd>
          <dt>Persistence</dt>
          <dd>
            <EvidenceChip
              field="persistence"
              value={time.persistenceEvidenceClass}
            />{" "}
            UNKNOWN — EEPROM persistence is not verified.
          </dd>
          <dt>r31 unknown bytes 6..7</dt>
          <dd>
            <span className="value-mono">{unknownBytes.hex}</span> (eq_on{" "}
            {unknownBytes.eqOnHex}, eq_preset {unknownBytes.eqPresetHex}) —{" "}
            <EvidenceChip
              field="r31[6]"
              value={unknownBytes.eqOnEvidenceClass}
            />{" "}
            <EvidenceChip
              field="r31[7]"
              value={unknownBytes.eqPresetEvidenceClass}
            />{" "}
            preserved, never editable.
          </dd>
          <dt>DCP680 hypothesis text</dt>
          <dd>{DCP680_HYPOTHESIS}</dd>
          <dt>Distance hypothesis</dt>
          <dd>{DISTANCE_HYPOTHESIS_NOTE}</dd>
        </dl>
        {!currentValidation.policyValid && (
          <div className="alert-panel" role="note">
            <p>
              <strong>Current read-only raw is outside policy:</strong>{" "}
              {currentValidation.policyErrors.join(" ")}
            </p>
          </div>
        )}
      </section>

      <section className="card" aria-labelledby="ta-draft-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              Local draft · r31[4:6] manual raw or model-converted delay
            </p>
            <h2 id="ta-draft-heading">
              Time-alignment draft for {channel}
            </h2>
          </div>
          <span className="badge badge-readonly">Local only</span>
        </div>

        <div className="peq-field-grid">
          <div className="peq-field">
            <label className="field-label" htmlFor="ta-raw-input">
              Draft time raw (u16, r31[4:6])
              <input
                id="ta-raw-input"
                className="text-input"
                type="number"
                inputMode="numeric"
                step={1}
                value={draft.rawText}
                aria-invalid={!draftValid ? "true" : undefined}
                aria-describedby={
                  !draftValid
                    ? "ta-raw-help ta-raw-error"
                    : "ta-raw-help"
                }
                onChange={(event) =>
                  onSetDraft({ rawText: event.target.value }, baseDraft, {
                    key: "time-raw",
                    newSession: event.target.value.trim().length === 0,
                  })
                }
              />
            </label>
            <p id="ta-raw-help" className="muted small">
              Transport range 0..=65535 (u16); Phase 1 r31 policy set{" "}
              {"{0, 5, 10, 20}"}. Current raw {time.raw}. No clamping.
            </p>
            {!draftValid && (
              <div id="ta-raw-error" className="field-error">
                {draftErrors.map((error) => (
                  <p key={error}>{error}</p>
                ))}
              </div>
            )}
            <div className="tag-row chip-row">
              <span className={policyBadge(rawValidation.transportValid, rawValidation.policyValid).className}>
                {policyBadge(rawValidation.transportValid, rawValidation.policyValid).label}
              </span>
              <span className="tag">
                policy-valid values: {TIME_ALIGNMENT_VERIFIED_RAW_VALUES.join(", ")}
              </span>
            </div>
          </div>

          <div className="peq-field">
            <label className="field-label" htmlFor="ta-encoding-model">
              Draft raw encoding model (INFERRED)
              <select
                id="ta-encoding-model"
                className="select"
                value={encodingModel}
                onChange={(event) =>
                  setEncodingModel(event.target.value as TimeEncodingModel)
                }
              >
                <option value="core48k">
                  {TIME_ENCODING_MODEL_LABELS.core48k}
                </option>
                <option value="dcp680">
                  {TIME_ENCODING_MODEL_LABELS.dcp680}
                </option>
              </select>
            </label>
            <p className="muted small">
              {encodingModel === "core48k"
                ? CORE_48K_MODEL_NOTE
                : DCP680_MODEL_NOTE}
            </p>
            <p className="muted small">{DELAY_ROUNDING_RULE}</p>
          </div>
        </div>

        <dl className="kv-list kv-list--compact">
          <dt>Draft derived values</dt>
          <dd>
            {rawValidation.raw !== null && draftCoreMs !== null && draftDcpMs !== null
              ? `raw ${rawValidation.raw} → Core 48 kHz ${formatDelayValue(draftCoreMs, "ms")} ms (INFERRED) · DCP680 hypothesis ${formatDelayValue(draftDcpMs, "ms")} ms / ${formatDelayValue(draftDcpMs * CM_PER_MS_AT_20C, "cm")} cm (INFERRED hypothesis) · policy ${isPolicyVerifiedTimeRaw(rawValidation.raw) ? "inside {0, 5, 10, 20}" : "outside {0, 5, 10, 20} — not valid for apply"}`
              : "Enter a valid u16 raw value to see derived model values."}
          </dd>
          <dt>Current r31 hex</dt>
          <dd className="value-mono">{data.output.rawHex}</dd>
          <dt>Proposed r31 hex (local)</dt>
          <dd className="value-mono">
            {proposedRawHex ??
              "unavailable while draft raw is invalid"}
          </dd>
          <dt>Preserved bytes 0..3 and 6..7</dt>
          <dd>
            Unknown bytes 6..7: <span className="value-mono">{preservedUnknown ?? "n/a"}</span>{" "}
            → <span className="value-mono">{proposedUnknown ?? "unchanged"}</span>{" "}
            (never edited)
          </dd>
        </dl>

        <div className="diff-panel" aria-label="Draft delay to raw conversion">
          <h3>Convert a local delay to draft raw (INFERRED model)</h3>
          <div className="channel-form">
            <label className="field-label" htmlFor="ta-delay-input">
              Delay (ms)
              <input
                id="ta-delay-input"
                className="text-input"
                type="number"
                inputMode="decimal"
                step={0.001}
                value={delayInput}
                onChange={(event) => setDelayInput(event.target.value)}
              />
            </label>
            <button
              type="button"
              className="button"
              onClick={convertDelayToDraft}
            >
              Convert delay to draft raw
            </button>
          </div>
          <p className="muted small">
            Uses {TIME_ENCODING_MODEL_LABELS[encodingModel]}. The converted raw is
            model-derived, not a device value; out-of-range conversion is
            rejected and out-of-policy raw is flagged, never clamped.
          </p>
          {conversionError && (
            <div className="alert-panel" role="alert">
              <p>{conversionError}</p>
            </div>
          )}
        </div>
      </section>

      <section className="card" aria-labelledby="ta-calculator-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              Local model · not device values · {DELAY_CALCULATOR_NOTE}
            </p>
            <h2 id="ta-calculator-heading">Proposed-delay calculator</h2>
          </div>
          <span className="badge badge-neutral">Local model</span>
        </div>

        <div className="callout-note">
          <p>
            <strong>Local model — not device values.</strong> delay =
            (reference_distance − speaker_distance) / speed_of_sound. Default
            reference is the farthest speaker (ties → lowest H-number); an
            explicit reference output can be selected. Formula:{" "}
            {SPEED_OF_SOUND_FORMULA}. At {temperature || "?"} °C:{" "}
            <strong>{speedDisplay}</strong>.
          </p>
          <p className="small">{DELAY_ROUNDING_RULE}</p>
        </div>

        <div className="ta-calculator-controls">
          <label className="field-label" htmlFor="ta-temp-input">
            Ambient temperature (°C)
            <input
              id="ta-temp-input"
              className="text-input"
              type="number"
              inputMode="decimal"
              step={0.5}
              value={temperature}
              onChange={(event) => setTemperature(event.target.value)}
            />
          </label>
          <label className="field-label" htmlFor="ta-distance-unit">
            Distance input unit
            <select
              id="ta-distance-unit"
              className="select"
              value={distanceUnit}
              onChange={(event) =>
                setDistanceUnit(event.target.value as DistanceUnit)
              }
            >
              <option value="cm">cm</option>
              <option value="in">in</option>
            </select>
          </label>
          <label className="field-label" htmlFor="ta-output-unit">
            Delay result unit
            <select
              id="ta-output-unit"
              className="select"
              value={outputUnit}
              onChange={(event) =>
                setOutputUnit(event.target.value as DelayDisplayUnit)
              }
            >
              <option value="ms">ms</option>
              <option value="cm">cm</option>
              <option value="in">in</option>
            </select>
          </label>
          <label className="field-label" htmlFor="ta-reference-select">
            Reference output
            <select
              id="ta-reference-select"
              className="select"
              value={reference}
              onChange={(event) => setReference(event.target.value)}
            >
              <option value="auto">Farthest speaker (auto)</option>
              {CHANNELS.map((item) => (
                <option key={item} value={item}>
                  {item} (explicit reference)
                </option>
              ))}
            </select>
          </label>
        </div>

        <fieldset className="ta-distance-fieldset">
          <legend>
            Local model distances ({distanceUnitLabel}) — not device values
          </legend>
          <div className="ta-distance-grid">
            {CHANNELS.map((item) => {
              const inputId = `ta-distance-${item}`;
              return (
                <label
                  key={item}
                  className="field-label"
                  htmlFor={inputId}
                >
                  Distance for {item} ({distanceUnitLabel})
                  <input
                    id={inputId}
                    className="text-input"
                    type="number"
                    inputMode="decimal"
                    step={distanceUnit === "cm" ? 0.1 : 0.01}
                    value={distances[item] ?? ""}
                    onChange={(event) =>
                      updateDistance(item, event.target.value)
                    }
                  />
                </label>
              );
            })}
          </div>
        </fieldset>

        {calculator.errors.length > 0 && (
          <div className="alert-panel" role="alert">
            <p>
              <strong>Calculator inputs need attention:</strong>
            </p>
            <ul className="bullet-list">
              {calculator.errors.map((error) => (
                <li key={error}>{error}</li>
              ))}
            </ul>
          </div>
        )}

        <p className="muted small" role="note" aria-label="Calculator reference summary">
          Reference mode: {calculator.referenceMode === "auto" ? "farthest speaker (auto)" : "explicit output"}{" "}
          {calculator.referenceChannel ? `· reference output ${calculator.referenceChannel}` : ""}{" "}
          · derived raw encoding model: {TIME_ENCODING_MODEL_LABELS[encodingModel]}.
          Values marked out of policy are shown and refused for apply — never
          clamped.
        </p>

        <ul className="ta-result-grid" aria-label="Proposed delay results per output">
          {calculator.rows.map((row) => {
            const isReference =
              row.channel === calculator.referenceChannel &&
              row.delaySeconds === 0;
            const outOfPolicy =
              row.outOfPolicyReasons.length > 0 ||
              row.rawOutOfPolicyReason !== null ||
              !row.policyValidForApply;
            return (
              <li
                key={row.channel}
                className={
                  row.channel === channel
                    ? "ta-result-card ta-result-card--selected"
                    : "ta-result-card"
                }
                aria-label={`Proposed delay for ${row.channel}`}
              >
                <div className="ta-result-head">
                  <h3>{row.channel}</h3>
                  <div className="tag-row">
                    {row.channel === channel && (
                      <span className="tag">selected channel</span>
                    )}
                    {isReference && <span className="tag">reference</span>}
                    <span
                      className={
                        outOfPolicy
                          ? "badge badge-danger"
                          : "badge badge-readonly"
                      }
                    >
                      {outOfPolicy ? "Out of policy" : "Policy-valid candidate"}
                    </span>
                  </div>
                </div>
                <dl className="kv-list kv-list--compact">
                  <dt>Distance</dt>
                  <dd>
                    {row.distanceMeters !== null
                      ? `${formatDelayValue(
                          distanceUnit === "cm"
                            ? row.distanceMeters * 100
                            : (row.distanceMeters * 100) / 2.54,
                          distanceUnit,
                        )} ${distanceUnit}`
                      : "n/a"}
                  </dd>
                  <dt>Proposed delay</dt>
                  <dd>
                    {row.delaySeconds !== null
                      ? `${row.displayText} ${outputUnit}`
                      : "n/a"}
                    {row.outOfPolicyReasons.map((reason) => (
                      <span key={reason} className="field-error ta-policy-reason">
                        {reason}
                      </span>
                    ))}
                  </dd>
                  <dt>Derived raw</dt>
                  <dd>
                    {row.derivedRaw !== null
                      ? `${row.derivedRaw} (${encodingModel === "core48k" ? "Core 48 kHz" : "DCP680 hypothesis"})`
                      : "none"}
                    {row.rawOutOfPolicyReason && (
                      <span className="field-error ta-policy-reason">
                        {row.rawOutOfPolicyReason}
                      </span>
                    )}
                  </dd>
                  <dt>H3-tested policy</dt>
                  <dd>
                    {row.policyValidForApply
                      ? `raw in tested set {${TIME_ALIGNMENT_VERIFIED_RAW_VALUES.join(", ")}} (local model only)`
                      : "not valid for apply (flagged, not clamped)"}
                  </dd>
                </dl>
                {row.channel === channel && (
                  <div className="actions">
                    <button
                      type="button"
                      className="button"
                      disabled={row.derivedRaw === null}
                      onClick={() => {
                        if (row.derivedRaw !== null) {
                          setDraftRaw(row.derivedRaw);
                        }
                      }}
                    >
                      Use {row.channel} derived raw as local draft (local only)
                    </button>
                  </div>
                )}
              </li>
            );
          })}
        </ul>
        <p className="muted small">
          Only the selected channel has a local draft editor; applying a
          calculator-derived raw fills that selected channel's local draft only
          and never modifies other channels or any device.
        </p>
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
