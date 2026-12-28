import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { AnalysisScreen } from "../components/AnalysisScreen";
import type {
  AutoEqRequest,
  AutoEqResponse,
  MeasurementListResponse,
} from "../api/types";
import {
  makeAutoEqProposal,
  makeAutoEqRefusal,
  makeMeasurementList,
  makeWriteClient,
  structuredError,
} from "./writeClientFixtures";

const listGolden = makeMeasurementList();
const csvMeasurement = listGolden.measurements[0];
const wavMeasurement = listGolden.measurements[1];

function listWith(overrides: Partial<MeasurementListResponse> = {}) {
  return makeMeasurementList({
    count: 2,
    measurements: [csvMeasurement, wavMeasurement],
    ...overrides,
  });
}

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

async function renderAutoEq(
  overrides: Parameters<typeof makeWriteClient>[0] = {},
) {
  const user = userEvent.setup();
  const mocks = makeWriteClient({
    measurementList: vi.fn(async () => listWith()),
    ...overrides,
  });
  render(<AnalysisScreen client={mocks.client} />);
  await screen.findByText("2 / 32");
  await user.click(screen.getByRole("tab", { name: "Auto EQ" }));
  await screen.findByRole("heading", { level: 2, name: "Auto EQ workspace" });
  return { user, mocks };
}

const expectedConstraints = {
  maxFilterCount: 10,
  maxBoostDb: 6,
  maxCutDb: 12,
  maxTotalBoostDb: 6,
  maxPredictedBoostDb: 6,
  minBandwidthOct: 0.2,
  maxBandwidthOct: 3,
  minBoostBandwidthOct: 0.5,
  minFrequencySeparationOct: 0.25,
  maxIterations: 32,
  cutsOnly: false,
};

function autoEqPanel(): HTMLElement {
  return screen.getByRole("tabpanel", { name: "Auto EQ" });
}

const expectedRegularization = {
  filterCountPenalty: 0.01,
  boostPenaltyPerDb2: 0.01,
  cutPenaltyPerDb2: 0.001,
  bandwidthPenaltyPerOct: 0.005,
  densityPenaltyPerPair: 0.01,
  densityReferenceOct: 0.5,
};

afterEach(() => {
  vi.restoreAllMocks();
});

