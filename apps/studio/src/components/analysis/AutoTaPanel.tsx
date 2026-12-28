import { useEffect, useMemo, useRef, useState } from "react";
import type { FormEvent, KeyboardEvent } from "react";
import {
  normalizeStudioError,
  type StudioBackendClient,
} from "../../api/client";
import type {
  AutoTaAcousticRequest,
  AutoTaAcousticResponse,
  AutoTaManualRequest,
  AutoTaManualResponse,
  MeasurementSummaryDto,
  RawDelayMappingSummaryDto,
  StudioError,
} from "../../api/types";
import {
  AnalysisErrorPanel,
  AnalysisExports,
  AnalysisNotes,
  ProposalPolicyBadges,
  RefusalPanel,
  TechnicalDetails,
} from "./AnalysisShared";
import {
  MAX_ACOUSTIC_CHANNELS,
  MAX_ACOUSTIC_REPEATS_PER_CHANNEL,
  MAX_MANUAL_TA_CHANNELS,
  formatFixed,
  formatNumber,
  parseFiniteNumberInput,
} from "./analysisUtils";

type AutoTaSection = "manual" | "acoustic";

type ManualResultState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "ready"; response: AutoTaManualResponse }
  | { status: "error"; error: StudioError };

type AcousticResultState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "ready"; response: AutoTaAcousticResponse }
  | { status: "error"; error: StudioError };

interface ManualRow {
  id: string;
  channel: string;
  distance: string;
}

interface AcousticRow {
  id: string;
  label: string;
  measurementIds: string[];
  declaredSnr: string;
}

const POLICY_SET_LABEL = "{0, 5, 10, 20}";

export function AutoTaPanel({
  client,
  measurements,
}: {
  client: StudioBackendClient;
  measurements: MeasurementSummaryDto[];
}) {
  const [section, setSection] = useState<AutoTaSection>("manual");
  const [mountedSections, setMountedSections] = useState<
    Record<AutoTaSection, boolean>
  >({ manual: true, acoustic: false });
  const activateSection = (next: AutoTaSection) => {
    setSection(next);
    setMountedSections((current) =>
      current[next] ? current : { ...current, [next]: true },
    );
  };
  const [tabFocus, setTabFocus] = useState(0);
  const tabRefs = useRef<Array<HTMLButtonElement | null>>([]);

  const onTabKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (
      !["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)
    ) {
      return;
    }
    event.preventDefault();
    const next =
      event.key === "Home"
        ? 0
        : event.key === "End"
          ? 1
          : tabFocus === 0
            ? 1
            : 0;
    setTabFocus(next);
    activateSection(next === 0 ? "manual" : "acoustic");
    tabRefs.current[next]?.focus();
  };

  return (
    <div className="analysis-stack">
      <div className="analysis-section-tabs">
        <div
          className="analysis-subtabs"
          role="tablist"
          aria-label="Auto TA sections"
        >
          <button
            ref={(element) => {
              tabRefs.current[0] = element;
            }}
            id="auto-ta-tab-manual"
            type="button"
            role="tab"
            className="analysis-tab"
            aria-selected={section === "manual"}
            aria-controls="auto-ta-panel-manual"
            tabIndex={section === "manual" ? 0 : -1}
            onClick={() => {
              setTabFocus(0);
              activateSection("manual");
            }}
            onKeyDown={onTabKeyDown}
          >
            Manual calculator
          </button>
          <button
            ref={(element) => {
              tabRefs.current[1] = element;
            }}
            id="auto-ta-tab-acoustic"
            type="button"
            role="tab"
            className="analysis-tab"
            aria-selected={section === "acoustic"}
            aria-controls="auto-ta-panel-acoustic"
            tabIndex={section === "acoustic" ? 0 : -1}
            onClick={() => {
              setTabFocus(1);
              activateSection("acoustic");
            }}
            onKeyDown={onTabKeyDown}
          >
            Acoustic estimator
          </button>
        </div>
      </div>
      <div
        id="auto-ta-panel-manual"
        role="tabpanel"
        aria-labelledby="auto-ta-tab-manual"
        hidden={section !== "manual"}
        tabIndex={0}
      >
        {mountedSections.manual && (
          <ManualTaSection client={client} measurements={measurements} />
        )}
      </div>
      <div
        id="auto-ta-panel-acoustic"
        role="tabpanel"
        aria-labelledby="auto-ta-tab-acoustic"
        hidden={section !== "acoustic"}
        tabIndex={0}
      >
        {mountedSections.acoustic && (
          <AcousticTaSection client={client} measurements={measurements} />
        )}
      </div>
    </div>
  );
}

