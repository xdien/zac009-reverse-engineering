import { useEffect, useMemo, useRef, useState } from "react";
import type { FormEvent } from "react";
import {
  normalizeStudioError,
  type StudioBackendClient,
} from "../../api/client";
import type {
  AutoEqConstraintsRequest,
  AutoEqRequest,
  AutoEqResponse,
  MeasurementSummaryDto,
  PositionAveragingRequest,
  RegularizationRequest,
  StudioError,
  TargetSourceRequest,
} from "../../api/types";
import {
  AnalysisErrorPanel,
  AnalysisExports,
  ProposalPolicyBadges,
  RefusalPanel,
} from "./AnalysisShared";
import {
  DEFAULT_ANALYSIS_GRID_TEXT,
  extractAutoEqPerRegions,
  formatFixed,
  formatNumber,
  parseFiniteNumberInput,
  parseGridInput,
  type TargetControlPointInput,
} from "./analysisUtils";

type EqResultState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "ready"; response: AutoEqResponse }
  | { status: "error"; error: StudioError };

interface ConstraintFieldSpec {
  key: keyof AutoEqConstraintsRequest;
  label: string;
  stateKey: string;
  hint: string;
  integer?: boolean;
}

const CONSTRAINT_FIELDS: ConstraintFieldSpec[] = [
  {
    key: "maxFilterCount",
    label: "Max filter count",
    stateKey: "maxFilterCount",
    hint: "library default 10; integer",
    integer: true,
  },
  {
    key: "maxBoostDb",
    label: "Max boost (dB)",
    stateKey: "maxBoostDb",
    hint: "library default 6; 0..12",
  },
  {
    key: "maxCutDb",
    label: "Max cut (dB)",
    stateKey: "maxCutDb",
    hint: "library default 12; 0..24",
  },
  {
    key: "maxTotalBoostDb",
    label: "Max total boost (dB)",
    stateKey: "maxTotalBoostDb",
    hint: "library default 6; 0..24",
  },
  {
    key: "maxPredictedBoostDb",
    label: "Max predicted boost (dB)",
    stateKey: "maxPredictedBoostDb",
    hint: "library default 6; 0..12",
  },
  {
    key: "minBandwidthOct",
    label: "Min bandwidth (oct)",
    stateKey: "minBandwidthOct",
    hint: "library default 0.20; 0.05..10.05",
  },
  {
    key: "maxBandwidthOct",
    label: "Max bandwidth (oct)",
    stateKey: "maxBandwidthOct",
    hint: "library default 3.0; 0.05..10.05",
  },
  {
    key: "minBoostBandwidthOct",
    label: "Min boost bandwidth (oct)",
    stateKey: "minBoostBandwidthOct",
    hint: "library default 0.50",
  },
  {
    key: "minFrequencySeparationOct",
    label: "Min frequency separation (oct)",
    stateKey: "minFrequencySeparationOct",
    hint: "library default 0.25; 0 disables",
  },
  {
    key: "maxIterations",
    label: "Max iterations",
    stateKey: "maxIterations",
    hint: "library default 32; 1..128 integer",
    integer: true,
  },
];

interface RegularizationFieldSpec {
  key: keyof RegularizationRequest;
  label: string;
  stateKey: string;
  hint: string;
}

const REGULARIZATION_FIELDS: RegularizationFieldSpec[] = [
  {
    key: "filterCountPenalty",
    label: "Filter-count penalty",
    stateKey: "filterCountPenalty",
    hint: "library default 0.01",
  },
  {
    key: "boostPenaltyPerDb2",
    label: "Boost penalty / dB²",
    stateKey: "boostPenaltyPerDb2",
    hint: "library default 0.01",
  },
  {
    key: "cutPenaltyPerDb2",
    label: "Cut penalty / dB²",
    stateKey: "cutPenaltyPerDb2",
    hint: "library default 0.001",
  },
  {
    key: "bandwidthPenaltyPerOct",
    label: "Bandwidth penalty / oct",
    stateKey: "bandwidthPenaltyPerOct",
    hint: "library default 0.005",
  },
  {
    key: "densityPenaltyPerPair",
    label: "Density penalty / pair",
    stateKey: "densityPenaltyPerPair",
    hint: "library default 0.01",
  },
  {
    key: "densityReferenceOct",
    label: "Density reference (oct)",
    stateKey: "densityReferenceOct",
    hint: "library default 0.5",
  },
];

const INITIAL_CONSTRAINTS: Record<string, string> = {
  maxFilterCount: "10",
  maxBoostDb: "6",
  maxCutDb: "12",
  maxTotalBoostDb: "6",
  maxPredictedBoostDb: "6",
  minBandwidthOct: "0.2",
  maxBandwidthOct: "3",
  minBoostBandwidthOct: "0.5",
  minFrequencySeparationOct: "0.25",
  maxIterations: "32",
};

const INITIAL_REGULARIZATION: Record<string, string> = {
  filterCountPenalty: "0.01",
  boostPenaltyPerDb2: "0.01",
  cutPenaltyPerDb2: "0.001",
  bandwidthPenaltyPerOct: "0.005",
  densityPenaltyPerPair: "0.01",
  densityReferenceOct: "0.5",
};

const INITIAL_CONTROL_POINTS: TargetControlPointInput[] = [
  { id: "cp-1", frequency: "100", gainDb: "0" },
  { id: "cp-2", frequency: "1000", gainDb: "0" },
  { id: "cp-3", frequency: "10000", gainDb: "0" },
];