describe("Auto EQ workspace", () => {
  it("defaults to uncalibrated flags, global target and shows no apply button", async () => {
    await renderAutoEq();
    const m1 = screen.getByRole("checkbox", { name: /m1 · csv_response/ });
    const m2 = screen.getByRole("checkbox", { name: /m2 · wav/ });
    expect(m1).not.toBeChecked();
    expect(m2).not.toBeChecked();
    expect(screen.getByRole("checkbox", { name: "Clipping detected" })).not.toBeChecked();
    expect(
      screen.getByRole("checkbox", { name: /Low SNR \/ noise-floor failure/ }),
    ).not.toBeChecked();
    expect(
      screen.queryByRole("checkbox", { name: /Calibrated SPL claimed/ }),
    ).toBeNull();
    expect(
      screen.queryByRole("checkbox", {
        name: /Calibration chain explicitly validated/,
      }),
    ).toBeNull();
    expect(
      screen.queryByText(/Calibrated SPL claimed/i),
    ).toBeNull();
    expect(
      screen.queryByText(/Calibration chain explicitly validated/i),
    ).toBeNull();
    expect(
      screen.getByRole("checkbox", { name: /Phone microphone/ }),
    ).not.toBeChecked();
    expect(
      (autoEqPanel().querySelector(
        "#auto-eq-target-source",
      ) as HTMLSelectElement).value,
    ).toBe("global");
    expect(
      (screen.getByLabelText(/Sample rate \(Hz\)/i) as HTMLInputElement).value,
    ).toBe("48000");
    expect(
      within(autoEqPanel()).getByText(
        /SPL calibration validation is not implemented in this offline build/i,
      ),
    ).toBeInTheDocument();
    expect(
      within(autoEqPanel())
        .getByText(/Calibration not validated:/i)
        .closest("p"),
    ).toHaveTextContent(
      /always sends calibratedSpl: false and calibrationValidated: false/i,
    );
    expect(
      screen.getByText(/WAV — backend will reject/i),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: /apply|stage|save.*preset/i }),
    ).toBeNull();
    expect(
      screen.getByText(
        /Continuous nominal proposal values are not device-validated or applied/i,
      ),
    ).toBeInTheDocument();
  });

  it("submits a valid default request and renders proposal bands, metrics, regions, warnings and exports", async () => {
    const proposal = makeAutoEqProposal();
    proposal.summary = {
      ...proposal.summary!,
      targetSource: "global",
      targetOverridesGlobal: false,
      targetLabel: "flat-target",
    };
    const autoEqPropose = vi.fn(async (_request: AutoEqRequest) => proposal);
    const { user } = await renderAutoEq({ autoEqPropose });

    await user.click(screen.getByRole("checkbox", { name: /m1 · csv_response/ }));
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );

    await waitFor(() => expect(autoEqPropose).toHaveBeenCalledTimes(1));
    expect(autoEqPropose).toHaveBeenCalledWith({
      channelLabel: "H1",
      sampleRateHz: 48000,
      measurementIds: ["m1"],
      positionAveraging: "arithmetic_db",
      measurementFlags: {
        calibratedSpl: false,
        calibrationValidated: false,
        phoneMic: false,
        clippingDetected: false,
        lowSnrOrNoiseFloorFailure: false,
      },
      target: {
        source: "global",
        label: "flat-target",
        curve: "per_grid",
        valuesDb: [0, 0, 0, 0, 0, 0, 0, 0],
      },
      gridHz: [100, 200, 400, 800, 1600, 3200, 6400, 10000],
      constraints: expectedConstraints,
      regularization: expectedRegularization,
    } satisfies AutoEqRequest);

    expect(
      await screen.findByRole("heading", { level: 2, name: "Auto EQ proposal" }),
    ).toBeInTheDocument();
    expect(screen.getAllByText("Proposal only").length).toBeGreaterThan(0);
    expect(screen.getAllByText("No device writes").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Hardware gate required").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Not measured before/after").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Not DSP-verified").length).toBeGreaterThan(0);
    expect(
      screen.getAllByText(/Continuous nominal proposal values are not device-validated/i)
        .length,
    ).toBeGreaterThan(0);
    const outcomeSection = screen
      .getByRole("heading", { name: "Auto EQ proposal" })
      .closest("section") as HTMLElement;
    expect(
      within(outcomeSection).getByText(/Global flat target \(global\)/i),
    ).toBeInTheDocument();
    const rawTargetDd = within(outcomeSection)
      .getByText(/targetOverridesGlobal: false/i)
      .closest("dd");
    expect(rawTargetDd).toHaveTextContent("targetOverridesGlobal: false");
    expect(rawTargetDd).toHaveTextContent("source global");

    const bandsTable = screen.getByRole("table", {
      name: /Proposed PEQ bands/i,
    });
    expect(within(bandsTable).getByText("800.00")).toBeInTheDocument();
    expect(within(bandsTable).getByText("-3.288")).toBeInTheDocument();
    expect(within(bandsTable).getByText("3.000")).toBeInTheDocument();
    expect(within(bandsTable).getByText("0.4041")).toBeInTheDocument();
    expect(within(bandsTable).getByText("cut")).toBeInTheDocument();

    const metricsTable = screen.getByRole("table", {
      name: /Nominal model metrics on the analysis grid/i,
    });
    expect(within(metricsTable).getByText("1.762")).toBeInTheDocument();
    expect(within(metricsTable).getByText("0.182")).toBeInTheDocument();

    const regionTable = screen.getByRole("table", {
      name: /Per-region modeled residuals/i,
    });
    expect(within(regionTable).getByText("bass")).toBeInTheDocument();
    expect(within(regionTable).getByText("mid")).toBeInTheDocument();

    expect(screen.getByText("No residual issue regions reported.")).toBeInTheDocument();
    expect(screen.getByText(/no_improving_candidate/)).toBeInTheDocument();
    expect(screen.getByText(/totalPositiveGainDb:/i)).toBeInTheDocument();
    // Warnings are deduplicated: human-readable text once, raw code once in
    // the collapsed technical details.
    expect(
      screen.getAllByText("uncalibrated_relative_input"),
    ).toHaveLength(1);
    expect(
      screen.getByText(/Input measurements are uncalibrated\/relative/i),
    ).toBeInTheDocument();
    expect(screen.getByText(/nominal-unmeasured/)).toBeInTheDocument();
    expect(screen.getByText(/INFERRED_NOMINAL_MODEL/)).toBeInTheDocument();

    expect(
      screen.getAllByRole("button", { name: "Copy Proposal JSON" }),
    ).toHaveLength(1);
    expect(
      screen.queryByRole("button", { name: /Export JSON/i }),
    ).toBeNull();
    expect(
      screen.getAllByRole("button", { name: "Copy Export CSV (bands)" }),
    ).toHaveLength(1);
    expect(
      screen.getAllByRole("button", { name: "Copy Diagnostics CSV" }),
    ).toHaveLength(1);
    expect(
      screen.getByRole("button", {
        name: /Download Export CSV \(bands\) \(auto-eq-bands\.csv\)/,
      }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: /apply|stage|save.*preset/i }),
    ).toBeNull();
  });

  it("copies returned exports with clipboard/fallback status and downloads browser-side", async () => {
    const proposal = makeAutoEqProposal();
    const autoEqPropose = vi.fn(async (_request: AutoEqRequest) => proposal);
    const writeText = vi.fn(async () => undefined);
    const createObjectURL = vi.fn(() => "blob:auto-eq");
    const revokeObjectURL = vi.fn();
    Object.defineProperty(URL, "createObjectURL", {
      configurable: true,
      value: createObjectURL,
    });
    Object.defineProperty(URL, "revokeObjectURL", {
      configurable: true,
      value: revokeObjectURL,
    });
    const anchorClick = vi
      .spyOn(HTMLAnchorElement.prototype, "click")
      .mockImplementation(() => undefined);
    const { user } = await renderAutoEq({ autoEqPropose });
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText },
    });
    await user.click(screen.getByRole("checkbox", { name: /m1 · csv_response/ }));
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    await screen.findByRole("heading", { name: "Auto EQ proposal" });

    await user.click(
      screen.getByRole("button", { name: "Copy Proposal JSON" }),
    );
    await waitFor(() =>
      expect(writeText).toHaveBeenCalledWith(proposal.proposalJson),
    );
    expect(
      await screen.findByText(/Copied \d+ bytes \(Proposal JSON\)/),
    ).toBeInTheDocument();

    writeText.mockRejectedValueOnce(new Error("denied"));
    const originalExecCommand = document.execCommand;
    Object.defineProperty(document, "execCommand", {
      configurable: true,
      value: undefined,
    });
    await user.click(
      screen.getByRole("button", { name: "Copy Proposal JSON" }),
    );
    expect(
      await screen.findByText(/Clipboard unavailable — select the export preview\/text/i),
    ).toBeInTheDocument();
    Object.defineProperty(document, "execCommand", {
      configurable: true,
      value: originalExecCommand,
    });

    await user.click(
      screen.getByRole("button", {
        name: /Download Export CSV \(bands\)/,
      }),
    );
    expect(createObjectURL).toHaveBeenCalledTimes(1);
    expect(anchorClick).toHaveBeenCalledTimes(1);
    expect(revokeObjectURL).toHaveBeenCalledWith("blob:auto-eq");
    expect(
      await screen.findByText(
        /Download prepared: auto-eq-bands\.csv \(\d+ bytes\)/,
      ),
    ).toBeInTheDocument();
  });

  it("shows refusal reasons clearly without fabricating a proposal and sends flag toggles", async () => {
    const autoEqPropose = vi.fn(async (_request: AutoEqRequest) => makeAutoEqRefusal());
    const { user } = await renderAutoEq({ autoEqPropose });
    await user.click(screen.getByRole("checkbox", { name: /m1 · csv_response/ }));
    await user.click(screen.getByRole("checkbox", { name: "Clipping detected" }));
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );

    await waitFor(() => expect(autoEqPropose).toHaveBeenCalledTimes(1));
    expect(autoEqPropose.mock.calls[0][0].measurementFlags?.clippingDetected).toBe(
      true,
    );
    expect(
      await screen.findByRole("heading", {
        name: /Auto EQ refused — no proposal created/i,
      }),
    ).toBeInTheDocument();
    expect(
      screen.getByText("measurement flags report clipping"),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/No fit\/proposal was fabricated/i),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("table", { name: /Proposed PEQ bands/i }),
    ).toBeNull();
    expect(screen.queryByRole("heading", { name: "Auto EQ proposal" })).toBeNull();
    expect(
      screen.queryByRole("button", { name: /Export JSON/i }),
    ).toBeNull();
    expect(
      screen.getAllByRole("button", { name: "Copy Refusal JSON" }),
    ).toHaveLength(1);
    expect(
      screen.queryByRole("button", { name: /Refusal CSV/i }),
    ).toBeNull();
    expect(
      screen.queryByRole("button", { name: /apply|stage|save.*preset/i }),
    ).toBeNull();
  });

  it("supports user_edited target control points with override warning, add/remove and payload override", async () => {
    const autoEqPropose = vi.fn(async (_request: AutoEqRequest) => makeAutoEqProposal());
    const { user } = await renderAutoEq({ autoEqPropose });
    await user.click(screen.getByRole("checkbox", { name: /m1 · csv_response/ }));
    await user.selectOptions(
      screen.getByLabelText(/Target source/i),
      "user_edited",
    );
    expect(screen.getByText(/Target override:/)).toBeInTheDocument();
    expect(
      screen.getByText(/user-edited control points replace the global target/i),
    ).toBeInTheDocument();

    // Edit the first point and add/remove a fourth point.
    await user.clear(screen.getByLabelText("Control point 1 frequency (Hz)"));
    await user.type(
      screen.getByLabelText("Control point 1 frequency (Hz)"),
      "80",
    );
    await user.clear(screen.getByLabelText("Control point 1 gain (dB)"));
    await user.type(screen.getByLabelText("Control point 1 gain (dB)"), "-1.5");
    await user.clear(screen.getByLabelText("Control point 3 gain (dB)"));
    await user.type(screen.getByLabelText("Control point 3 gain (dB)"), "2");
    await user.click(
      screen.getByRole("button", { name: "Add target control point" }),
    );
    expect(screen.getByLabelText("Control point 4 frequency (Hz)")).toBeInTheDocument();
    await user.type(
      screen.getByLabelText("Control point 4 frequency (Hz)"),
      "16000",
    );
    await user.click(
      screen.getByRole("button", { name: "Remove control point 4" }),
    );
    expect(screen.queryByLabelText("Control point 4 frequency (Hz)")).toBeNull();

    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    await waitFor(() => expect(autoEqPropose).toHaveBeenCalledTimes(1));
    expect(autoEqPropose.mock.calls[0][0].target).toEqual({
      source: "user_edited",
      label: "flat-target",
      curve: "control_points",
      frequenciesHz: [80, 1000, 10000],
      valuesDb: [-1.5, 0, 2],
    });
    const outcome = (await screen.findByRole("heading", {
      name: "Auto EQ proposal",
    })).closest("section") as HTMLElement;
    expect(
      within(outcome).getByText(
        /User-edited control points override the global target/i,
      ),
    ).toBeInTheDocument();
    expect(
      within(outcome).getByText(/targetOverridesGlobal: true/i),
    ).toBeInTheDocument();
  });

  it("validates target control points (finite, monotonic, minimum count)", async () => {
    const autoEqPropose = vi.fn();
    const { user } = await renderAutoEq({ autoEqPropose });
    await user.click(screen.getByRole("checkbox", { name: /m1 · csv_response/ }));
    await user.selectOptions(
      screen.getByLabelText(/Target source/i),
      "user_edited",
    );

    await user.clear(screen.getByLabelText("Control point 2 frequency (Hz)"));
    await user.type(
      screen.getByLabelText("Control point 2 frequency (Hz)"),
      "50",
    );
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    expect(
      await screen.findByText(/Control point frequencies must be strictly increasing/i),
    ).toBeInTheDocument();

    await user.clear(screen.getByLabelText("Control point 2 frequency (Hz)"));
    await user.type(
      screen.getByLabelText("Control point 2 frequency (Hz)"),
      "abc",
    );
    await user.clear(screen.getByLabelText("Control point 2 gain (dB)"));
    await user.type(screen.getByLabelText("Control point 2 gain (dB)"), "NaN");
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    expect(
      await screen.findByText(/Control point 2 frequency must be a finite number/i),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Control point 2 gain must be a finite number/i),
    ).toBeInTheDocument();

    // Removing down to one point is refused by validation.
    await user.click(screen.getByRole("button", { name: "Remove control point 3" }));
    await user.click(screen.getByRole("button", { name: "Remove control point 2" }));
    expect(
      screen.getByRole("button", { name: "Remove control point 1" }),
    ).toBeDisabled();
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    expect(
      await screen.findByText(/Add at least 2 target control points/i),
    ).toBeInTheDocument();
    expect(autoEqPropose).not.toHaveBeenCalled();
  });

  it("validates measurements/channel/sample rate/grid before calling the backend", async () => {
    const autoEqPropose = vi.fn();
    const { user } = await renderAutoEq({ autoEqPropose });
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    expect(
      await screen.findByText(/Select at least one imported measurement/i),
    ).toBeInTheDocument();
    expect(autoEqPropose).not.toHaveBeenCalled();

    await user.click(screen.getByRole("checkbox", { name: /m1 · csv_response/ }));
    await user.clear(
      within(autoEqPanel()).getByLabelText(/^Channel label$/i),
    );
    await user.clear(screen.getByLabelText(/Sample rate \(Hz\)/i));
    await user.type(screen.getByLabelText(/Sample rate \(Hz\)/i), "abc");
    await user.clear(screen.getByLabelText(/Analysis grid/i));
    await user.type(
      screen.getByLabelText(/Analysis grid/i),
      "100, 200, 200, 400",
    );
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    expect(
      await screen.findByText(/Enter a non-empty channel label/i),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Sample rate must be a finite number greater than 0 Hz/i),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Grid frequencies must be strictly increasing/i),
    ).toBeInTheDocument();
    expect(autoEqPropose).not.toHaveBeenCalled();

    await user.type(
      within(autoEqPanel()).getByLabelText(/^Channel label$/i),
      "H1",
    );
    await user.clear(screen.getByLabelText(/Sample rate \(Hz\)/i));
    await user.type(screen.getByLabelText(/Sample rate \(Hz\)/i), "0");
    await user.clear(screen.getByLabelText(/Analysis grid/i));
    await user.type(screen.getByLabelText(/Analysis grid/i), "100,200,400");
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    expect(
      await screen.findByText(/Analysis grid needs at least 4 frequency points/i),
    ).toBeInTheDocument();
    expect(autoEqPropose).not.toHaveBeenCalled();
  });

  it("applies constraints/regularization overrides, omits blanks and rejects non-finite/integer errors", async () => {
    const autoEqPropose = vi.fn(async (_request: AutoEqRequest) => makeAutoEqProposal());
    const { user } = await renderAutoEq({ autoEqPropose });
    await user.click(screen.getByRole("checkbox", { name: /m1 · csv_response/ }));
    await user.click(
      screen.getByText(/Edit constraints & regularization/i),
    );

    const maxFilters = screen.getByLabelText(/^Max filter count/);
    const maxBoost = screen.getByLabelText(/^Max boost \(dB\)/);
    const maxIterations = screen.getByLabelText(/^Max iterations/);
    await user.clear(maxFilters);
    await user.type(maxFilters, "4.5");
    await user.clear(maxBoost);
    await user.type(maxBoost, "abc");
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    expect(
      await screen.findByText(/Max filter count must be an integer/i),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Max boost \(dB\) must be a finite number/i),
    ).toBeInTheDocument();
    expect(autoEqPropose).not.toHaveBeenCalled();

    await user.clear(maxFilters);
    await user.type(maxFilters, "4");
    await user.clear(maxBoost);
    await user.type(maxBoost, "3.5");
    await user.clear(maxIterations);
    await user.click(screen.getByText("Cuts only (no positive-gain bands)"));
    await user.clear(screen.getByLabelText(/^Filter-count penalty/));
    await user.type(screen.getByLabelText(/^Filter-count penalty/), "0.02");
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    await waitFor(() => expect(autoEqPropose).toHaveBeenCalledTimes(1));
    const request = autoEqPropose.mock.calls[0][0];
    expect(request.constraints).toMatchObject({
      maxFilterCount: 4,
      maxBoostDb: 3.5,
      cutsOnly: true,
    });
    expect(request.constraints).not.toHaveProperty("maxIterations");
    expect(request.regularization?.filterCountPenalty).toBe(0.02);
  });

  it("validates optional objective weights strictly and sends them only when provided", async () => {
    const autoEqPropose = vi.fn(async (_request: AutoEqRequest) =>
      makeAutoEqProposal(),
    );
    const { user } = await renderAutoEq({ autoEqPropose });
    await user.click(screen.getByRole("checkbox", { name: /m1 · csv_response/ }));
    const weights = screen.getByLabelText(/Objective weights/i);

    // Non-finite token is rejected without calling the backend.
    await user.type(weights, "1, abc");
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    expect(
      await screen.findByText(/Objective weight "abc" is not a finite number/i),
    ).toBeInTheDocument();
    expect(autoEqPropose).not.toHaveBeenCalled();

    // Negative weight is rejected.
    await user.clear(weights);
    await user.type(weights, "1, -2, 1, 1, 1, 1, 1, 1");
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    expect(
      await screen.findByText(/Objective weight "-2" must be >= 0/i),
    ).toBeInTheDocument();
    expect(autoEqPropose).not.toHaveBeenCalled();

    // Wrong count relative to the analysis grid is rejected.
    await user.clear(weights);
    await user.type(weights, "1, 2");
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    expect(
      await screen.findByText(
        /Objective weights must have one value per analysis grid point \(2 given for 8 grid points\)/i,
      ),
    ).toBeInTheDocument();
    expect(autoEqPropose).not.toHaveBeenCalled();

    // All-zero weights are rejected (weight sum must be > 0).
    await user.clear(weights);
    await user.type(weights, "0, 0, 0, 0, 0, 0, 0, 0");
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    expect(
      await screen.findByText(
        /Objective weights must include at least one value greater than 0/i,
      ),
    ).toBeInTheDocument();
    expect(autoEqPropose).not.toHaveBeenCalled();

    // Valid weights are sent exactly and override nothing else.
    await user.clear(weights);
    await user.type(weights, "2, 1, 1, 0.5, 1, 1, 1, 3");
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    await waitFor(() => expect(autoEqPropose).toHaveBeenCalledTimes(1));
    expect(autoEqPropose.mock.calls[0][0].weights).toEqual([
      2, 1, 1, 0.5, 1, 1, 1, 3,
    ]);
  });

  it("shows structured backend incompatibility errors for WAV selections", async () => {
    const autoEqPropose = vi.fn(async (_request: AutoEqRequest) => {
      throw structuredError(
        "incompatible_measurement",
        "Auto EQ accepts only imported CSV response measurements; measurement 'm2' is a WAV recording.",
        { reason: "wrong_measurement_kind" },
      );
    });
    const { user } = await renderAutoEq({ autoEqPropose });
    await user.click(screen.getByRole("checkbox", { name: /m2 · wav/ }));
    expect(
      screen.getByText(/A selected measurement is WAV/i),
    ).toBeInTheDocument();
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    await waitFor(() => expect(autoEqPropose).toHaveBeenCalledTimes(1));
    expect(autoEqPropose.mock.calls[0][0].measurementIds).toEqual(["m2"]);
    expect(await screen.findByText("Auto EQ request failed")).toBeInTheDocument();
    expect(screen.getByText("incompatible_measurement")).toBeInTheDocument();
    expect(screen.getByText(/"reason": "wrong_measurement_kind"/)).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Auto EQ proposal" })).toBeNull();
  });

  it("preserves form/result state across tab switches and resolves an in-flight request", async () => {
    const pending = deferred<AutoEqResponse>();
    const autoEqPropose = vi.fn((_request: AutoEqRequest) => pending.promise);
    const { user } = await renderAutoEq({ autoEqPropose });
    await user.click(screen.getByRole("checkbox", { name: /m1 · csv_response/ }));
    await user.clear(
      within(autoEqPanel()).getByLabelText(/^Channel label$/i),
    );
    await user.type(
      within(autoEqPanel()).getByLabelText(/^Channel label$/i),
      "KEPT",
    );
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    const busyButton = screen.getByRole("button", {
      name: "Computing Auto EQ proposal…",
    });
    expect(busyButton).toBeDisabled();
    expect(
      screen.getByRole("heading", { name: "Computing nominal Auto EQ proposal…" }),
    ).toBeInTheDocument();

    // Leave and re-enter the workspace while the request is pending: panels
    // stay mounted hidden, so state and the in-flight response are preserved.
    await user.click(screen.getByRole("tab", { name: "Measurements" }));
    await user.click(screen.getByRole("tab", { name: "Auto EQ" }));
    await screen.findByRole("heading", { name: "Auto EQ workspace" });
    expect(
      (within(autoEqPanel()).getByLabelText(/^Channel label$/i) as HTMLInputElement)
        .value,
    ).toBe("KEPT");
    pending.resolve(makeAutoEqProposal());
    await screen.findByRole("heading", { name: "Auto EQ proposal" });
    expect(autoEqPropose).toHaveBeenCalledTimes(1);
    expect(autoEqPropose.mock.calls[0][0].channelLabel).toBe("KEPT");
  });

  it("renders a safe user-facing error if a stale API returns calibration_validation_unsupported", async () => {
    const autoEqPropose = vi.fn(async (_request: AutoEqRequest) => {
      throw structuredError(
        "calibration_validation_unsupported",
        "ZAC Studio does not implement or validate any SPL/microphone calibration chain.",
        { reason: "calibration_validation_unsupported" },
      );
    });
    const { user } = await renderAutoEq({ autoEqPropose });
    await user.click(screen.getByRole("checkbox", { name: /m1 · csv_response/ }));
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    expect(
      await within(autoEqPanel()).findByText(
        /The backend rejected a calibration claim/i,
      ),
    ).toBeInTheDocument();
    expect(
      within(autoEqPanel()).getAllByText(
        /SPL calibration validation is not implemented in this offline build/i,
      ).length,
    ).toBeGreaterThan(0);
    expect(
      screen.queryByRole("heading", { name: "Auto EQ proposal" }),
    ).toBeNull();
    // The UI never sends true calibration flags even on a stale error path.
    expect(autoEqPropose).toHaveBeenCalledTimes(1);
    expect(autoEqPropose.mock.calls[0][0].measurementFlags).toMatchObject({
      calibratedSpl: false,
      calibrationValidated: false,
    });
  });
});