function ManualTaSection({
  client,
  measurements,
}: {
  client: StudioBackendClient;
  measurements: MeasurementSummaryDto[];
}) {
  const [rows, setRows] = useState<ManualRow[]>([
    { id: "manual-row-1", channel: "H1", distance: "300" },
    { id: "manual-row-2", channel: "H2", distance: "100" },
  ]);
  const [nextRowId, setNextRowId] = useState(3);
  const [distanceUnit, setDistanceUnit] = useState<"cm" | "in">("cm");
  const [displayUnit, setDisplayUnit] = useState<"ms" | "cm" | "in">("ms");
  const [temperatureText, setTemperatureText] = useState("20");
  const [reference, setReference] = useState("auto_farthest");
  const [encodingModel, setEncodingModel] = useState<"core48k" | "dcp680">(
    "core48k",
  );
  const [msDecimalsText, setMsDecimalsText] = useState("3");
  const [distanceDecimalsText, setDistanceDecimalsText] = useState("2");
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({});
  const [result, setResult] = useState<ManualResultState>({ status: "idle" });
  const seqRef = useRef(0);

  useEffect(
    () => () => {
      seqRef.current += 1;
    },
    [],
  );

  const busy = result.status === "loading";

  const updateRow = (id: string, field: "channel" | "distance", value: string) => {
    setRows((current) =>
      current.map((row) => (row.id === id ? { ...row, [field]: value } : row)),
    );
  };

  const addRow = () => {
    const used = new Set(rows.map((row) => row.channel.trim().toUpperCase()));
    let label = "";
    for (let index = 1; index <= 10; index += 1) {
      if (!used.has(`H${index}`)) {
        label = `H${index}`;
        break;
      }
    }
    if (!label) {
      label = `CH${rows.length + 1}`;
    }
    const id = `manual-row-${nextRowId}`;
    setNextRowId((current) => current + 1);
    setRows((current) => [...current, { id, channel: label, distance: "" }]);
  };

  const removeRow = (id: string) => {
    const removed = rows.find((row) => row.id === id);
    if (
      removed &&
      reference !== "auto_farthest" &&
      removed.channel.trim() === reference
    ) {
      setReference("auto_farthest");
    }
    setRows((current) => current.filter((row) => row.id !== id));
  };

  const referenceOptions = useMemo(() => {
    const labels: string[] = [];
    for (const row of rows) {
      const label = row.channel.trim();
      if (label && !labels.includes(label)) {
        labels.push(label);
      }
    }
    return labels;
  }, [rows]);

  const effectiveReference =
    reference === "auto_farthest" || referenceOptions.includes(reference)
      ? reference
      : "auto_farthest";

  const buildRequest = ():
    | { request: AutoTaManualRequest; errors: Record<string, string> }
    | { request: null; errors: Record<string, string> } => {
    const errors: Record<string, string> = {};
    if (rows.length === 0) {
      errors.rows = "Add at least one channel row.";
    }
    if (rows.length > MAX_MANUAL_TA_CHANNELS) {
      errors.rows = `Manual Auto TA accepts at most ${MAX_MANUAL_TA_CHANNELS} channel rows.`;
    }
    const seen = new Set<string>();
    const channels: Array<{ channel: string; distance: number }> = [];
    for (const [index, row] of rows.entries()) {
      const channel = row.channel.trim();
      if (!channel) {
        errors[`channel-${row.id}`] =
          `Row ${index + 1}: channel label must be non-empty.`;
      } else if (seen.has(channel)) {
        errors[`channel-${row.id}`] =
          `Duplicate channel label "${channel}".`;
      } else {
        seen.add(channel);
      }
      const distance = parseFiniteNumberInput(row.distance);
      if (!distance.valid || distance.value === null) {
        errors[`distance-${row.id}`] = distance.empty
          ? `Row ${index + 1}: distance is required.`
          : `Row ${index + 1}: distance must be a finite number.`;
      } else if (channel) {
        channels.push({ channel, distance: distance.value });
      }
    }
    const temperature = parseFiniteNumberInput(temperatureText);
    if (!temperature.valid || temperature.value === null) {
      errors.temperature =
        "Temperature must be a finite number in °C (e.g. 20).";
    }
    const msDecimals = parseFiniteNumberInput(msDecimalsText);
    if (
      !msDecimals.valid ||
      msDecimals.value === null ||
      !Number.isInteger(msDecimals.value) ||
      msDecimals.value < 0 ||
      msDecimals.value > 9
    ) {
      errors.msDecimals =
        "ms display decimals must be an integer from 0 to 9.";
    }
    const distanceDecimals = parseFiniteNumberInput(distanceDecimalsText);
    if (
      !distanceDecimals.valid ||
      distanceDecimals.value === null ||
      !Number.isInteger(distanceDecimals.value) ||
      distanceDecimals.value < 0 ||
      distanceDecimals.value > 9
    ) {
      errors.distanceDecimals =
        "Distance display decimals must be an integer from 0 to 9.";
    }
    if (Object.keys(errors).length > 0) {
      return { request: null, errors };
    }
    return {
      errors: {},
      request: {
        channels,
        distanceUnit,
        displayUnit,
        temperatureC: temperature.value as number,
        reference: effectiveReference,
        encodingModel,
        rounding: {
          msDecimals: msDecimals.value as number,
          distanceDecimals: distanceDecimals.value as number,
        },
      },
    };
  };

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const built = buildRequest();
    setFieldErrors(built.errors);
    if (built.request === null) {
      return;
    }
    const seq = ++seqRef.current;
    setResult({ status: "loading" });
    void client.autoTaManual(built.request).then(
      (response) => {
        if (seq !== seqRef.current) {
          return;
        }
        setResult({ status: "ready", response });
      },
      (error: unknown) => {
        if (seq !== seqRef.current) {
          return;
        }
        setResult({ status: "error", error: normalizeStudioError(error) });
      },
    );
  };

  return (
    <div className="analysis-stack">
      <section className="card" aria-labelledby="manual-ta-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              studio_auto_ta_manual · distance geometry only · offline proposal
            </p>
            <h2 id="manual-ta-heading">Manual distance delay calculator</h2>
          </div>
          <span className="badge badge-readonly">Proposal only</span>
        </div>
        <p className="muted small">
          Uses the nominal ideal-gas model c(T) = 343.0 × √((273.15 + T) /
          293.15) m/s (343.0 m/s at 20 °C). Electronic delay, acoustic arrival
          and crossover-related group delay are separate quantities; crossover
          group delay is not modeled. Mapping is{" "}
          <span className="badge badge-neutral">INFERRED</span>; the H3
          runtime-verified write policy set is {POLICY_SET_LABEL} only. No
          values are clamped or applied.
        </p>
        <p className="callout-note">
          Default distances below are <strong>synthetic example inputs</strong>{" "}
          (300 cm / 100 cm) for offline demonstration — they are not measured
          positions or device data. Edit or add rows for your geometry.
        </p>

        <form onSubmit={submit} noValidate>
          <fieldset className="analysis-fieldset">
            <legend>Channel distances ({distanceUnit})</legend>
            <div
              className="table-scroll"
              role="region"
              aria-label="Per-channel speaker distances"
              tabIndex={0}
            >
              <table className="data-table manual-ta-table">
                <caption>
                  Per-channel speaker distances and channel labels (editable
                  rows)
                </caption>
                <thead>
                  <tr>
                    <th scope="col">Channel label</th>
                    <th scope="col">Distance ({distanceUnit})</th>
                    <th scope="col">Action</th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((row, index) => (
                    <tr key={row.id}>
                      <td>
                        <input
                          className="text-input"
                          type="text"
                          aria-label={`Row ${index + 1} channel label`}
                          value={row.channel}
                          onChange={(event) =>
                            updateRow(row.id, "channel", event.target.value)
                          }
                          disabled={busy}
                          aria-invalid={Boolean(fieldErrors[`channel-${row.id}`])}
                        />
                        {fieldErrors[`channel-${row.id}`] && (
                          <p className="field-error" role="alert">
                            {fieldErrors[`channel-${row.id}`]}
                          </p>
                        )}
                      </td>
                      <td>
                        <input
                          className="text-input"
                          type="text"
                          inputMode="decimal"
                          aria-label={`Row ${index + 1} distance (${distanceUnit})`}
                          value={row.distance}
                          onChange={(event) =>
                            updateRow(row.id, "distance", event.target.value)
                          }
                          disabled={busy}
                          aria-invalid={Boolean(
                            fieldErrors[`distance-${row.id}`],
                          )}
                        />
                        {fieldErrors[`distance-${row.id}`] && (
                          <p className="field-error" role="alert">
                            {fieldErrors[`distance-${row.id}`]}
                          </p>
                        )}
                      </td>
                      <td>
                        <button
                          type="button"
                          className="button button--danger"
                          onClick={() => removeRow(row.id)}
                          disabled={busy || rows.length <= 1}
                        >
                          Remove
                          <span className="visually-hidden">
                            {" "}
                            row {index + 1} ({row.channel || "unlabeled"})
                          </span>
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            {fieldErrors.rows && (
              <p className="field-error" role="alert">
                {fieldErrors.rows}
              </p>
            )}
            <p className="muted small">
              {rows.length} / {MAX_MANUAL_TA_CHANNELS} channel rows (bridge
              cap). Rows are local geometry inputs only.
            </p>
            <div className="actions">
              <button
                type="button"
                className="button"
                onClick={addRow}
                disabled={busy || rows.length >= MAX_MANUAL_TA_CHANNELS}
              >
                Add channel row
              </button>
            </div>
          </fieldset>

          <div className="analysis-field-grid analysis-field-grid--3">
            <label className="field-label" htmlFor="manual-ta-distance-unit">
              Distance unit
              <select
                id="manual-ta-distance-unit"
                className="select"
                value={distanceUnit}
                onChange={(event) =>
                  setDistanceUnit(event.target.value as "cm" | "in")
                }
                disabled={busy}
              >
                <option value="cm">cm</option>
                <option value="in">in</option>
              </select>
            </label>
            <label className="field-label" htmlFor="manual-ta-display-unit">
              Display unit
              <select
                id="manual-ta-display-unit"
                className="select"
                value={displayUnit}
                onChange={(event) =>
                  setDisplayUnit(event.target.value as "ms" | "cm" | "in")
                }
                disabled={busy}
              >
                <option value="ms">ms</option>
                <option value="cm">cm</option>
                <option value="in">in</option>
              </select>
            </label>
            <label className="field-label" htmlFor="manual-ta-temperature">
              Temperature (°C)
              <input
                id="manual-ta-temperature"
                className="text-input"
                type="text"
                inputMode="decimal"
                value={temperatureText}
                onChange={(event) => setTemperatureText(event.target.value)}
                disabled={busy}
                aria-invalid={Boolean(fieldErrors.temperature)}
              />
            </label>
            <label className="field-label" htmlFor="manual-ta-reference">
              Reference channel
              <select
                id="manual-ta-reference"
                className="select"
                value={effectiveReference}
                onChange={(event) => setReference(event.target.value)}
                disabled={busy}
              >
                <option value="auto_farthest">
                  auto_farthest (farthest speaker, earliest tie-break)
                </option>
                {referenceOptions.map((label) => (
                  <option key={label} value={label}>
                    explicit: {label}
                  </option>
                ))}
              </select>
            </label>
            <label className="field-label" htmlFor="manual-ta-encoding">
              Encoding model (INFERRED)
              <select
                id="manual-ta-encoding"
                className="select"
                value={encodingModel}
                onChange={(event) =>
                  setEncodingModel(event.target.value as "core48k" | "dcp680")
                }
                disabled={busy}
              >
                <option value="core48k">core48k — Core 48 kHz (INFERRED)</option>
                <option value="dcp680">
                  dcp680 — DCP680 formatter hypothesis (INFERRED)
                </option>
              </select>
            </label>
            <label className="field-label" htmlFor="manual-ta-ms-decimals">
              ms display decimals
              <input
                id="manual-ta-ms-decimals"
                className="text-input"
                type="text"
                inputMode="numeric"
                value={msDecimalsText}
                onChange={(event) => setMsDecimalsText(event.target.value)}
                disabled={busy}
                aria-invalid={Boolean(fieldErrors.msDecimals)}
              />
            </label>
            <label
              className="field-label"
              htmlFor="manual-ta-distance-decimals"
            >
              Distance display decimals
              <input
                id="manual-ta-distance-decimals"
                className="text-input"
                type="text"
                inputMode="numeric"
                value={distanceDecimalsText}
                onChange={(event) =>
                  setDistanceDecimalsText(event.target.value)
                }
                disabled={busy}
                aria-invalid={Boolean(fieldErrors.distanceDecimals)}
              />
            </label>
          </div>
          {fieldErrors.temperature && (
            <p className="field-error" role="alert">
              {fieldErrors.temperature}
            </p>
          )}
          {fieldErrors.msDecimals && (
            <p className="field-error" role="alert">
              {fieldErrors.msDecimals}
            </p>
          )}
          {fieldErrors.distanceDecimals && (
            <p className="field-error" role="alert">
              {fieldErrors.distanceDecimals}
            </p>
          )}
          <p className="muted small">
            {measurements.length} imported measurement
            {measurements.length === 1 ? "" : "s"} in this session are not used
            by the manual geometric calculator (distance inputs only).
          </p>

          <div className="actions">
            <button
              type="submit"
              className="button button--primary"
              disabled={busy}
            >
              {busy
                ? "Calculating manual Auto TA…"
                : "Calculate manual Auto TA (proposal only — no device writes)"}
            </button>
          </div>
          <p className="muted small">
            No device read/write, scheduling or apply command runs. Raw
            candidates outside the H3-verified set {POLICY_SET_LABEL} remain
            visible and are flagged, never clamped.
          </p>
        </form>
      </section>

      {result.status === "loading" && (
        <section
          className="card status-card"
          role="status"
          aria-live="polite"
          aria-label="Manual Auto TA request in progress"
        >
          <span className="spinner" aria-hidden="true" />
          <div>
            <h2>Calculating nominal manual Auto TA proposal…</h2>
            <p className="muted small">
              Pure geometry model; zero device writes.
            </p>
          </div>
        </section>
      )}

      {result.status === "error" && (
        <section className="card" aria-label="Manual Auto TA request error">
          <AnalysisErrorPanel
            title="Manual Auto TA request failed"
            error={result.error}
            note="No proposal was created and nothing was written."
          />
        </section>
      )}

      {result.status === "ready" && (
        <ManualTaOutcome response={result.response} />
      )}
    </div>
  );
}

function RawMappingSummary({
  label,
  mapping,
  selected = false,
}: {
  label: string;
  mapping: RawDelayMappingSummaryDto;
  selected?: boolean;
}) {
  return (
    <div className="ta-raw-block">
      <h5>
        {label}: <code>{mapping.model}</code>{" "}
        <span className="badge badge-neutral">{mapping.evidenceLabel}</span>
        {selected && (
          <>
            {" "}
            <span className="badge badge-readonly">Selected for proposal</span>
          </>
        )}
      </h5>
      <p className="muted small">{mapping.modelLabel}</p>
      <dl className="kv-list kv-list--compact">
        <dt>Candidate raw (unclamped)</dt>
        <dd>{formatNumber(mapping.candidateRaw, 3)}</dd>
        <dt>Transport raw</dt>
        <dd>
          {mapping.raw === null ? "unrepresentable" : mapping.raw} ·
          rawInTransportRange: {String(mapping.rawInTransportRange)}
        </dd>
        <dt>Decoded delay</dt>
        <dd>
          {formatFixed(mapping.decodedDelayMs, 4)} ms · quantization{" "}
          {formatFixed(mapping.quantizationErrorMs, 4)} ms
        </dd>
        <dt>Policy</dt>
        <dd>
          inVerifiedPolicySet: {String(mapping.inVerifiedPolicySet)} ·
          applyPolicyValid: {String(mapping.applyPolicyValid)}
        </dd>
      </dl>
      {mapping.issues.length > 0 && (
        <ul className="bullet-list" aria-label={`${label} policy issues`}>
          {mapping.issues.map((issue, index) => (
            <li key={`${index}-${issue}`}>{issue}</li>
          ))}
        </ul>
      )}
    </div>
  );
}

function channelPolicyIssueList(
  issues: string[],
  selectedIssues: string[],
): string[] {
  return Array.from(new Set([...issues, ...selectedIssues]));
}

function ManualTaOutcome({ response }: { response: AutoTaManualResponse }) {
  const { summary } = response;
  if (response.status === "refused" || !summary) {
    const reasons =
      response.refusalReasons.length > 0
        ? response.refusalReasons
        : response.refusal?.reasons ?? [];
    return (
      <section className="card" aria-label="Manual Auto TA refused outcome">
        <ProposalPolicyBadges />
        <RefusalPanel
          title="Manual Auto TA refused — no proposal created"
          reasons={reasons}
          policyNote={response.refusal?.policyNote}
          proposalCreated={response.refusal?.proposalCreated}
          hardwareWriteAttempted={
            response.refusal?.hardwareWriteAttempted
          }
          autoApply={response.refusal?.autoApply}
          extra={
            <>
              <AnalysisExports
                title="Refusal exports (returned strings only)"
                items={[
                  {
                    key: "refusalJson",
                    label: "Refusal JSON",
                    filename: "auto-ta-manual-refusal.json",
                    mimeType: "application/json",
                    content: response.refusalJson,
                  },
                  {
                    key: "exportCsv",
                    label: "Refusal CSV",
                    filename: "auto-ta-manual-refusal.csv",
                    mimeType: "text/csv",
                    content: response.exportCsv,
                  },
                ]}
                note="Invalid inputs are refused, not clamped; no proposal values exist. Copy/download runs in the browser; no backend file write."
              />
              <AnalysisNotes
                warnings={response.warnings}
                limitations={response.limitations}
              />
            </>
          }
        />
      </section>
    );
  }

  return (
    <section
      className="card result-panel result-panel--ok"
      aria-labelledby="manual-ta-result-heading"
    >
      <div className="result-head">
        <div>
          <p className="card-kicker">
            Manual Auto TA outcome · nominal geometric model · not applied
          </p>
          <h2 id="manual-ta-result-heading">Manual Auto TA proposal</h2>
        </div>
        <span className="badge badge-readonly">Proposal only</span>
      </div>
      <ProposalPolicyBadges />
      <p className="callout-note">
        <strong>Proposal only — not applied.</strong> Delay values are a local
        geometric model proposal (mapping INFERRED), not a device read/write,
        not scheduled and not DSP-verified. H3 runtime-verified raw policy set:{" "}
        {POLICY_SET_LABEL}; out-of-policy candidates are flagged and never
        clamped.
      </p>
      <dl className="kv-list kv-list--compact">
        <dt>Reference</dt>
        <dd>
          {summary.referenceChannel} ({summary.referenceMode}) ·{" "}
          {formatNumber(summary.referenceDistanceM, 3)} m
        </dd>
        <dt>Speed of sound</dt>
        <dd>
          c(T) = {formatNumber(summary.speedOfSoundMps, 3)} m/s at{" "}
          {formatNumber(summary.temperatureC, 2)} °C (ideal-gas model anchored
          to 343.0 m/s at 20 °C; inferred assumption)
        </dd>
        <dt>Units / rounding</dt>
        <dd>
          input {summary.distanceUnit} · display {summary.displayUnit} ·
          rounding ms {summary.rounding.msDecimals} / distance{" "}
          {summary.rounding.distanceDecimals} (presentation only)
        </dd>
        <dt>Encoding model</dt>
        <dd>
          {summary.encodingModel === "core48k"
            ? "Core 48 kHz"
            : summary.encodingModel === "dcp680"
              ? "DCP680 formatter hypothesis"
              : summary.encodingModel}{" "}
          (INFERRED) · verified policy set {POLICY_SET_LABEL}
        </dd>
        <dt>Apply policy</dt>
        <dd>
          {summary.allChannelsApplyPolicyValid ? (
            <span className="badge badge-readonly">
              All channels policy-valid (not applied)
            </span>
          ) : (
            <span className="badge badge-danger">
              Out-of-policy candidate present — not apply-ready, not clamped
            </span>
          )}
        </dd>
        <dt>Proposal safety</dt>
        <dd>
          Proposal only · no auto-apply · hardware gate required · not measured
          before/after · not DSP-verified · not hardware-validated
        </dd>
      </dl>
      <TechnicalDetails summary="Technical details (raw flags & model codes)">
        <dl className="kv-list kv-list--compact">
          <dt>Flags</dt>
          <dd>
            proposalOnly: {String(summary.flags.proposalOnly)} · autoApply:{" "}
            {String(summary.flags.autoApply)} · hardwareGateRequired:{" "}
            {String(summary.flags.hardwareGateRequired)} ·
            measuredBeforeAfter: {String(summary.flags.measuredBeforeAfter)} ·
            dspEffectVerified: {String(summary.flags.dspEffectVerified)} ·
            hardwareValidated: {String(summary.flags.hardwareValidated)} ·
            model: <code>{summary.flags.modelLabel}</code>
          </dd>
          <dt>Encoding model (raw)</dt>
          <dd>
            <code>{summary.encodingModel}</code>
          </dd>
        </dl>
      </TechnicalDetails>

      <h3>Per-channel proposal ({summary.channels.length})</h3>
      <ul className="ta-result-grid">
        {summary.channels.map((channel) => (
          <li key={channel.channel}>
            <article
              className={
                channel.applyPolicyValid
                  ? "ta-result-card"
                  : "ta-result-card ta-result-card--invalid"
              }
              aria-labelledby={`manual-row-${channel.channel}`}
            >
              <div className="ta-result-head">
                <h4 id={`manual-row-${channel.channel}`}>
                  {channel.channel}{" "}
                  {channel.isReference && (
                    <span className="badge badge-readonly">Reference</span>
                  )}
                </h4>
                {channel.applyPolicyValid ? (
                  <span className="badge badge-readonly">
                    Policy-valid candidate (not applied)
                  </span>
                ) : (
                  <span className="badge badge-danger">
                    Out of H3-verified policy set — not apply-ready (not
                    clamped)
                  </span>
                )}
              </div>
              <dl className="kv-list kv-list--compact">
                <dt>Input distance</dt>
                <dd>
                  {formatNumber(channel.inputDistanceValue, 3)}{" "}
                  {channel.inputDistanceUnit} · {formatNumber(channel.distanceM, 4)} m
                </dd>
                <dt>Proposed electronic delay</dt>
                <dd>
                  {formatFixed(channel.proposedElectronicDelayMs, 4)} ms (
                  {formatFixed(channel.proposedElectronicDelaySeconds, 6)} s)
                </dd>
                <dt>Acoustic arrival offset</dt>
                <dd>
                  {formatFixed(
                    channel.acousticArrivalOffsetVsReferenceMs,
                    4,
                  )}{" "}
                  ms vs reference
                </dd>
                <dt>Display</dt>
                <dd>
                  {channel.displayText} {channel.displayUnit} (unrounded{" "}
                  {formatNumber(channel.displayValue, 4)})
                </dd>
                <dt>Delay distance</dt>
                <dd>
                  {formatFixed(channel.delayCm, 2)} cm ·{" "}
                  {formatFixed(channel.delayInches, 2)} in
                </dd>
                <dt>Crossover group delay</dt>
                <dd>
                  not modeled (
                  {String(channel.crossoverGroupDelayIncluded)}) — separate
                  quantity
                </dd>
              </dl>
              {channelPolicyIssueList(
                channel.issues,
                channel.selectedRaw.issues,
              ).filter(
                (issue) =>
                  !channel.core48kRaw.issues.includes(issue) &&
                  !channel.dcp680Raw.issues.includes(issue),
              ).length > 0 && (
                <div className="alert-panel alert-panel--warn">
                  <strong>Additional policy issues (never clamped):</strong>
                  <ul className="bullet-list">
                    {channelPolicyIssueList(
                      channel.issues,
                      channel.selectedRaw.issues,
                    )
                      .filter(
                        (issue) =>
                          !channel.core48kRaw.issues.includes(issue) &&
                          !channel.dcp680Raw.issues.includes(issue),
                      )
                      .map((issue, index) => (
                        <li key={`${index}-${issue}`}>{issue}</li>
                      ))}
                  </ul>
                </div>
              )}
              <RawMappingSummary
                label={
                  channel.selectedRaw.model === channel.core48kRaw.model
                    ? "Core 48 kHz candidate"
                    : "DCP680 hypothesis candidate"
                }
                mapping={channel.selectedRaw}
                selected
              />
              {channel.selectedRaw.model === channel.core48kRaw.model ? (
                <RawMappingSummary
                  label="DCP680 hypothesis candidate"
                  mapping={channel.dcp680Raw}
                />
              ) : (
                <RawMappingSummary
                  label="Core 48 kHz candidate"
                  mapping={channel.core48kRaw}
                />
              )}
            </article>
          </li>
        ))}
      </ul>

      <AnalysisExports
        title="Manual Auto TA exports (returned strings only)"
        items={[
          {
            key: "proposalJson",
            label: "Proposal JSON",
            filename: "auto-ta-manual-proposal.json",
            mimeType: "application/json",
            content: response.proposalJson,
          },
          {
            key: "exportCsv",
            label: "Export CSV",
            filename: "auto-ta-manual.csv",
            mimeType: "text/csv",
            content: response.exportCsv,
          },
        ]}
        note="Copy/download transfers only the returned strings in the browser (the browser may save a downloaded file where you choose); no Tauri filesystem plugin or backend file write/device write."
      />
      <AnalysisNotes
        warningsLabel="Manual Auto TA warnings"
        warnings={[...response.warnings, ...summary.warnings]}
        limitations={response.limitations}
      />
    </section>
  );
}

function AcousticTaSection({
  client,
  measurements,
}: {
  client: StudioBackendClient;
  measurements: MeasurementSummaryDto[];
}) {
  const wavMeasurements = useMemo(
    () => measurements.filter((measurement) => measurement.kind === "wav"),
    [measurements],
  );
  const [referenceMeasurementId, setReferenceMeasurementId] = useState("");
  const [rows, setRows] = useState<AcousticRow[]>([
    { id: "acoustic-row-1", label: "REF", measurementIds: [], declaredSnr: "" },
    { id: "acoustic-row-2", label: "SPK", measurementIds: [], declaredSnr: "" },
  ]);
  const [nextRowId, setNextRowId] = useState(3);

  const [loopbackCalibrated, setLoopbackCalibrated] = useState(false);
  const [loopbackLatencyText, setLoopbackLatencyText] = useState("");
  const [referenceValidated, setReferenceValidated] = useState(false);
  const [commonClockSession, setCommonClockSession] = useState(false);
  const [sequentialCapture, setSequentialCapture] = useState(false);
  const [sequentialDriftBoundText, setSequentialDriftBoundText] =
    useState("");
  const [latencyUncertaintyText, setLatencyUncertaintyText] = useState("");
  const [bluetoothPath, setBluetoothPath] = useState(false);

  const [clippingDetected, setClippingDetected] = useState(false);
  const [lowSnrOrNoiseFloorFailure, setLowSnrOrNoiseFloorFailure] =
    useState(false);
  const [referenceUnreliable, setReferenceUnreliable] = useState(false);
  const [sampleRateMismatchFlagged, setSampleRateMismatchFlagged] =
    useState(false);
  const [encodingModel, setEncodingModel] = useState<"core48k" | "dcp680">(
    "core48k",
  );

  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({});
  const [result, setResult] = useState<AcousticResultState>({
    status: "idle",
  });
  const seqRef = useRef(0);

  useEffect(
    () => () => {
      seqRef.current += 1;
    },
    [],
  );

  const busy = result.status === "loading";

  const updateRow = (id: string, patch: Partial<AcousticRow>) => {
    setRows((current) =>
      current.map((row) => (row.id === id ? { ...row, ...patch } : row)),
    );
  };

  const toggleRowMeasurement = (
    row: AcousticRow,
    measurementId: string,
    checked: boolean,
  ) => {
    updateRow(row.id, {
      measurementIds: checked
        ? [...row.measurementIds, measurementId]
        : row.measurementIds.filter((id) => id !== measurementId),
    });
  };

  const addRow = () => {
    if (rows.length >= MAX_ACOUSTIC_CHANNELS) {
      return;
    }
    const used = new Set(rows.map((row) => row.label.trim()));
    let label = "";
    for (let index = 1; index <= MAX_ACOUSTIC_CHANNELS; index += 1) {
      if (!used.has(`CH${index}`)) {
        label = `CH${index}`;
        break;
      }
    }
    const id = `acoustic-row-${nextRowId}`;
    setNextRowId((current) => current + 1);
    setRows((current) => [
      ...current,
      { id, label, measurementIds: [], declaredSnr: "" },
    ]);
  };

  const removeRow = (id: string) => {
    const removed = rows.find((row) => row.id === id);
    if (
      removed &&
      referenceMeasurementId &&
      removed.measurementIds.includes(referenceMeasurementId)
    ) {
      setReferenceMeasurementId("");
    }
    setRows((current) => current.filter((row) => row.id !== id));
  };

  const buildRequest = ():
    | { request: AutoTaAcousticRequest; errors: Record<string, string> }
    | { request: null; errors: Record<string, string> } => {
    const errors: Record<string, string> = {};
    const measurementById = new Map(
      wavMeasurements.map((measurement) => [
        measurement.measurementId,
        measurement,
      ]),
    );
    if (wavMeasurements.length === 0) {
      errors.reference =
        "Import WAV measurements (impulse response or measurement block) in the Measurements tab first.";
    } else if (!referenceMeasurementId) {
      errors.reference = "Select the reference WAV measurement.";
    } else if (!measurementById.has(referenceMeasurementId)) {
      errors.reference =
        "Selected reference measurement is no longer available as an imported WAV; choose another.";
    }
    if (rows.length === 0) {
      errors.rows = "Add at least one channel row.";
    }
    if (rows.length > MAX_ACOUSTIC_CHANNELS) {
      errors.rows = `Acoustic Auto TA accepts at most ${MAX_ACOUSTIC_CHANNELS} channel rows (library default max_channels).`;
    }
    const labels = new Set<string>();
    const idToRow = new Map<string, string>();
    const seenIds = new Set<string>();
    for (const [index, row] of rows.entries()) {
      const label = row.label.trim();
      if (!label) {
        errors[`label-${row.id}`] =
          `Row ${index + 1}: channel label must be non-empty.`;
      } else if (labels.has(label)) {
        errors[`label-${row.id}`] =
          `Duplicate channel label "${label}".`;
      } else {
        labels.add(label);
      }
      if (row.measurementIds.length === 0) {
        errors[`measurements-${row.id}`] =
          `Row ${index + 1} (${label || "unlabeled"}): select at least one WAV repeat measurement.`;
      }
      if (row.measurementIds.length > MAX_ACOUSTIC_REPEATS_PER_CHANNEL) {
        errors[`measurements-${row.id}`] =
          `Row ${index + 1} (${label || "unlabeled"}): at most ${MAX_ACOUSTIC_REPEATS_PER_CHANNEL} repeat measurements per channel (library default max_repeats).`;
      }
      for (const id of row.measurementIds) {
        if (!measurementById.has(id)) {
          errors[`measurements-${row.id}`] =
            `Row ${index + 1}: measurement ${id} is no longer available; update the assignment.`;
        }
        if (seenIds.has(id)) {
          errors[`measurements-${row.id}`] =
            `Measurement ${id} is assigned to more than one channel; each repeat id must be unique across the request.`;
        }
        seenIds.add(id);
        idToRow.set(id, row.id);
        const measurement = measurementById.get(id);
        if (measurement) {
          if (
            measurement.recordingKind === "impulse_response" &&
            measurement.channelCount !== 1
          ) {
            errors[`measurements-${row.id}`] =
              `Measurement ${id} is marked impulse_response but has ${measurement.channelCount ?? "unknown"} channels; impulse responses for Auto TA must be mono.`;
          }
          if (
            measurement.recordingKind === "measurement_block" &&
            measurement.channelCount !== 2
          ) {
            errors[`measurements-${row.id}`] =
              `Measurement ${id} is marked measurement_block but has ${measurement.channelCount ?? "unknown"} channels; measurement blocks must be stereo (ch0 test input / ch1 measured output).`;
          }
        }
      }
      const snr = parseFiniteNumberInput(row.declaredSnr);
      if (!snr.empty && (!snr.valid || snr.value === null)) {
        errors[`snr-${row.id}`] =
          `Row ${index + 1} (${label || "unlabeled"}): declared SNR must be a finite number in dB, or blank.`;
      }
    }
    if (
      referenceMeasurementId &&
      measurementById.has(referenceMeasurementId) &&
      !idToRow.has(referenceMeasurementId)
    ) {
      errors.reference =
        "Assign the reference measurement to exactly one channel row.";
    }
    const referenceRowIds = rows.filter((row) =>
      row.measurementIds.includes(referenceMeasurementId),
    );
    if (
      referenceMeasurementId &&
      measurementById.has(referenceMeasurementId) &&
      referenceRowIds.length > 1
    ) {
      errors.reference =
        "The reference measurement may belong to only one channel row.";
    }

    const optionalNumber = (
      text: string,
      key: string,
      labelText: string,
    ): number | null => {
      const parsed = parseFiniteNumberInput(text);
      if (parsed.empty) {
        return null;
      }
      if (!parsed.valid || parsed.value === null) {
        errors[`calibration-${key}`] =
          `${labelText} must be a finite number, or blank when not supplied.`;
        return null;
      }
      return parsed.value;
    };
    const loopbackLatencyMs = optionalNumber(
      loopbackLatencyText,
      "loopbackLatencyMs",
      "Loopback latency (ms)",
    );
    const sequentialDriftBoundMs = optionalNumber(
      sequentialDriftBoundText,
      "sequentialDriftBoundMs",
      "Sequential drift bound (ms)",
    );
    const latencyUncertaintyMs = optionalNumber(
      latencyUncertaintyText,
      "latencyUncertaintyMs",
      "Latency uncertainty (ms)",
    );

    if (Object.keys(errors).length > 0) {
      return { request: null, errors };
    }
    const channels = rows.map((row) => {
      const snr = parseFiniteNumberInput(row.declaredSnr);
      return {
        label: row.label.trim(),
        measurementIds: row.measurementIds,
        declaredSnrDb:
          snr.valid && snr.value !== null ? snr.value : null,
      };
    });
    return {
      errors: {},
      request: {
        referenceMeasurementId,
        channels,
        calibration: {
          loopbackCalibrated,
          loopbackLatencyMs,
          referenceValidated,
          commonClockSession,
          sequentialCapture,
          sequentialDriftBoundMs,
          latencyUncertaintyMs,
          bluetoothPath,
        },
        validation: {
          clippingDetected,
          lowSnrOrNoiseFloorFailure,
          referenceUnreliable,
          sampleRateMismatchFlagged,
        },
        config: {
          encodingModel,
        },
      },
    };
  };

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const built = buildRequest();
    setFieldErrors(built.errors);
    if (built.request === null) {
      return;
    }
    const seq = ++seqRef.current;
    setResult({ status: "loading" });
    void client.autoTaAcoustic(built.request).then(
      (response) => {
        if (seq !== seqRef.current) {
          return;
        }
        setResult({ status: "ready", response });
      },
      (error: unknown) => {
        if (seq !== seqRef.current) {
          return;
        }
        setResult({ status: "error", error: normalizeStudioError(error) });
      },
    );
  };

  return (
    <div className="analysis-stack">
      <section className="card" aria-labelledby="acoustic-ta-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              studio_auto_ta_acoustic · gated relative arrival · offline
              proposal only
            </p>
            <h2 id="acoustic-ta-heading">Acoustic Auto TA estimator</h2>
          </div>
          <span className="badge badge-readonly">Proposal only</span>
        </div>
        <p className="muted small">
          Estimates relative acoustic arrival from imported WAV impulse
          responses (mono) or stereo measurement blocks (ch0 test input / ch1
          measured output). No playback, capture, audio device or hardware
          access exists here. Mapping is{" "}
          <span className="badge badge-neutral">INFERRED</span>; H3 verified
          raw policy set {POLICY_SET_LABEL}; no values are clamped or applied.
        </p>
        <p className="callout-note">
          <strong>Gating is explicit and defaults unvalidated.</strong>{" "}
          referenceValidated, commonClockSession and latencyUncertaintyMs are
          required; loopbackCalibrated requires loopbackLatencyMs; a Bluetooth
          path requires loopback calibration; sequential capture requires
          sequentialDriftBoundMs. Unvalidated defaults refuse rather than
          guess, and no absolute latency, calibrated SPL or
          arbitrary-microphone accuracy is claimed.
        </p>

        <form onSubmit={submit} noValidate>
          <label className="field-label" htmlFor="acoustic-reference">
            Reference WAV measurement
            <select
              id="acoustic-reference"
              className="select"
              value={referenceMeasurementId}
              onChange={(event) =>
                setReferenceMeasurementId(event.target.value)
              }
              disabled={busy}
              aria-invalid={Boolean(fieldErrors.reference)}
            >
              <option value="">Select reference WAV measurement…</option>
              {wavMeasurements.map((measurement) => (
                <option
                  key={measurement.measurementId}
                  value={measurement.measurementId}
                >
                  {measurement.measurementId} ·{" "}
                  {measurement.channelLabel ?? "unlabeled"} ·{" "}
                  {measurement.recordingKind ?? "wav"} ·{" "}
                  {measurement.channelCount ?? "?"}ch ·{" "}
                  {measurement.sourceName}
                </option>
              ))}
            </select>
          </label>
          {fieldErrors.reference && (
            <p className="field-error" role="alert">
              {fieldErrors.reference}
            </p>
          )}
          {wavMeasurements.length === 0 && (
            <p className="field-error" role="status">
              No WAV measurements imported yet. Import WAVs in the
              Measurements tab; the reference channel label is derived from
              the channel row containing the selected reference measurement.
            </p>
          )}

          <fieldset className="analysis-fieldset">
            <legend>Channels and repeat measurements</legend>
            <p className="muted small">
              Each row is one channel; select one or more WAV measurements as
              repeats (repeat counts must match across channels; the backend
              refuses mismatches). The reference channel label is taken from
              the row containing the selected reference measurement.
            </p>
            <p className="muted small">
              Limits aligned with library defaults: up to{" "}
              <strong>{MAX_ACOUSTIC_CHANNELS} channel rows</strong> (
              <code>max_channels=32</code>) and up to{" "}
              <strong>
                {MAX_ACOUSTIC_REPEATS_PER_CHANNEL} repeat WAVs per channel
              </strong>{" "}
              (<code>max_repeats=16</code>). Library defaults also gate min SNR
              20 dB, peak exclusion radius 4 samples and min peak-to-sidelobe
              ratio 6 dB; the library is the authority and refuses
              narrowband/ambiguous/short/sequential-single-repeat inputs rather
              than guessing.
            </p>
            {fieldErrors.rows && (
              <p className="field-error" role="alert">
                {fieldErrors.rows}
              </p>
            )}
            <ul className="acoustic-channel-list">
              {rows.map((row, index) => {
                const containsReference =
                  referenceMeasurementId !== "" &&
                  row.measurementIds.includes(referenceMeasurementId);
                return (
                  <li key={row.id} className="acoustic-channel-card">
                    <div className="acoustic-channel-head">
                      <label
                        className="field-label"
                        htmlFor={`acoustic-row-label-${row.id}`}
                      >
                        Channel {index + 1} label
                        <input
                          id={`acoustic-row-label-${row.id}`}
                          className="text-input"
                          type="text"
                          value={row.label}
                          onChange={(event) =>
                            updateRow(row.id, {
                              label: event.target.value,
                            })
                          }
                          disabled={busy}
                          aria-invalid={Boolean(fieldErrors[`label-${row.id}`])}
                        />
                      </label>
                      <label
                        className="field-label"
                        htmlFor={`acoustic-row-snr-${row.id}`}
                      >
                        Channel {index + 1} declared SNR (dB, optional)
                        <input
                          id={`acoustic-row-snr-${row.id}`}
                          className="text-input"
                          type="text"
                          inputMode="decimal"
                          value={row.declaredSnr}
                          onChange={(event) =>
                            updateRow(row.id, {
                              declaredSnr: event.target.value,
                            })
                          }
                          placeholder="blank = undeclared"
                          disabled={busy}
                          aria-invalid={Boolean(fieldErrors[`snr-${row.id}`])}
                        />
                      </label>
                      <div className="tag-row">
                        {containsReference && (
                          <span className="badge badge-readonly">
                            Reference channel
                          </span>
                        )}
                        <button
                          type="button"
                          className="button button--danger"
                          onClick={() => removeRow(row.id)}
                          disabled={busy || rows.length <= 1}
                        >
                          Remove row
                          <span className="visually-hidden">
                            {" "}
                            {index + 1}
                          </span>
                        </button>
                      </div>
                    </div>
                    {fieldErrors[`label-${row.id}`] && (
                      <p className="field-error" role="alert">
                        {fieldErrors[`label-${row.id}`]}
                      </p>
                    )}
                    {fieldErrors[`snr-${row.id}`] && (
                      <p className="field-error" role="alert">
                        {fieldErrors[`snr-${row.id}`]}
                      </p>
                    )}
                    <div
                      role="group"
                      aria-label={`WAV measurements for row ${index + 1}`}
                    >
                      <p className="field-label acoustic-repeat-label">
                        Repeats (select one or more WAV measurements) —{" "}
                        {row.measurementIds.length} /{" "}
                        {MAX_ACOUSTIC_REPEATS_PER_CHANNEL}
                      </p>
                      {wavMeasurements.length === 0 ? (
                        <p className="muted small">
                          No WAV measurements available.
                        </p>
                      ) : (
                        <ul className="acoustic-repeat-list">
                          {wavMeasurements.map((measurement) => {
                            const checked = row.measurementIds.includes(
                              measurement.measurementId,
                            );
                            return (
                              <li key={measurement.measurementId}>
                                <label className="checkbox-label">
                                  <input
                                    type="checkbox"
                                    checked={checked}
                                    onChange={(event) =>
                                      toggleRowMeasurement(
                                        row,
                                        measurement.measurementId,
                                        event.target.checked,
                                      )
                                    }
                                    disabled={
                                      busy ||
                                      (!checked &&
                                        row.measurementIds.length >=
                                          MAX_ACOUSTIC_REPEATS_PER_CHANNEL)
                                    }
                                  />
                                  <span>
                                    <strong>{measurement.measurementId}</strong>{" "}
                                    · {measurement.recordingKind ?? "wav"} ·{" "}
                                    {measurement.channelCount ?? "?"}ch ·{" "}
                                    {measurement.sourceName}
                                    {measurement.measurementId ===
                                      referenceMeasurementId && (
                                      <span className="table-tag badge badge-readonly">
                                        reference
                                      </span>
                                    )}
                                  </span>
                                </label>
                              </li>
                            );
                          })}
                        </ul>
                      )}
                    </div>
                    {fieldErrors[`measurements-${row.id}`] && (
                      <p className="field-error" role="alert">
                        {fieldErrors[`measurements-${row.id}`]}
                      </p>
                    )}
                  </li>
                );
              })}
            </ul>
            <p className="muted small">
              {rows.length} / {MAX_ACOUSTIC_CHANNELS} acoustic channel rows.
            </p>
            <div className="actions">
              <button
                type="button"
                className="button"
                onClick={addRow}
                disabled={busy || rows.length >= MAX_ACOUSTIC_CHANNELS}
              >
                Add acoustic channel row
              </button>
            </div>
          </fieldset>

          <fieldset className="analysis-fieldset">
            <legend>
              Calibration &amp; timebase controls (all default false/unset)
            </legend>
            <div className="analysis-checkbox-grid">
              <div>
                <label className="checkbox-label">
                  <input
                    type="checkbox"
                    checked={referenceValidated}
                    onChange={(event) =>
                      setReferenceValidated(event.target.checked)
                    }
                    disabled={busy}
                  />
                  <span>Reference trace/position validated (referenceValidated)</span>
                </label>
                <label className="checkbox-label">
                  <input
                    type="checkbox"
                    checked={commonClockSession}
                    onChange={(event) =>
                      setCommonClockSession(event.target.checked)
                    }
                    disabled={busy}
                  />
                  <span>Captures share one clock/session (commonClockSession)</span>
                </label>
                <label className="checkbox-label">
                  <input
                    type="checkbox"
                    checked={loopbackCalibrated}
                    onChange={(event) =>
                      setLoopbackCalibrated(event.target.checked)
                    }
                    disabled={busy}
                  />
                  <span>
                    Closed loopback/common path calibrated (loopbackCalibrated)
                  </span>
                </label>
                <label className="checkbox-label">
                  <input
                    type="checkbox"
                    checked={sequentialCapture}
                    onChange={(event) =>
                      setSequentialCapture(event.target.checked)
                    }
                    disabled={busy}
                  />
                  <span>Captures were sequential (sequentialCapture)</span>
                </label>
                <label className="checkbox-label">
                  <input
                    type="checkbox"
                    checked={bluetoothPath}
                    onChange={(event) =>
                      setBluetoothPath(event.target.checked)
                    }
                    disabled={busy}
                  />
                  <span>
                    Bluetooth/wireless path involved (bluetoothPath; requires
                    loopback calibration)
                  </span>
                </label>
              </div>
              <div>
                <label className="field-label" htmlFor="acoustic-loopback-ms">
                  Loopback latency (ms, required when loopbackCalibrated)
                  <input
                    id="acoustic-loopback-ms"
                    className="text-input"
                    type="text"
                    inputMode="decimal"
                    value={loopbackLatencyText}
                    onChange={(event) =>
                      setLoopbackLatencyText(event.target.value)
                    }
                    disabled={busy}
                    aria-invalid={Boolean(
                      fieldErrors["calibration-loopbackLatencyMs"],
                    )}
                  />
                </label>
                <label
                  className="field-label"
                  htmlFor="acoustic-latency-uncertainty"
                >
                  Latency uncertainty (ms, required; default blank/unset)
                  <input
                    id="acoustic-latency-uncertainty"
                    className="text-input"
                    type="text"
                    inputMode="decimal"
                    value={latencyUncertaintyText}
                    onChange={(event) =>
                      setLatencyUncertaintyText(event.target.value)
                    }
                    disabled={busy}
                    aria-invalid={Boolean(
                      fieldErrors["calibration-latencyUncertaintyMs"],
                    )}
                  />
                </label>
                <label className="field-label" htmlFor="acoustic-drift-bound">
                  Sequential drift bound (ms, required when sequentialCapture)
                  <input
                    id="acoustic-drift-bound"
                    className="text-input"
                    type="text"
                    inputMode="decimal"
                    value={sequentialDriftBoundText}
                    onChange={(event) =>
                      setSequentialDriftBoundText(event.target.value)
                    }
                    disabled={busy}
                    aria-invalid={Boolean(
                      fieldErrors["calibration-sequentialDriftBoundMs"],
                    )}
                  />
                </label>
                <label className="field-label" htmlFor="acoustic-encoding">
                  Encoding model (INFERRED)
                  <select
                    id="acoustic-encoding"
                    className="select"
                    value={encodingModel}
                    onChange={(event) =>
                      setEncodingModel(event.target.value as "core48k" | "dcp680")
                    }
                    disabled={busy}
                  >
                    <option value="core48k">core48k (INFERRED)</option>
                    <option value="dcp680">dcp680 (INFERRED)</option>
                  </select>
                </label>
              </div>
            </div>
            {(
              [
                "calibration-loopbackLatencyMs",
                "calibration-latencyUncertaintyMs",
                "calibration-sequentialDriftBoundMs",
              ] as const
            ).map((key) =>
              fieldErrors[key] ? (
                <p key={key} className="field-error" role="alert">
                  {fieldErrors[key]}
                </p>
              ) : null,
            )}
            <p className="muted small">
              Loopback and Bluetooth gating: loopback calibration records the
              known common playback→capture latency (it cancels in relative
              channel differences); a Bluetooth/wireless path is refused
              unless loopback calibrated; sequential capture requires an
              explicit drift bound and repeat spread is checked against it.
            </p>
          </fieldset>

          <fieldset className="analysis-fieldset">
            <legend>Capture validation flags (default false)</legend>
            <div className="analysis-checkbox-grid">
              <label className="checkbox-label">
                <input
                  type="checkbox"
                  checked={clippingDetected}
                  onChange={(event) =>
                    setClippingDetected(event.target.checked)
                  }
                  disabled={busy}
                />
                <span>Clipping detected (clippingDetected)</span>
              </label>
              <label className="checkbox-label">
                <input
                  type="checkbox"
                  checked={lowSnrOrNoiseFloorFailure}
                  onChange={(event) =>
                    setLowSnrOrNoiseFloorFailure(event.target.checked)
                  }
                  disabled={busy}
                />
                <span>
                  Low SNR / noise-floor failure (lowSnrOrNoiseFloorFailure)
                </span>
              </label>
              <label className="checkbox-label">
                <input
                  type="checkbox"
                  checked={referenceUnreliable}
                  onChange={(event) =>
                    setReferenceUnreliable(event.target.checked)
                  }
                  disabled={busy}
                />
                <span>Reference flagged unreliable (referenceUnreliable)</span>
              </label>
              <label className="checkbox-label">
                <input
                  type="checkbox"
                  checked={sampleRateMismatchFlagged}
                  onChange={(event) =>
                    setSampleRateMismatchFlagged(event.target.checked)
                  }
                  disabled={busy}
                />
                <span>
                  Sample-rate mismatch flagged (sampleRateMismatchFlagged)
                </span>
              </label>
            </div>
          </fieldset>

          <div className="actions">
            <button
              type="submit"
              className="button button--primary"
              disabled={busy}
            >
              {busy
                ? "Estimating acoustic Auto TA…"
                : "Estimate acoustic Auto TA (proposal only — no device writes)"}
            </button>
          </div>
          <p className="muted small">
            No playback, capture, scheduling or device write is implemented.
            Unreliable references are refused, never used to guess delays.
          </p>
        </form>
      </section>

      {result.status === "loading" && (
        <section
          className="card status-card"
          role="status"
          aria-live="polite"
          aria-label="Acoustic Auto TA request in progress"
        >
          <span className="spinner" aria-hidden="true" />
          <div>
            <h2>Estimating relative acoustic arrival proposal…</h2>
            <p className="muted small">
              Offline correlation estimator; zero device/audio access.
            </p>
          </div>
        </section>
      )}

      {result.status === "error" && (
        <section className="card" aria-label="Acoustic Auto TA request error">
          <AnalysisErrorPanel
            title="Acoustic Auto TA request failed"
            error={result.error}
            note="No proposal was created and nothing was written. Verify measurement roles/layouts and assignments."
          />
        </section>
      )}

      {result.status === "ready" && (
        <AcousticTaOutcome response={result.response} />
      )}
    </div>
  );
}