export function AutoEqPanel({
  client,
  measurements,
}: {
  client: StudioBackendClient;
  measurements: MeasurementSummaryDto[];
}) {
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [channelLabel, setChannelLabel] = useState("H1");
  const [sampleRateText, setSampleRateText] = useState("48000");
  const [positionAveraging, setPositionAveraging] =
    useState<PositionAveragingRequest>("arithmetic_db");
  const [gridText, setGridText] = useState(DEFAULT_ANALYSIS_GRID_TEXT);
  const [weightsText, setWeightsText] = useState("");
  const [targetSource, setTargetSource] =
    useState<TargetSourceRequest>("global");
  const [targetLabel, setTargetLabel] = useState("flat-target");
  const [controlPoints, setControlPoints] = useState<
    TargetControlPointInput[]
  >(INITIAL_CONTROL_POINTS);
  const [nextControlPointId, setNextControlPointId] = useState(4);

  const [clippingDetected, setClippingDetected] = useState(false);
  const [lowSnrOrNoiseFloorFailure, setLowSnrOrNoiseFloorFailure] =
    useState(false);
  const [calibratedSpl, setCalibratedSpl] = useState(false);
  const [calibrationValidated, setCalibrationValidated] = useState(false);
  const [phoneMic, setPhoneMic] = useState(false);

  const [constraintValues, setConstraintValues] =
    useState<Record<string, string>>(INITIAL_CONSTRAINTS);
  const [regularizationValues, setRegularizationValues] =
    useState<Record<string, string>>(INITIAL_REGULARIZATION);
  const [cutsOnly, setCutsOnly] = useState(false);

  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({});
  const [result, setResult] = useState<EqResultState>({ status: "idle" });
  const requestSeqRef = useRef(0);

  useEffect(
    () => () => {
      requestSeqRef.current += 1;
    },
    [],
  );

  const busy = result.status === "loading";
  const targetOverride = targetSource === "user_edited";

  const selectedMeasurements = useMemo(
    () =>
      measurements.filter((measurement) =>
        selectedIds.includes(measurement.measurementId),
      ),
    [measurements, selectedIds],
  );

  const toggleMeasurement = (measurementId: string) => {
    setSelectedIds((current) =>
      current.includes(measurementId)
        ? current.filter((id) => id !== measurementId)
        : [...current, measurementId],
    );
  };

  const updateControlPoint = (
    id: string,
    field: "frequency" | "gainDb",
    value: string,
  ) => {
    setControlPoints((current) =>
      current.map((point) =>
        point.id === id ? { ...point, [field]: value } : point,
      ),
    );
  };

  const addControlPoint = () => {
    const id = `cp-${nextControlPointId}`;
    setNextControlPointId((current) => current + 1);
    setControlPoints((current) => [
      ...current,
      { id, frequency: "", gainDb: "0" },
    ]);
  };

  const removeControlPoint = (id: string) => {
    setControlPoints((current) => {
      if (current.length <= 1) {
        return current;
      }
      return current.filter((point) => point.id !== id);
    });
  };

  const updateConstraint = (stateKey: string, value: string) => {
    setConstraintValues((current) => ({ ...current, [stateKey]: value }));
  };

  const updateRegularization = (stateKey: string, value: string) => {
    setRegularizationValues((current) => ({
      ...current,
      [stateKey]: value,
    }));
  };

  const buildRequest = ():
    | { request: AutoEqRequest; errors: Record<string, string> }
    | { request: null; errors: Record<string, string> } => {
    const errors: Record<string, string> = {};
    if (selectedIds.length === 0) {
      errors.measurements =
        "Select at least one imported measurement. Auto EQ accepts CSV response measurements only; WAV requests are rejected by the backend.";
    }
    const channel = channelLabel.trim();
    if (!channel) {
      errors.channelLabel = "Enter a non-empty channel label (plain text).";
    }
    const sampleRate = parseFiniteNumberInput(sampleRateText);
    if (!sampleRate.valid || sampleRate.value === null || sampleRate.value <= 0) {
      errors.sampleRate =
        "Sample rate must be a finite number greater than 0 Hz.";
    }
    const grid = parseGridInput(gridText);
    if (grid.error || grid.frequencies === null) {
      errors.grid = grid.error ?? "Analysis grid is invalid.";
    }

    let weights: number[] | null = null;
    if (weightsText.trim().length > 0) {
      const tokens = weightsText
        .trim()
        .split(/[\s,]+/)
        .filter((token) => token.length > 0);
      const parsedWeights: number[] = [];
      let weightsValid = true;
      let positiveWeightSeen = false;
      for (const token of tokens) {
        const parsed = parseFiniteNumberInput(token);
        if (!parsed.valid || parsed.value === null) {
          errors.weights = `Objective weight "${token}" is not a finite number.`;
          weightsValid = false;
          break;
        }
        if (parsed.value < 0) {
          errors.weights = `Objective weight "${token}" must be >= 0.`;
          weightsValid = false;
          break;
        }
        if (parsed.value > 0) {
          positiveWeightSeen = true;
        }
        parsedWeights.push(parsed.value);
      }
      if (weightsValid && grid.frequencies !== null) {
        if (parsedWeights.length !== grid.frequencies.length) {
          errors.weights = `Objective weights must have one value per analysis grid point (${parsedWeights.length} given for ${grid.frequencies.length} grid points).`;
          weightsValid = false;
        } else if (!positiveWeightSeen) {
          errors.weights =
            "Objective weights must include at least one value greater than 0.";
          weightsValid = false;
        }
      }
      if (weightsValid && grid.frequencies !== null) {
        weights = parsedWeights;
      }
    }

    let targetFrequencies: number[] = [];
    let targetValues: number[] = [];
    if (targetSource === "user_edited") {
      if (controlPoints.length < 2) {
        errors.targetPoints = "Add at least 2 target control points.";
      }
      for (const [index, point] of controlPoints.entries()) {
        const freq = parseFiniteNumberInput(point.frequency);
        if (!freq.valid || freq.value === null || freq.value <= 0) {
          errors[`cpFreq-${point.id}`] =
            `Control point ${index + 1} frequency must be a finite number > 0 Hz.`;
        } else {
          if (
            targetFrequencies.length > 0 &&
            freq.value <= targetFrequencies[targetFrequencies.length - 1]
          ) {
            errors[`cpFreq-${point.id}`] =
              "Control point frequencies must be strictly increasing.";
          }
          targetFrequencies.push(freq.value);
        }
        const gain = parseFiniteNumberInput(point.gainDb);
        if (!gain.valid || gain.value === null) {
          errors[`cpGain-${point.id}`] =
            `Control point ${index + 1} gain must be a finite number (dB).`;
        } else {
          targetValues.push(gain.value);
        }
      }
    }

    const constraints: AutoEqConstraintsRequest = {};
    for (const field of CONSTRAINT_FIELDS) {
      const parsed = parseFiniteNumberInput(
        constraintValues[field.stateKey] ?? "",
      );
      if (parsed.empty) {
        continue;
      }
      if (!parsed.valid || parsed.value === null) {
        errors[`constraint-${field.key}`] =
          `${field.label} must be a finite number (blank uses the library default).`;
        continue;
      }
      if (field.integer && !Number.isInteger(parsed.value)) {
        errors[`constraint-${field.key}`] =
          `${field.label} must be an integer.`;
        continue;
      }
      (constraints as Record<string, number>)[field.key] = parsed.value;
    }
    constraints.cutsOnly = cutsOnly;

    const regularization: RegularizationRequest = {};
    for (const field of REGULARIZATION_FIELDS) {
      const parsed = parseFiniteNumberInput(
        regularizationValues[field.stateKey] ?? "",
      );
      if (parsed.empty) {
        continue;
      }
      if (!parsed.valid || parsed.value === null) {
        errors[`regularization-${field.key}`] =
          `${field.label} must be a finite number (blank uses the library default).`;
        continue;
      }
      (regularization as Record<string, number>)[field.key] = parsed.value;
    }

    if (Object.keys(errors).length > 0 || grid.frequencies === null) {
      return { request: null, errors };
    }

    const target =
      targetSource === "user_edited"
        ? {
            source: "user_edited" as const,
            label: targetLabel.trim() || null,
            curve: "control_points" as const,
            frequenciesHz: targetFrequencies,
            valuesDb: targetValues,
          }
        : {
            source: "global" as const,
            label: targetLabel.trim() || null,
            curve: "per_grid" as const,
            valuesDb: grid.frequencies.map(() => 0),
          };

    const sampleRateValue =
      sampleRate.valid && sampleRate.value !== null ? sampleRate.value : 0;
    return {
      errors: {},
      request: {
        channelLabel: channel,
        sampleRateHz: sampleRateValue,
        measurementIds: selectedIds,
        positionAveraging,
        measurementFlags: {
          calibratedSpl,
          calibrationValidated,
          phoneMic,
          clippingDetected,
          lowSnrOrNoiseFloorFailure,
        },
        target,
        gridHz: grid.frequencies,
        ...(weights !== null ? { weights } : {}),
        constraints,
        regularization,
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
    const request = built.request;
    const seq = ++requestSeqRef.current;
    setResult({ status: "loading" });
    void client.autoEqPropose(request).then(
      (response) => {
        if (seq !== requestSeqRef.current) {
          return;
        }
        setResult({ status: "ready", response });
      },
      (error: unknown) => {
        if (seq !== requestSeqRef.current) {
          return;
        }
        setResult({ status: "error", error: normalizeStudioError(error) });
      },
    );
  };

  return (
    <div className="analysis-stack">
      <section className="card" aria-labelledby="auto-eq-form-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              studio_auto_eq_propose · offline nominal optimizer · zero device
              writes
            </p>
            <h2 id="auto-eq-form-heading">Auto EQ workspace</h2>
          </div>
          <span className="badge badge-readonly">Proposal only</span>
        </div>
        <p className="muted small">
          Builds a constrained nominal PEQ proposal against a target from one or
          more imported CSV response measurements. No preset, draft or device
          is modified. Continuous nominal proposal values are not
          device-validated or applied.
        </p>

        <form onSubmit={submit} noValidate>
          <fieldset className="analysis-fieldset">
            <legend>Measurements (CSV response only)</legend>
            {measurements.length === 0 ? (
              <p className="muted small" role="status">
                No imported measurements in this session. Import CSV responses
                in the Measurements tab first; WAV entries are rejected by the
                Auto EQ backend.
              </p>
            ) : (
              <ul className="analysis-measurement-picker">
                {measurements.map((measurement) => {
                  const checked = selectedIds.includes(
                    measurement.measurementId,
                  );
                  const incompatible = measurement.kind !== "csv_response";
                  return (
                    <li key={measurement.measurementId}>
                      <label className="checkbox-label">
                        <input
                          type="checkbox"
                          checked={checked}
                          onChange={() =>
                            toggleMeasurement(measurement.measurementId)
                          }
                          disabled={busy}
                        />
                        <span>
                          <strong>{measurement.measurementId}</strong> ·{" "}
                          {measurement.kind} · {measurement.sourceName}
                          {measurement.channelLabel
                            ? ` · channel ${measurement.channelLabel}`
                            : ""}
                          {measurement.frequencyMinHz !== null &&
                          measurement.frequencyMaxHz !== null
                            ? ` · ${formatNumber(measurement.frequencyMinHz, 2)}–${formatNumber(measurement.frequencyMaxHz, 2)} Hz`
                            : ""}
                          {incompatible && (
                            <span className="table-tag badge badge-danger">
                              WAV — backend will reject
                            </span>
                          )}
                        </span>
                      </label>
                    </li>
                  );
                })}
              </ul>
            )}
            {fieldErrors.measurements && (
              <p className="field-error" role="alert">
                {fieldErrors.measurements}
              </p>
            )}
            {selectedMeasurements.some(
              (measurement) => measurement.kind !== "csv_response",
            ) && (
              <p className="alert-panel alert-panel--warn">
                A selected measurement is WAV; Auto EQ accepts only CSV
                response measurements. Run to see the structured backend
                rejection safely.
              </p>
            )}
          </fieldset>

          <div className="analysis-field-grid analysis-field-grid--3">
            <label className="field-label" htmlFor="auto-eq-channel-label">
              Channel label
              <input
                id="auto-eq-channel-label"
                className="text-input"
                type="text"
                value={channelLabel}
                onChange={(event) => setChannelLabel(event.target.value)}
                disabled={busy}
                aria-invalid={Boolean(fieldErrors.channelLabel)}
              />
            </label>
            <label className="field-label" htmlFor="auto-eq-sample-rate">
              Sample rate (Hz)
              <input
                id="auto-eq-sample-rate"
                className="text-input"
                type="text"
                inputMode="decimal"
                value={sampleRateText}
                onChange={(event) => setSampleRateText(event.target.value)}
                disabled={busy}
                aria-invalid={Boolean(fieldErrors.sampleRate)}
              />
            </label>
            <label className="field-label" htmlFor="auto-eq-averaging">
              Position averaging
              <select
                id="auto-eq-averaging"
                className="select"
                value={positionAveraging}
                onChange={(event) =>
                  setPositionAveraging(
                    event.target.value as PositionAveragingRequest,
                  )
                }
                disabled={busy}
              >
                <option value="arithmetic_db">
                  arithmetic_db (mean of dB)
                </option>
                <option value="power_energy">power_energy</option>
              </select>
            </label>
          </div>
          {fieldErrors.channelLabel && (
            <p className="field-error" role="alert">
              {fieldErrors.channelLabel}
            </p>
          )}
          {fieldErrors.sampleRate && (
            <p className="field-error" role="alert">
              {fieldErrors.sampleRate}
            </p>
          )}

          <label className="field-label" htmlFor="auto-eq-grid">
            Analysis grid (Hz, comma/space separated, 4–2048 strictly
            increasing)
            <input
              id="auto-eq-grid"
              className="text-input"
              type="text"
              value={gridText}
              onChange={(event) => setGridText(event.target.value)}
              disabled={busy}
              aria-invalid={Boolean(fieldErrors.grid)}
            />
          </label>
          {fieldErrors.grid && (
            <p className="field-error" role="alert">
              {fieldErrors.grid}
            </p>
          )}

          <label className="field-label" htmlFor="auto-eq-weights">
            Objective weights (optional, one per grid point)
            <input
              id="auto-eq-weights"
              className="text-input"
              type="text"
              value={weightsText}
              onChange={(event) => setWeightsText(event.target.value)}
              disabled={busy}
              aria-invalid={Boolean(fieldErrors.weights)}
              placeholder="blank = uniform 1 per grid point"
            />
            <span className="analysis-field-hint">
              Comma/space-separated nonnegative finite numbers; count must equal
              the number of grid points and at least one value must be &gt; 0.
              Every grid point is covered; weights only change the objective
              emphasis, never the nominal model.
            </span>
          </label>
          {fieldErrors.weights && (
            <p className="field-error" role="alert">
              {fieldErrors.weights}
            </p>
          )}

          <fieldset className="analysis-fieldset">
            <legend>Target curve</legend>
            <div className="analysis-field-grid">
              <label className="field-label" htmlFor="auto-eq-target-source">
                Target source
                <select
                  id="auto-eq-target-source"
                  className="select"
                  value={targetSource}
                  onChange={(event) =>
                    setTargetSource(
                      event.target.value as TargetSourceRequest,
                    )
                  }
                  disabled={busy}
                >
                  <option value="global">
                    global — flat preset target (per_grid zeros)
                  </option>
                  <option value="user_edited">
                    user_edited — editable control points
                  </option>
                </select>
              </label>
              <label className="field-label" htmlFor="auto-eq-target-label">
                Target label
                <input
                  id="auto-eq-target-label"
                  className="text-input"
                  type="text"
                  value={targetLabel}
                  onChange={(event) => setTargetLabel(event.target.value)}
                  disabled={busy}
                  placeholder="flat-target"
                />
              </label>
            </div>
            {targetOverride ? (
              <p className="callout-note" role="status">
                <strong>Target override:</strong> user-edited control points
                replace the global target. The proposal records{" "}
                <code>source: user_edited</code> and{" "}
                <code>targetOverridesGlobal: true</code>.
              </p>
            ) : (
              <p className="muted small">
                Global target: flat 0 dB across the analysis grid; no
                user-edited override is sent.
              </p>
            )}

            {targetOverride && (
              <div className="target-points-block">
                <div
                  className="table-scroll"
                  role="region"
                  aria-label="User-edited target control points"
                  tabIndex={0}
                >
                  <table className="data-table analysis-target-table">
                    <caption>
                      User-edited target control points (interpolated linearly
                      in log10-frequency; no extrapolation)
                    </caption>
                    <thead>
                      <tr>
                        <th scope="col">#</th>
                        <th scope="col">Frequency (Hz)</th>
                        <th scope="col">Gain (dB)</th>
                        <th scope="col">Action</th>
                      </tr>
                    </thead>
                    <tbody>
                      {controlPoints.map((point, index) => (
                        <tr key={point.id}>
                          <th scope="row">{index + 1}</th>
                          <td>
                            <input
                              className="text-input"
                              type="text"
                              inputMode="decimal"
                              aria-label={`Control point ${index + 1} frequency (Hz)`}
                              value={point.frequency}
                              onChange={(event) =>
                                updateControlPoint(
                                  point.id,
                                  "frequency",
                                  event.target.value,
                                )
                              }
                              disabled={busy}
                              aria-invalid={Boolean(
                                fieldErrors[`cpFreq-${point.id}`],
                              )}
                            />
                            {fieldErrors[`cpFreq-${point.id}`] && (
                              <p className="field-error" role="alert">
                                {fieldErrors[`cpFreq-${point.id}`]}
                              </p>
                            )}
                          </td>
                          <td>
                            <input
                              className="text-input"
                              type="text"
                              inputMode="decimal"
                              aria-label={`Control point ${index + 1} gain (dB)`}
                              value={point.gainDb}
                              onChange={(event) =>
                                updateControlPoint(
                                  point.id,
                                  "gainDb",
                                  event.target.value,
                                )
                              }
                              disabled={busy}
                              aria-invalid={Boolean(
                                fieldErrors[`cpGain-${point.id}`],
                              )}
                            />
                            {fieldErrors[`cpGain-${point.id}`] && (
                              <p className="field-error" role="alert">
                                {fieldErrors[`cpGain-${point.id}`]}
                              </p>
                            )}
                          </td>
                          <td>
                            <button
                              type="button"
                              className="button button--danger"
                              onClick={() => removeControlPoint(point.id)}
                              disabled={busy || controlPoints.length <= 1}
                            >
                              Remove
                              <span className="visually-hidden">
                                {" "}
                                control point {index + 1}
                              </span>
                            </button>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
                {fieldErrors.targetPoints && (
                  <p className="field-error" role="alert">
                    {fieldErrors.targetPoints}
                  </p>
                )}
                <div className="actions">
                  <button
                    type="button"
                    className="button"
                    onClick={addControlPoint}
                    disabled={busy}
                  >
                    Add target control point
                  </button>
                </div>
              </div>
            )}
          </fieldset>

          <fieldset className="analysis-fieldset">
            <legend>Measurement flags (caller-declared, default false)</legend>
            <p className="alert-panel alert-panel--warn">
              <strong>Uncalibrated warning:</strong> imported measurements are
              relative/uncalibrated. Flags default to false and calibration is
              never auto-marked as validated; claiming calibrated SPL without a
              validated chain is refused by the backend.
            </p>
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
                <span>Clipping detected</span>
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
                <span>Low SNR / noise-floor failure</span>
              </label>
              <label className="checkbox-label">
                <input
                  type="checkbox"
                  checked={calibratedSpl}
                  onChange={(event) =>
                    setCalibratedSpl(event.target.checked)
                  }
                  disabled={busy}
                />
                <span>Calibrated SPL claimed (unvalidated unless validated)</span>
              </label>
              <label className="checkbox-label">
                <input
                  type="checkbox"
                  checked={calibrationValidated}
                  onChange={(event) =>
                    setCalibrationValidated(event.target.checked)
                  }
                  disabled={busy}
                />
                <span>Calibration chain explicitly validated</span>
              </label>
              <label className="checkbox-label">
                <input
                  type="checkbox"
                  checked={phoneMic}
                  onChange={(event) => setPhoneMic(event.target.checked)}
                  disabled={busy}
                />
                <span>Phone microphone (uncalibrated)</span>
              </label>
            </div>
          </fieldset>

          <details className="disclosure analysis-advanced">
            <summary>
              Edit constraints &amp; regularization (prefilled safe nominal
              defaults)
            </summary>
            <p className="muted small">
              Documented nominal policy defaults (not measured hardware
              capability limits): max filters 10, max boost 6 dB, max cut 12
              dB, total/predicted boost 6 dB, bandwidth 0.2–3 oct, min boost
              bandwidth 0.5 oct, min separation 0.25 oct, max iterations 32,
              cuts-only off. Blank a field to let the backend use its library
              default; non-blank values must be finite.
            </p>
            <div className="analysis-field-grid analysis-field-grid--3">
              {CONSTRAINT_FIELDS.map((field) => (
                <label
                  key={field.key}
                  className="field-label"
                  htmlFor={`auto-eq-constraint-${field.key}`}
                >
                  {field.label}
                  <input
                    id={`auto-eq-constraint-${field.key}`}
                    className="text-input"
                    type="text"
                    inputMode="decimal"
                    value={constraintValues[field.stateKey] ?? ""}
                    onChange={(event) =>
                      updateConstraint(field.stateKey, event.target.value)
                    }
                    disabled={busy}
                    aria-invalid={Boolean(
                      fieldErrors[`constraint-${field.key}`],
                    )}
                  />
                  <span className="analysis-field-hint">{field.hint}</span>
                  {fieldErrors[`constraint-${field.key}`] && (
                    <span className="field-error" role="alert">
                      {fieldErrors[`constraint-${field.key}`]}
                    </span>
                  )}
                </label>
              ))}
              <label className="checkbox-label analysis-constraint-checkbox">
                <input
                  type="checkbox"
                  checked={cutsOnly}
                  onChange={(event) => setCutsOnly(event.target.checked)}
                  disabled={busy}
                />
                <span>Cuts only (no positive-gain bands)</span>
              </label>
            </div>
            <h3>Regularization</h3>
            <div className="analysis-field-grid analysis-field-grid--3">
              {REGULARIZATION_FIELDS.map((field) => (
                <label
                  key={field.key}
                  className="field-label"
                  htmlFor={`auto-eq-reg-${field.key}`}
                >
                  {field.label}
                  <input
                    id={`auto-eq-reg-${field.key}`}
                    className="text-input"
                    type="text"
                    inputMode="decimal"
                    value={regularizationValues[field.stateKey] ?? ""}
                    onChange={(event) =>
                      updateRegularization(
                        field.stateKey,
                        event.target.value,
                      )
                    }
                    disabled={busy}
                    aria-invalid={Boolean(
                      fieldErrors[`regularization-${field.key}`],
                    )}
                  />
                  <span className="analysis-field-hint">{field.hint}</span>
                  {fieldErrors[`regularization-${field.key}`] && (
                    <span className="field-error" role="alert">
                      {fieldErrors[`regularization-${field.key}`]}
                    </span>
                  )}
                </label>
              ))}
            </div>
          </details>

          <div className="actions">
            <button
              type="submit"
              className="button button--primary"
              disabled={busy}
            >
              {busy
                ? "Computing Auto EQ proposal…"
                : "Run Auto EQ proposal (proposal only — no device writes)"}
            </button>
          </div>
          <p className="muted small">
            No apply, staging, preset-save or device-write action exists on
            this screen. Proposal values are continuous nominal model values
            and require separate review and a hardware gate.
          </p>
        </form>
      </section>

      {result.status === "loading" && (
        <section
          className="card status-card"
          role="status"
          aria-live="polite"
          aria-label="Auto EQ request in progress"
        >
          <span className="spinner" aria-hidden="true" />
          <div>
            <h2>Computing nominal Auto EQ proposal…</h2>
            <p className="muted small">
              Offline optimizer only; zero device reads/writes and no apply
              command.
            </p>
          </div>
        </section>
      )}

      {result.status === "error" && (
        <section className="card" aria-label="Auto EQ request error">
          <AnalysisErrorPanel
            title="Auto EQ request failed"
            error={result.error}
            note="No proposal was created and no device or preset was touched. Check measurement selection/types and inputs."
          />
        </section>
      )}

      {result.status === "ready" && (
        <AutoEqOutcome response={result.response} />
      )}
    </div>
  );
}

function AutoEqOutcome({ response }: { response: AutoEqResponse }) {
  const { summary } = response;
  if (response.status === "refused" || !summary) {
    const reasons =
      response.refusalReasons.length > 0
        ? response.refusalReasons
        : response.refusal?.reasons ?? [];
    return (
      <section className="card" aria-label="Auto EQ refused outcome">
        <ProposalPolicyBadges />
        <RefusalPanel
          title="Auto EQ refused — no proposal created"
          reasons={reasons}
          policyNote={response.refusal?.policyNote}
          proposalCreated={response.refusal?.proposalCreated}
          hardwareWriteAttempted={
            response.refusal?.hardwareWriteAttempted
          }
          autoApply={response.refusal?.autoApply}
          extra={
            <>
              {response.status === "proposal" && !summary && (
                <p className="field-error" role="alert">
                  Proposal response did not include a summary; no values are
                  displayed.
                </p>
              )}
              {response.warnings.length > 0 && (
                <>
                  <h3>Warnings</h3>
                  <ul className="bullet-list">
                    {response.warnings.map((warning) => (
                      <li key={warning}>
                        <code>{warning}</code>
                      </li>
                    ))}
                  </ul>
                </>
              )}
              <AnalysisExports
                title="Refusal exports (returned strings only)"
                items={[
                  {
                    key: "exportJson",
                    label: "Export JSON (refusal)",
                    filename: "auto-eq-refusal.json",
                    mimeType: "application/json",
                    content: response.exportJson,
                  },
                  {
                    key: "exportCsv",
                    label: "Export CSV (refusal)",
                    filename: "auto-eq-refusal.csv",
                    mimeType: "text/csv",
                    content: response.exportCsv,
                  },
                ]}
                note="No proposal or band values are present in a refusal."
              />
            </>
          }
        />
        <ResponseLimitations
          warnings={[]}
          limitations={response.limitations}
        />
      </section>
    );
  }

  const regions = extractAutoEqPerRegions(response.proposalJson);
  const metrics = summary.metrics;
  return (
    <section
      className="card result-panel result-panel--ok"
      aria-labelledby="auto-eq-result-heading"
    >
      <div className="result-head">
        <div>
          <p className="card-kicker">
            Auto EQ outcome · nominal unmeasured proposal · not applied
          </p>
          <h2 id="auto-eq-result-heading">Auto EQ proposal</h2>
        </div>
        <span className="badge badge-readonly">Proposal only</span>
      </div>
      <ProposalPolicyBadges />
      <p className="callout-note">
        <strong>Proposal only — not applied.</strong> Continuous nominal
        proposal values are not device-validated, not written to a preset or
        draft, and not applied to any device. No measured before/after or DSP
        verification exists; a separate explicit hardware gate is required.
      </p>

      <dl className="kv-list kv-list--compact">
        <dt>Channel</dt>
        <dd>{summary.channelLabel ?? "—"}</dd>
        <dt>Sample rate</dt>
        <dd>{formatNumber(summary.sampleRateHz, 3)} Hz</dd>
        <dt>Status / stop reason</dt>
        <dd>
          {summary.status} · <code>{summary.stopReason}</code>
        </dd>
        <dt>Target</dt>
        <dd>
          source <code>{summary.targetSource}</code>
          {summary.targetLabel ? ` · label "${summary.targetLabel}"` : ""} ·
          targetOverridesGlobal:{" "}
          <strong>{String(summary.targetOverridesGlobal)}</strong>
          {summary.targetOverridesGlobal
            ? " (user-edited target overrides the global target)"
            : " (global target)"}
        </dd>
        <dt>Model / classification</dt>
        <dd>
          {summary.flags.modelLabel} ·{" "}
          <code>{summary.flags.modelClassification}</code> · RBJ nominal model
          only
        </dd>
        <dt>Calibration</dt>
        <dd>
          calibratedSpl: {String(summary.calibratedSpl)} ·
          uncalibratedRelative: {String(summary.uncalibratedRelative)} ·
          inputCalibratedSpl:{" "}
          {String(summary.flags.inputCalibratedSpl)}
        </dd>
        <dt>Proposal flags</dt>
        <dd>
          proposalOnly: {String(summary.flags.proposalOnly)} · autoApply:{" "}
          {String(summary.flags.autoApply)} · hardwareGateRequired:{" "}
          {String(summary.flags.hardwareGateRequired)} ·
          measuredBeforeAfter:{" "}
          {String(summary.flags.measuredBeforeAfter)} · dspEffectVerified:{" "}
          {String(summary.flags.dspEffectVerified)} · hardwareValidated:{" "}
          {String(summary.flags.hardwareValidated)}
        </dd>
        <dt>Uncertainty</dt>
        <dd>
          <code>{summary.uncertaintyConfidence}</code>
        </dd>
        <dt>Filter count</dt>
        <dd>{summary.filterCount}</dd>
      </dl>

      <h3>Proposed bands ({summary.bands.length})</h3>
      {summary.bands.length === 0 ? (
        <p className="muted small" role="status">
          No correction bands were proposed.
        </p>
      ) : (
        <div
          className="table-scroll"
          role="region"
          aria-label="Auto EQ proposed bands"
          tabIndex={0}
        >
          <table className="data-table">
            <caption>
              Proposed PEQ bands — nominal unmeasured values, proposal only, not
              applied or device-validated
            </caption>
            <thead>
              <tr>
                <th scope="col">Slot</th>
                <th scope="col">Frequency (Hz)</th>
                <th scope="col">Gain (dB)</th>
                <th scope="col">Bandwidth (oct)</th>
                <th scope="col">Q</th>
                <th scope="col">Direction</th>
              </tr>
            </thead>
            <tbody>
              {summary.bands.map((band) => (
                <tr key={`${band.proposedSlot}-${band.frequencyHz}`}>
                  <td>{band.proposedSlot}</td>
                  <td>{formatFixed(band.frequencyHz, 2)}</td>
                  <td>{formatFixed(band.gainDb, 3)}</td>
                  <td>{formatFixed(band.bandwidthOct, 3)}</td>
                  <td>{formatFixed(band.q, 4)}</td>
                  <td>{band.direction}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <h3>Baseline vs proposed modeled error</h3>
      <div
        className="table-scroll"
        role="region"
        aria-label="Baseline versus proposed modeled metrics"
        tabIndex={0}
      >
        <table className="data-table">
          <caption>
            Nominal model metrics on the analysis grid — not measured
            before/after
          </caption>
          <thead>
            <tr>
              <th scope="col">Metric</th>
              <th scope="col">Baseline</th>
              <th scope="col">Proposed</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <th scope="row">Weighted RMS error (dB)</th>
              <td>{formatFixed(metrics.baselineWeightedRmsErrorDb, 3)}</td>
              <td>{formatFixed(metrics.proposedWeightedRmsErrorDb, 3)}</td>
            </tr>
            <tr>
              <th scope="row">Max abs error (dB)</th>
              <td>{formatFixed(metrics.baselineMaxAbsErrorDb, 3)}</td>
              <td>{formatFixed(metrics.proposedMaxAbsErrorDb, 3)}</td>
            </tr>
            <tr>
              <th scope="row">Max residual (dB)</th>
              <td>{formatFixed(metrics.baselineMaxResidualDb, 3)}</td>
              <td>{formatFixed(metrics.proposedMaxResidualDb, 3)}</td>
            </tr>
            <tr>
              <th scope="row">Min residual (dB)</th>
              <td>{formatFixed(metrics.baselineMinResidualDb, 3)}</td>
              <td>{formatFixed(metrics.proposedMinResidualDb, 3)}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <dl className="kv-list kv-list--compact">
        <dt>Weighted RMS improvement</dt>
        <dd>{formatFixed(metrics.weightedRmsImprovementDb, 3)} dB</dd>
        <dt>Max abs improvement</dt>
        <dd>{formatFixed(metrics.maxAbsImprovementDb, 3)} dB</dd>
        <dt>Headroom / boost budget</dt>
        <dd>
          totalPositiveGainDb: {formatFixed(metrics.totalPositiveGainDb, 3)} ·
          predictedMaxBoostDb: {formatFixed(metrics.predictedMaxBoostDb, 3)} ·
          proposal only (not device capability verified)
        </dd>
      </dl>

      <h3>Per-region residuals</h3>
      {regions.length === 0 ? (
        <p className="muted small">
          No per-region breakdown was present in the returned proposal JSON.
        </p>
      ) : (
        <div
          className="table-scroll"
          role="region"
          aria-label="Per-region residual summary"
          tabIndex={0}
        >
          <table className="data-table">
            <caption>
              Per-region modeled residuals from the returned proposal JSON
            </caption>
            <thead>
              <tr>
                <th scope="col">Region</th>
                <th scope="col">Min Hz</th>
                <th scope="col">Points</th>
                <th scope="col">Baseline RMS (dB)</th>
                <th scope="col">Proposed RMS (dB)</th>
                <th scope="col">Baseline max abs (dB)</th>
                <th scope="col">Proposed max abs (dB)</th>
              </tr>
            </thead>
            <tbody>
              {regions.map((region) => (
                <tr key={region.region}>
                  <th scope="row">{region.region}</th>
                  <td>{formatNumber(region.minHz, 0)}</td>
                  <td>{region.pointCount ?? "—"}</td>
                  <td>{formatFixed(region.baselineRmsDb, 3)}</td>
                  <td>{formatFixed(region.proposedRmsDb, 3)}</td>
                  <td>{formatFixed(region.baselineMaxAbsDb, 3)}</td>
                  <td>{formatFixed(region.proposedMaxAbsDb, 3)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <h3>Residual issues</h3>
      {summary.residualIssues.length === 0 ? (
        <p className="muted small" role="status">
          No residual issue regions reported.
        </p>
      ) : (
        <div
          className="table-scroll"
          role="region"
          aria-label="Auto EQ residual issues"
          tabIndex={0}
        >
          <table className="data-table">
            <caption>
              Residual issue regions and reasons (nominal model only)
            </caption>
            <thead>
              <tr>
                <th scope="col">Frequency (Hz)</th>
                <th scope="col">Residual (dB)</th>
                <th scope="col">Magnitude (dB)</th>
                <th scope="col">Region (Hz)</th>
                <th scope="col">Width (oct)</th>
                <th scope="col">Reason</th>
              </tr>
            </thead>
            <tbody>
              {summary.residualIssues.map((issue, index) => (
                <tr key={`${index}-${issue.frequencyHz}`}>
                  <td>{formatFixed(issue.frequencyHz, 2)}</td>
                  <td>{formatFixed(issue.residualDb, 3)}</td>
                  <td>{formatFixed(issue.magnitudeDb, 3)}</td>
                  <td>
                    {formatFixed(issue.regionMinHz, 1)}–
                    {formatFixed(issue.regionMaxHz, 1)}
                  </td>
                  <td>{formatFixed(issue.regionWidthOct, 3)}</td>
                  <td>
                    <code>{issue.reason}</code>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {summary.warnings.length > 0 && (
        <>
          <h3>Proposal warnings</h3>
          <ul className="bullet-list" aria-label="Auto EQ proposal warnings">
            {summary.warnings.map((warning) => (
              <li key={warning}>
                <code>{warning}</code>
              </li>
            ))}
          </ul>
        </>
      )}

      <AnalysisExports
        title="Auto EQ exports (returned strings only)"
        items={[
          {
            key: "proposalJson",
            label: "Proposal JSON",
            filename: "auto-eq-proposal.json",
            mimeType: "application/json",
            content: response.proposalJson,
          },
          {
            key: "exportJson",
            label: "Export JSON",
            filename: "auto-eq-export.json",
            mimeType: "application/json",
            content: response.exportJson,
          },
          {
            key: "exportCsv",
            label: "Export CSV (bands)",
            filename: "auto-eq-bands.csv",
            mimeType: "text/csv",
            content: response.exportCsv,
          },
          {
            key: "diagnosticsCsv",
            label: "Diagnostics CSV",
            filename: "auto-eq-diagnostics.csv",
            mimeType: "text/csv",
            content: response.diagnosticsCsv,
          },
        ]}
        note="Copy/download only the returned strings; no filesystem plugin or backend file write is used."
      />

      <ResponseLimitations
        warnings={response.warnings}
        limitations={response.limitations}
      />
    </section>
  );
}

function ResponseLimitations({
  warnings,
  limitations,
}: {
  warnings: string[];
  limitations: string[];
}) {
  if (warnings.length === 0 && limitations.length === 0) {
    return null;
  }
  return (
    <details className="disclosure">
      <summary>Response warnings &amp; limitations</summary>
      {warnings.length > 0 && (
        <>
          <h4>Warnings</h4>
          <ul className="bullet-list">
            {warnings.map((warning) => (
              <li key={warning}>
                <code>{warning}</code>
              </li>
            ))}
          </ul>
        </>
      )}
      {limitations.length > 0 && (
        <>
          <h4>Limitations</h4>
          <ul className="bullet-list">
            {limitations.map((item) => (
              <li key={item}>{item}</li>
            ))}
          </ul>
        </>
      )}
    </details>
  );
}