function AcousticTaOutcome({
  response,
}: {
  response: AutoTaAcousticResponse;
}) {
  const { summary } = response;
  if (response.status === "refused" || !summary) {
    const reasons =
      response.refusalReasons.length > 0
        ? response.refusalReasons
        : response.refusal?.reasons ?? [];
    return (
      <section className="card" aria-label="Acoustic Auto TA refused outcome">
        <ProposalPolicyBadges />
        <RefusalPanel
          title="Acoustic Auto TA refused — no proposal created"
          reasons={reasons}
          policyNote={response.refusal?.policyNote}
          proposalCreated={response.refusal?.proposalCreated}
          hardwareWriteAttempted={
            response.refusal?.hardwareWriteAttempted
          }
          autoApply={response.refusal?.autoApply}
          extra={
            <>
              <p className="muted small">
                No delay was guessed or clamped. Resolve the calibration,
                timebase, reference or validation gate(s) and rerun; the
                estimator does not auto-validate unreliable references.
              </p>
              <AnalysisExports
                title="Refusal exports (returned strings only)"
                items={[
                  {
                    key: "refusalJson",
                    label: "Refusal JSON",
                    filename: "auto-ta-acoustic-refusal.json",
                    mimeType: "application/json",
                    content: response.refusalJson,
                  },
                  {
                    key: "exportCsv",
                    label: "Refusal CSV",
                    filename: "auto-ta-acoustic-refusal.csv",
                    mimeType: "text/csv",
                    content: response.exportCsv,
                  },
                ]}
                note="Refusal responses contain no proposal, delay rows or repeat diagnostics. Copy/download runs in the browser; no backend file write."
              />
              <AnalysisNotes
                warnings={response.warnings}
                limitations={response.limitations}
              />
            </>
          }
        />
      </section>
    );
  }

  return (
    <section
      className="card result-panel result-panel--ok"
      aria-labelledby="acoustic-ta-result-heading"
    >
      <div className="result-head">
        <div>
          <p className="card-kicker">
            Acoustic Auto TA outcome · relative arrival hypothesis · not
            applied
          </p>
          <h2 id="acoustic-ta-result-heading">Acoustic Auto TA proposal</h2>
        </div>
        <span className="badge badge-readonly">Proposal only</span>
      </div>
      <ProposalPolicyBadges />
      <p className="callout-note">
        <strong>Proposal only — not applied.</strong> Relative acoustic
        arrival estimate only: no absolute latency, calibrated SPL or
        arbitrary-microphone accuracy is claimed. Crossover/loudspeaker group
        delay is not separated from propagation delay. Mapping is INFERRED;
        H3 verified raw policy set {POLICY_SET_LABEL}; out-of-policy values
        remain visible, flagged and never clamped.
      </p>
      <dl className="kv-list kv-list--compact">
        <dt>Reference</dt>
        <dd>
          channel {summary.referenceChannel} · measurement{" "}
          <code>{summary.referenceMeasurementId}</code>
        </dd>
        <dt>Sample rate</dt>
        <dd>{formatNumber(summary.sampleRateHz, 3)} Hz</dd>
        <dt>Encoding model</dt>
        <dd>
          {summary.encodingModel === "core48k"
            ? "Core 48 kHz"
            : summary.encodingModel === "dcp680"
              ? "DCP680 formatter hypothesis"
              : summary.encodingModel}{" "}
          (INFERRED) · verified policy set {POLICY_SET_LABEL}
        </dd>
        <dt>Apply policy</dt>
        <dd>
          {summary.allChannelsApplyPolicyValid ? (
            <span className="badge badge-readonly">
              All channels policy-valid (not applied)
            </span>
          ) : (
            <span className="badge badge-danger">
              Out-of-policy candidate present — not apply-ready, not clamped
            </span>
          )}
        </dd>
        <dt>Proposal safety</dt>
        <dd>
          Proposal only · no auto-apply · hardware gate required · not measured
          before/after · not DSP-verified · not hardware-validated
        </dd>
      </dl>
      <TechnicalDetails summary="Technical details (raw flags, model & hypothesis codes)">
        <dl className="kv-list kv-list--compact">
          <dt>Flags</dt>
          <dd>
            proposalOnly: {String(summary.flags.proposalOnly)} · autoApply:{" "}
            {String(summary.flags.autoApply)} · hardwareGateRequired:{" "}
            {String(summary.flags.hardwareGateRequired)} ·
            measuredBeforeAfter: {String(summary.flags.measuredBeforeAfter)} ·
            dspEffectVerified: {String(summary.flags.dspEffectVerified)} ·
            hardwareValidated: {String(summary.flags.hardwareValidated)} ·
            model: <code>{summary.flags.modelLabel}</code> · hypothesis:{" "}
            <code>{summary.flags.hypothesisLabel}</code>
          </dd>
          <dt>Encoding model (raw)</dt>
          <dd>
            <code>{summary.encodingModel}</code>
          </dd>
        </dl>
      </TechnicalDetails>

      <h3 id="acoustic-calibration-heading">
        Calibration &amp; reference-latency diagnostics
      </h3>
      <div
        className="analysis-subcard"
        aria-labelledby="acoustic-calibration-heading"
      >
        <dl className="kv-list kv-list--compact">
          <dt>Calibration mode</dt>
          <dd>
            {summary.calibration.calibrationMode === "loopback_calibrated"
              ? "Loopback calibrated"
              : summary.calibration.calibrationMode}{" "}
            · Loopback calibrated:{" "}
            {String(summary.calibration.loopbackCalibrated)} · loopback latency{" "}
            {formatNumber(summary.calibration.loopbackLatencyMs, 4)} ms
          </dd>
          <dt>Reference / timebase</dt>
          <dd>
            Reference validated:{" "}
            {String(summary.calibration.referenceValidated)} · common
            clock/session: {String(summary.calibration.commonClockSession)}
          </dd>
          <dt>Latency uncertainty</dt>
          <dd>
            supplied {formatNumber(summary.calibration.latencyUncertaintyMs, 4)}{" "}
            ms · max tolerated{" "}
            {formatNumber(summary.calibration.maxLatencyUncertaintyMs, 4)} ms
          </dd>
          <dt>Sequential capture</dt>
          <dd>
            Sequential capture:{" "}
            {String(summary.calibration.sequentialCapture)} · drift bound{" "}
            {formatNumber(summary.calibration.sequentialDriftBoundMs, 4)} ms
          </dd>
          <dt>Bluetooth / absolute latency</dt>
          <dd>
            Bluetooth/wireless path:{" "}
            {String(summary.calibration.bluetoothPath)} · common-path latency
            cancels in relative difference:{" "}
            {String(
              summary.calibration
                .commonPathLatencyCancelsInRelativeDifference,
            )}{" "}
            · absolute latency claimed:{" "}
            {String(summary.calibration.absoluteLatencyClaimed)}
          </dd>
        </dl>
        <TechnicalDetails summary="Technical details (raw calibration field names)">
          <dl className="kv-list kv-list--compact">
            <dt>Calibration mode</dt>
            <dd>
              <code>{summary.calibration.calibrationMode}</code>
            </dd>
            <dt>Flags</dt>
            <dd>
              loopbackCalibrated:{" "}
              {String(summary.calibration.loopbackCalibrated)} ·
              referenceValidated:{" "}
              {String(summary.calibration.referenceValidated)} ·
              commonClockSession:{" "}
              {String(summary.calibration.commonClockSession)} ·
              sequentialCapture:{" "}
              {String(summary.calibration.sequentialCapture)} · bluetoothPath:{" "}
              {String(summary.calibration.bluetoothPath)} ·
              commonPathLatencyCancelsInRelativeDifference:{" "}
              {String(
                summary.calibration
                  .commonPathLatencyCancelsInRelativeDifference,
              )}{" "}
              · absoluteLatencyClaimed:{" "}
              {String(summary.calibration.absoluteLatencyClaimed)}
            </dd>
          </dl>
        </TechnicalDetails>
      </div>

      <h3>Per-channel estimated delays ({summary.channels.length})</h3>
      <ul className="ta-result-grid">
        {summary.channels.map((channel) => (
          <li key={channel.channel}>
            <article
              className={
                channel.applyPolicyValid
                  ? "ta-result-card"
                  : "ta-result-card ta-result-card--invalid"
              }
              aria-labelledby={`acoustic-row-${channel.channel}`}
            >
              <div className="ta-result-head">
                <h4 id={`acoustic-row-${channel.channel}`}>
                  {channel.channel}{" "}
                  {channel.isReference && (
                    <span className="badge badge-readonly">Reference</span>
                  )}
                </h4>
                {channel.applyPolicyValid ? (
                  <span className="badge badge-readonly">
                    Policy-valid candidate (not applied)
                  </span>
                ) : (
                  <span className="badge badge-danger">
                    Out of H3-verified policy set — not apply-ready (not
                    clamped)
                  </span>
                )}
              </div>
              <dl className="kv-list kv-list--compact">
                <dt>Repeats</dt>
                <dd>{channel.repeatCount}</dd>
                <dt>Estimated relative delay</dt>
                <dd>
                  {formatFixed(channel.estimatedRelativeDelayMs, 4)} ms
                </dd>
                <dt>Proposed electronic delay</dt>
                <dd>
                  {formatFixed(channel.proposedElectronicDelayMs, 4)} ms
                </dd>
                <dt>Acoustic arrival offset</dt>
                <dd>
                  {formatFixed(
                    channel.acousticArrivalOffsetVsReferenceMs,
                    4,
                  )}{" "}
                  ms vs reference
                </dd>
                <dt>Equivalent distance (nominal)</dt>
                <dd>
                  {formatFixed(channel.equivalentDistanceM, 4)} m
                </dd>
                <dt>Crossover group delay</dt>
                <dd>
                  not separated (
                  {String(channel.crossoverGroupDelaySeparated)})
                </dd>
              </dl>
              {channelPolicyIssueList(
                channel.issues,
                channel.selectedRaw.issues,
              ).filter(
                (issue) =>
                  !channel.core48kRaw.issues.includes(issue) &&
                  !channel.dcp680Raw.issues.includes(issue),
              ).length > 0 && (
                <div className="alert-panel alert-panel--warn">
                  <strong>Additional policy issues (never clamped):</strong>
                  <ul className="bullet-list">
                    {channelPolicyIssueList(
                      channel.issues,
                      channel.selectedRaw.issues,
                    )
                      .filter(
                        (issue) =>
                          !channel.core48kRaw.issues.includes(issue) &&
                          !channel.dcp680Raw.issues.includes(issue),
                      )
                      .map((issue, index) => (
                        <li key={`${index}-${issue}`}>{issue}</li>
                      ))}
                  </ul>
                </div>
              )}
              <RawMappingSummary
                label={
                  channel.selectedRaw.model === channel.core48kRaw.model
                    ? "Core 48 kHz candidate"
                    : "DCP680 hypothesis candidate"
                }
                mapping={channel.selectedRaw}
                selected
              />
              {channel.selectedRaw.model === channel.core48kRaw.model ? (
                <RawMappingSummary
                  label="DCP680 hypothesis candidate"
                  mapping={channel.dcp680Raw}
                />
              ) : (
                <RawMappingSummary
                  label="Core 48 kHz candidate"
                  mapping={channel.core48kRaw}
                />
              )}
              <div className="analysis-subcard">
                <h5>Confidence diagnostics</h5>
                {channel.confidence === null ? (
                  <p className="muted small">
                    Not applicable for the reference channel.
                  </p>
                ) : (
                  <>
                    <dl className="kv-list kv-list--compact">
                      <dt>Quality label</dt>
                      <dd>
                        <code>{channel.confidence.qualityLabel}</code>
                      </dd>
                      <dt>Repeats / delays</dt>
                      <dd>
                        count {channel.confidence.repeatCount} · mean{" "}
                        {formatFixed(channel.confidence.meanDelayMs, 4)} ms ·
                        min {formatFixed(channel.confidence.minRepeatDelayMs, 4)}{" "}
                        · max{" "}
                        {formatFixed(channel.confidence.maxRepeatDelayMs, 4)} ms
                      </dd>
                      <dt>Repeat spread / std dev</dt>
                      <dd>
                        spread{" "}
                        {formatFixed(channel.confidence.repeatSpreadMs, 4)} ms ·
                        std dev{" "}
                        {formatFixed(channel.confidence.repeatStdDevMs, 4)} ms
                        {channel.confidence.repeatDelaysMs.length > 0
                          ? ` · delays [${channel.confidence.repeatDelaysMs.map((value) => formatFixed(value, 4)).join(", ")}] ms`
                          : ""}
                      </dd>
                      <dt>Peak correlation |abs|</dt>
                      <dd>
                        min{" "}
                        {formatFixed(
                          channel.confidence.minPeakCorrelationAbs,
                          4,
                        )}{" "}
                        · mean{" "}
                        {formatFixed(
                          channel.confidence.meanPeakCorrelationAbs,
                          4,
                        )}{" "}
                        · max{" "}
                        {formatFixed(
                          channel.confidence.maxPeakCorrelationAbs,
                          4,
                        )}
                      </dd>
                      <dt>Peak-to-sidelobe ratio</dt>
                      <dd>
                        worst{" "}
                        {formatNumber(
                          channel.confidence.worstPeakToSidelobeRatioDb,
                          2,
                        )}{" "}
                        dB · mean{" "}
                        {formatNumber(
                          channel.confidence.meanPeakToSidelobeRatioDb,
                          2,
                        )}{" "}
                        dB
                      </dd>
                      <dt>Effective SNR</dt>
                      <dd>
                        reference{" "}
                        {formatNumber(
                          channel.confidence.minReferenceEffectiveSnrDb,
                          2,
                        )}{" "}
                        dB · channel{" "}
                        {formatNumber(
                          channel.confidence.minChannelEffectiveSnrDb,
                          2,
                        )}{" "}
                        dB
                      </dd>
                    </dl>
                    <h5>Ambiguity</h5>
                    {channel.ambiguity === null ? (
                      <p className="muted small">
                        Not applicable for the reference channel.
                      </p>
                    ) : (
                      <dl className="kv-list kv-list--compact">
                        <dt>Conclusive</dt>
                        <dd>
                          <span
                            className={
                              channel.ambiguity.conclusive
                                ? "badge badge-readonly"
                                : "badge badge-danger"
                            }
                          >
                            {channel.ambiguity.conclusive
                              ? "Conclusive"
                              : "Ambiguous — refused / not conclusive"}
                          </span>
                        </dd>
                        <dt>Peak correlation gate</dt>
                        <dd>
                          min {formatFixed(
                            channel.ambiguity.minPeakCorrelationAbs,
                            4,
                          )}{" "}
                          vs required{" "}
                          {formatFixed(
                            channel.ambiguity.minRequiredPeakCorrelation,
                            4,
                          )}
                        </dd>
                        <dt>Peak-to-sidelobe ratio gate</dt>
                        <dd>
                          worst{" "}
                          {formatNumber(
                            channel.ambiguity.worstPeakToSidelobeRatioDb,
                            2,
                          )}{" "}
                          dB vs required{" "}
                          {formatFixed(
                            channel.ambiguity.minRequiredPeakToSidelobeRatioDb,
                            2,
                          )}{" "}
                          dB
                        </dd>
                      </dl>
                    )}
                    <h5>Repeat drift</h5>
                    <dl className="kv-list kv-list--compact">
                      <dt>Sequential capture</dt>
                      <dd>
                        {String(channel.drift.sequentialCapture)} · drift bound{" "}
                        {formatNumber(
                          channel.drift.sequentialDriftBoundMs,
                          4,
                        )}{" "}
                        ms
                      </dd>
                      <dt>Repeat spread</dt>
                      <dd>
                        measured{" "}
                        {formatFixed(channel.drift.measuredRepeatSpreadMs, 4)}{" "}
                        ms vs max{" "}
                        {formatFixed(channel.drift.maxRepeatSpreadMs, 4)} ms
                      </dd>
                      <dt>Drift within bound</dt>
                      <dd>
                        <span
                          className={
                            channel.drift.driftWithinBound
                              ? "badge badge-readonly"
                              : "badge badge-danger"
                          }
                        >
                          {String(channel.drift.driftWithinBound)}
                        </span>
                      </dd>
                    </dl>
                  </>
                )}
              </div>
            </article>
          </li>
        ))}
      </ul>

      <AnalysisExports
        title="Acoustic Auto TA exports (returned strings only)"
        items={[
          {
            key: "proposalJson",
            label: "Proposal JSON",
            filename: "auto-ta-acoustic-proposal.json",
            mimeType: "application/json",
            content: response.proposalJson,
          },
          {
            key: "exportCsv",
            label: "Export CSV",
            filename: "auto-ta-acoustic.csv",
            mimeType: "text/csv",
            content: response.exportCsv,
          },
          {
            key: "repeatDiagnosticsCsv",
            label: "Repeat diagnostics CSV",
            filename: "auto-ta-acoustic-repeats.csv",
            mimeType: "text/csv",
            content: response.repeatDiagnosticsCsv,
          },
        ]}
        note="Copy/download transfers only the returned strings in the browser (the browser may save a downloaded file where you choose); no Tauri filesystem plugin or backend file write/device write."
      />
      {response.repeatDiagnosticsCsv && (
        <details className="disclosure">
          <summary>Preview repeat diagnostics CSV</summary>
          <pre className="hex-block analysis-export-preview">
            {response.repeatDiagnosticsCsv}
          </pre>
        </details>
      )}
      <AnalysisNotes
        warningsLabel="Acoustic Auto TA warnings"
        warnings={[...response.warnings, ...summary.warnings]}
        limitations={response.limitations}
      />
    </section>
  );
}
