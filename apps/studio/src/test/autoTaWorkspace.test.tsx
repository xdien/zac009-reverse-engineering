import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { AnalysisScreen } from "../components/AnalysisScreen";
import type {
  AutoTaAcousticRequest,
  AutoTaAcousticResponse,
  AutoTaManualRequest,
  AutoTaManualResponse,
  MeasurementListResponse,
  MeasurementSummaryDto,
} from "../api/types";
import {
  makeAutoTaAcousticProposal,
  makeAutoTaAcousticRefusal,
  makeAutoTaManualProposal,
  makeAutoTaManualRefusal,
  makeMeasurementList,
  makeWriteClient,
  structuredError,
} from "./writeClientFixtures";

const listGolden = makeMeasurementList();
const csvMeasurement = listGolden.measurements[0];
const refWav: MeasurementSummaryDto = listGolden.measurements[1];
const spkWav: MeasurementSummaryDto = {
  ...refWav,
  measurementId: "m3",
  channelLabel: "SPK",
  sourceName: "SYNTHETIC-demo-spk-impulse.wav",
};

function listWith(
  measurements: MeasurementSummaryDto[],
  overrides: Partial<MeasurementListResponse> = {},
): MeasurementListResponse {
  return makeMeasurementList({
    count: measurements.length,
    measurements,
    totalStoredBytes: measurements.length * 900,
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

async function renderAutoTa(
  overrides: Parameters<typeof makeWriteClient>[0] = {},
) {
  const user = userEvent.setup();
  const mocks = makeWriteClient({
    measurementList: vi.fn(async () =>
      listWith([csvMeasurement, refWav, spkWav]),
    ),
    ...overrides,
  });
  render(<AnalysisScreen client={mocks.client} />);
  await screen.findByText("3 / 32");
  await user.click(screen.getByRole("tab", { name: "Auto TA" }));
  await screen.findByRole("heading", {
    level: 2,
    name: "Manual distance delay calculator",
  });
  return { user, mocks };
}

async function openAcousticTab(
  user: ReturnType<typeof userEvent.setup>,
) {
  await user.click(screen.getByRole("tab", { name: "Acoustic estimator" }));
  await screen.findByRole("heading", {
    level: 2,
    name: "Acoustic Auto TA estimator",
  });
}

async function assignAcousticMeasurements(
  user: ReturnType<typeof userEvent.setup>,
  referenceId = "m2",
  row1Ids: string[] = ["m2"],
  row2Ids: string[] = ["m3"],
) {
  await user.selectOptions(
    screen.getByLabelText(/Reference WAV measurement/i),
    referenceId,
  );
  const row1 = screen.getByRole("group", {
    name: "WAV measurements for row 1",
  });
  for (const id of row1Ids) {
    await user.click(
      within(row1).getByRole("checkbox", {
        name: new RegExp(`${id} · `),
      }),
    );
  }
  const row2 = screen.getByRole("group", {
    name: "WAV measurements for row 2",
  });
  for (const id of row2Ids) {
    await user.click(
      within(row2).getByRole("checkbox", {
        name: new RegExp(`${id} · `),
      }),
    );
  }
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe("Auto TA manual calculator", () => {
  it("submits defaults, shows per-channel proposals, out-of-policy badge/raw and no apply button", async () => {
    const autoTaManual = vi.fn(async (_request: AutoTaManualRequest) => makeAutoTaManualProposal());
    const { user } = await renderAutoTa({ autoTaManual });

    expect(
      (screen.getByLabelText("Row 1 distance (cm)") as HTMLInputElement).value,
    ).toBe("300");
    expect(
      (screen.getByLabelText("Row 2 distance (cm)") as HTMLInputElement).value,
    ).toBe("100");
    expect(
      screen.getByText(/synthetic example inputs/i),
    ).toBeInTheDocument();
    expect(screen.getByText(/H3 runtime-verified write policy set is \{0, 5, 10, 20\}/i))
      .toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: /apply|stage|scheduling/i }),
    ).toBeNull();

    await user.click(
      screen.getByRole("button", { name: /Calculate manual Auto TA/ }),
    );
    await waitFor(() => expect(autoTaManual).toHaveBeenCalledTimes(1));
    expect(autoTaManual).toHaveBeenCalledWith({
      channels: [
        { channel: "H1", distance: 300 },
        { channel: "H2", distance: 100 },
      ],
      distanceUnit: "cm",
      displayUnit: "ms",
      temperatureC: 20,
      reference: "auto_farthest",
      encodingModel: "core48k",
      rounding: { msDecimals: 3, distanceDecimals: 2 },
    });

    expect(
      await screen.findByRole("heading", {
        level: 2,
        name: "Manual Auto TA proposal",
      }),
    ).toBeInTheDocument();
    expect(screen.getAllByText("Proposal only").length).toBeGreaterThan(0);
    expect(screen.getAllByText("No device writes").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Hardware gate required").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Not measured before/after").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Not DSP-verified").length).toBeGreaterThan(0);
    expect(screen.getByText(/nominal geometric model/i)).toBeInTheDocument();
    expect(screen.getAllByText("INFERRED").length).toBeGreaterThan(0);
    expect(
      screen.getAllByText(/\{0, 5, 10, 20\}/).length,
    ).toBeGreaterThan(0);
    expect(screen.getByText(/Out-of-policy candidate present/i)).toBeInTheDocument();
    expect(screen.getByText(/c\(T\) = 343 m\/s at 20 °C/i)).toBeInTheDocument();

    const h1Card = screen
      .getByRole("heading", { level: 4, name: /H1/ })
      .closest("article") as HTMLElement;
    expect(within(h1Card).getByText("Reference")).toBeInTheDocument();
    expect(
      within(h1Card).getByText(/Policy-valid candidate \(not applied\)/i),
    ).toBeInTheDocument();
    expect(within(h1Card).getAllByText("INFERRED").length).toBeGreaterThan(0);

    const h2Card = screen
      .getByRole("heading", { level: 4, name: /H2/ })
      .closest("article") as HTMLElement;
    expect(
      within(h2Card).getByText(
        /Out of H3-verified policy set — not apply-ready \(not clamped\)/i,
      ),
    ).toBeInTheDocument();
    expect(
      within(h2Card).getAllByText(/raw 280 is transport-valid but outside/i)
        .length,
    ).toBeGreaterThan(0);
    expect(within(h2Card).getAllByText(/280/).length).toBeGreaterThan(0);
    expect(within(h2Card).getAllByText(/58/).length).toBeGreaterThan(0);
    const manualOutcome = screen
      .getByRole("heading", { name: "Manual Auto TA proposal" })
      .closest("section") as HTMLElement;
    expect(manualOutcome).toHaveTextContent(/proposalOnly: true · autoApply: false/);

    expect(
      screen.getAllByRole("button", { name: "Copy Proposal JSON" }),
    ).toHaveLength(1);
    expect(
      screen.getAllByRole("button", { name: "Copy Export CSV" }),
    ).toHaveLength(1);
    expect(
      screen.queryByRole("button", { name: /Export JSON/i }),
    ).toBeNull();
    expect(
      screen.queryByText(/Selected raw/i),
    ).toBeNull();
    // Deduplicated warning summary once, raw code once in technical details.
    expect(
      screen.getByText(/Crossover\/loudspeaker group delay is not modeled/i),
    ).toBeInTheDocument();
    expect(
      screen.getAllByText("crossover_group_delay_not_modeled"),
    ).toHaveLength(1);
    expect(
      screen.queryByRole("button", { name: /apply|stage|scheduling/i }),
    ).toBeNull();
  });

  it("shows refusal reasons without synthesized rows", async () => {
    const autoTaManual = vi.fn(async (_request: AutoTaManualRequest) => makeAutoTaManualRefusal());
    const { user } = await renderAutoTa({ autoTaManual });
    await user.click(
      screen.getByRole("button", { name: /Calculate manual Auto TA/ }),
    );
    expect(
      await screen.findByRole("heading", {
        level: 2,
        name: /Manual Auto TA refused — no proposal created/i,
      }),
    ).toBeInTheDocument();
    expect(screen.getByText("distance for H1 is missing")).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Manual Auto TA proposal" })).toBeNull();
    expect(screen.queryByRole("heading", { level: 4, name: /H1/ })).toBeNull();
    expect(
      screen.queryByRole("button", { name: /Export JSON/i }),
    ).toBeNull();
    expect(
      screen.getAllByRole("button", { name: "Copy Refusal JSON" }),
    ).toHaveLength(1);
    expect(
      screen.getAllByRole("button", { name: "Copy Refusal CSV" }),
    ).toHaveLength(1);
    expect(
      screen.queryByRole("button", { name: /apply|stage|scheduling/i }),
    ).toBeNull();
  });

  it("validates inputs, supports add/remove rows and sends configured units/reference/rounding", async () => {
    const autoTaManual = vi.fn(async (_request: AutoTaManualRequest) => makeAutoTaManualProposal());
    const { user } = await renderAutoTa({ autoTaManual });

    await user.clear(screen.getByLabelText("Row 1 distance (cm)"));
    await user.click(
      screen.getByRole("button", { name: /Calculate manual Auto TA/ }),
    );
    expect(
      await screen.findByText(/Row 1: distance is required/i),
    ).toBeInTheDocument();
    expect(autoTaManual).not.toHaveBeenCalled();

    await user.type(screen.getByLabelText("Row 1 distance (cm)"), "abc");
    await user.clear(screen.getByLabelText("Row 2 channel label"));
    await user.type(screen.getByLabelText("Row 2 channel label"), "H1");
    const temp = screen.getByLabelText(/Temperature/);
    await user.clear(temp);
    await user.type(temp, "abc");
    const msDecimals = screen.getByLabelText(/ms display decimals/i);
    await user.clear(msDecimals);
    await user.type(msDecimals, "10");
    await user.click(
      screen.getByRole("button", { name: /Calculate manual Auto TA/ }),
    );
    expect(
      await screen.findByText(/Row 1: distance must be a finite number/i),
    ).toBeInTheDocument();
    expect(screen.getByText(/Duplicate channel label "H1"/i)).toBeInTheDocument();
    expect(
      screen.getByText(/Temperature must be a finite number in °C/i),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/ms display decimals must be an integer from 0 to 9/i),
    ).toBeInTheDocument();
    expect(autoTaManual).not.toHaveBeenCalled();

    // Fix and add a third row, then verify removing a referenced row resets.
    await user.clear(screen.getByLabelText("Row 1 distance (cm)"));
    await user.type(screen.getByLabelText("Row 1 distance (cm)"), "30");
    await user.clear(screen.getByLabelText("Row 2 channel label"));
    await user.type(screen.getByLabelText("Row 2 channel label"), "H2");
    await user.click(screen.getByRole("button", { name: "Add channel row" }));
    await user.type(screen.getByLabelText("Row 3 distance (cm)"), "200");
    await user.selectOptions(
      screen.getByLabelText(/Reference channel/i),
      "H2",
    );
    expect(
      (screen.getByLabelText(/Reference channel/i) as HTMLSelectElement).value,
    ).toBe("H2");
    await user.click(
      screen.getByRole("button", { name: "Remove row 2 (H2)" }),
    );
    expect(
      (screen.getByLabelText(/Reference channel/i) as HTMLSelectElement).value,
    ).toBe("auto_farthest");

    await user.selectOptions(screen.getByLabelText("Distance unit"), "in");
    await user.selectOptions(screen.getByLabelText("Display unit"), "cm");
    await user.clear(screen.getByLabelText(/Temperature/));
    await user.type(screen.getByLabelText(/Temperature/), "25");
    await user.selectOptions(
      screen.getByLabelText(/Encoding model/i),
      "dcp680",
    );
    await user.clear(msDecimals);
    await user.type(msDecimals, "2");
    const distanceDecimals = screen.getByLabelText(/Distance display decimals/i);
    await user.clear(distanceDecimals);
    await user.type(distanceDecimals, "1");

    await user.click(
      screen.getByRole("button", { name: /Calculate manual Auto TA/ }),
    );
    await waitFor(() => expect(autoTaManual).toHaveBeenCalledTimes(1));
    expect(autoTaManual).toHaveBeenCalledWith({
      channels: [
        { channel: "H1", distance: 30 },
        { channel: "H3", distance: 200 },
      ],
      distanceUnit: "in",
      displayUnit: "cm",
      temperatureC: 25,
      reference: "auto_farthest",
      encodingModel: "dcp680",
      rounding: { msDecimals: 2, distanceDecimals: 1 },
    });
  });

  it("preserves manual form state and in-flight response across inner-tab switches and shows structured errors", async () => {
    const pending = deferred<AutoTaManualResponse>();
    const autoTaManual = vi.fn((_request: AutoTaManualRequest) => pending.promise);
    const { user } = await renderAutoTa({ autoTaManual });
    const temp = screen.getByLabelText(/Temperature/);
    await user.clear(temp);
    await user.type(temp, "25");
    await user.click(
      screen.getByRole("button", { name: /Calculate manual Auto TA/ }),
    );
    const busy = screen.getByRole("button", {
      name: "Calculating manual Auto TA…",
    });
    expect(busy).toBeDisabled();
    expect(
      screen.getByRole("heading", {
        name: "Calculating nominal manual Auto TA proposal…",
      }),
    ).toBeInTheDocument();

    await openAcousticTab(user);
    await user.click(screen.getByRole("tab", { name: "Manual calculator" }));
    await screen.findByRole("heading", {
      name: "Manual distance delay calculator",
    });
    expect(
      (screen.getByLabelText(/Temperature/) as HTMLInputElement).value,
    ).toBe("25");
    pending.resolve(makeAutoTaManualProposal());
    await waitFor(() => expect(autoTaManual).toHaveBeenCalledTimes(1));
    expect(
      await screen.findByRole("heading", { name: "Manual Auto TA proposal" }),
    ).toBeInTheDocument();

    autoTaManual.mockRejectedValueOnce(
      structuredError("invalid_analysis_request", "Request rejected.", {
        reason: "too_many_channels",
      }),
    );
    await user.click(
      screen.getByRole("button", { name: /Calculate manual Auto TA/ }),
    );
    expect(
      await screen.findByText("Manual Auto TA request failed"),
    ).toBeInTheDocument();
    expect(screen.getByText("invalid_analysis_request")).toBeInTheDocument();
    expect(screen.getByText(/"reason": "too_many_channels"/)).toBeInTheDocument();
  });
});

describe("Auto TA acoustic estimator", () => {
  it("defaults calibration/validation controls false and sends unvalidated flags leading to refusal", async () => {
    const autoTaAcoustic = vi.fn(async (_request: AutoTaAcousticRequest) => makeAutoTaAcousticRefusal());
    const { user } = await renderAutoTa({ autoTaAcoustic });
    await openAcousticTab(user);

    expect(
      screen.getByText(
        /Calibration & timebase controls \(all default false\/unset\)/i,
      ),
    ).toBeInTheDocument();
    for (const name of [
      /referenceValidated/,
      /commonClockSession/,
      /loopbackCalibrated/,
      /sequentialCapture/,
      /bluetoothPath/,
      /clippingDetected/,
      /lowSnrOrNoiseFloorFailure/,
      /referenceUnreliable/,
      /sampleRateMismatchFlagged/,
    ]) {
      expect(screen.getByRole("checkbox", { name })).not.toBeChecked();
    }
    expect(
      (screen.getByLabelText(/Loopback latency \(ms/i) as HTMLInputElement).value,
    ).toBe("");
    expect(
      (screen.getByLabelText(/Latency uncertainty \(ms/i) as HTMLInputElement)
        .value,
    ).toBe("");
    expect(
      (screen.getByLabelText(/Sequential drift bound \(ms/i) as HTMLInputElement)
        .value,
    ).toBe("");
    expect(
      screen.getByText(/Loopback and Bluetooth gating/i),
    ).toBeInTheDocument();
    expect(
      screen.queryByText(/commonPathLatencyCancelsInRelativeDifference/i),
    ).toBeNull();
    expect(screen.getAllByText("INFERRED").length).toBeGreaterThan(0);
    expect(
      screen.getAllByText(/\{0, 5, 10, 20\}/).length,
    ).toBeGreaterThan(0);
    expect(
      screen.queryByRole("button", { name: /play|record|capture/i }),
    ).toBeNull();
    // CSV responses are not offered as acoustic measurements.
    expect(screen.queryByRole("option", { name: /m1 ·/ })).toBeNull();

    await assignAcousticMeasurements(user);
    await user.click(
      screen.getByRole("button", { name: /Estimate acoustic Auto TA/ }),
    );
    await waitFor(() => expect(autoTaAcoustic).toHaveBeenCalledTimes(1));
    expect(autoTaAcoustic).toHaveBeenCalledWith({
      referenceMeasurementId: "m2",
      channels: [
        { label: "REF", measurementIds: ["m2"], declaredSnrDb: null },
        { label: "SPK", measurementIds: ["m3"], declaredSnrDb: null },
      ],
      calibration: {
        loopbackCalibrated: false,
        loopbackLatencyMs: null,
        referenceValidated: false,
        commonClockSession: false,
        sequentialCapture: false,
        sequentialDriftBoundMs: null,
        latencyUncertaintyMs: null,
        bluetoothPath: false,
      },
      validation: {
        clippingDetected: false,
        lowSnrOrNoiseFloorFailure: false,
        referenceUnreliable: false,
        sampleRateMismatchFlagged: false,
      },
      config: { encodingModel: "core48k" },
    });

    expect(
      await screen.findByRole("heading", {
        level: 2,
        name: /Acoustic Auto TA refused — no proposal created/i,
      }),
    ).toBeInTheDocument();
    expect(
      screen.getByText("reference channel was not explicitly validated"),
    ).toBeInTheDocument();
    expect(
      screen.getByText("common clock/session timebase was not asserted"),
    ).toBeInTheDocument();
    expect(
      screen.getByText("latency calibration uncertainty was not supplied"),
    ).toBeInTheDocument();
    expect(screen.getByText(/No delay was guessed or clamped/i)).toBeInTheDocument();
    expect(
      screen.queryByRole("heading", { name: "Acoustic Auto TA proposal" }),
    ).toBeNull();
    expect(screen.queryByRole("heading", { level: 4, name: /^REF/ })).toBeNull();
    expect(
      screen.queryByRole("button", { name: /Export JSON/i }),
    ).toBeNull();
    expect(
      screen.getAllByRole("button", { name: "Copy Refusal JSON" }),
    ).toHaveLength(1);
    expect(
      screen.getAllByRole("button", { name: "Copy Refusal CSV" }),
    ).toHaveLength(1);
    expect(
      screen.queryByRole("button", { name: /apply|stage|play|record/i }),
    ).toBeNull();
  });

  it("renders acoustic proposal delays, confidence/ambiguity/drift diagnostics and repeat CSV exports", async () => {
    const autoTaAcoustic = vi.fn(async (_request: AutoTaAcousticRequest) => makeAutoTaAcousticProposal());
    const { user } = await renderAutoTa({ autoTaAcoustic });
    await openAcousticTab(user);
    await assignAcousticMeasurements(user);
    const spkSnr = screen.getByLabelText(/Channel 2 declared SNR/i);
    await user.type(spkSnr, "25.5");
    await user.click(screen.getByRole("checkbox", { name: /referenceValidated/ }));
    await user.click(screen.getByRole("checkbox", { name: /commonClockSession/ }));
    await user.click(screen.getByRole("checkbox", { name: /loopbackCalibrated/ }));
    await user.type(screen.getByLabelText(/Loopback latency \(ms/i), "0.5");
    await user.type(
      screen.getByLabelText(/Latency uncertainty \(ms/i),
      "0.1",
    );

    await user.click(
      screen.getByRole("button", { name: /Estimate acoustic Auto TA/ }),
    );
    await waitFor(() => expect(autoTaAcoustic).toHaveBeenCalledTimes(1));
    expect(autoTaAcoustic.mock.calls[0][0]).toMatchObject({
      referenceMeasurementId: "m2",
      channels: [
        { label: "REF", measurementIds: ["m2"], declaredSnrDb: null },
        { label: "SPK", measurementIds: ["m3"], declaredSnrDb: 25.5 },
      ],
      calibration: {
        loopbackCalibrated: true,
        loopbackLatencyMs: 0.5,
        referenceValidated: true,
        commonClockSession: true,
        sequentialCapture: false,
        sequentialDriftBoundMs: null,
        latencyUncertaintyMs: 0.1,
        bluetoothPath: false,
      },
    });

    expect(
      await screen.findByRole("heading", {
        level: 2,
        name: "Acoustic Auto TA proposal",
      }),
    ).toBeInTheDocument();
    expect(screen.getAllByText("Proposal only").length).toBeGreaterThan(0);
    expect(screen.getAllByText("No device writes").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Hardware gate required").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Not measured before/after").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Not DSP-verified").length).toBeGreaterThan(0);
    expect(screen.getByText("loopback_calibrated")).toBeInTheDocument();
    expect(screen.getByText(/Calibration & reference-latency diagnostics/i))
      .toBeInTheDocument();
    const outcomeCard = screen
      .getByRole("heading", { name: "Acoustic Auto TA proposal" })
      .closest("section") as HTMLElement;
    expect(outcomeCard).toHaveTextContent(/absoluteLatencyClaimed: false/);
    expect(outcomeCard).toHaveTextContent(
      /commonPathLatencyCancelsInRelativeDifference: true/,
    );
    expect(screen.getByText(/All channels policy-valid \(not applied\)/i))
      .toBeInTheDocument();

    const refCard = screen
      .getByRole("heading", { level: 4, name: /REF/ })
      .closest("article") as HTMLElement;
    expect(within(refCard).getByText("Reference")).toBeInTheDocument();
    expect(
      within(refCard).getByText(/Not applicable for the reference channel/i),
    ).toBeInTheDocument();

    const spkCard = screen
      .getByRole("heading", { level: 4, name: /SPK/ })
      .closest("article") as HTMLElement;
    expect(spkCard).toHaveTextContent(/0\.1042/);
    expect(within(spkCard).getByText("relative-cross-correlation-gated"))
      .toBeInTheDocument();
    expect(within(spkCard).getAllByText("Conclusive").length).toBeGreaterThan(0);
    expect(spkCard).toHaveTextContent("313.07");
    expect(spkCard).toHaveTextContent(/count 1/);
    expect(spkCard).toHaveTextContent(/rawInTransportRange: true/);

    expect(
      screen.getAllByRole("button", { name: "Copy Repeat diagnostics CSV" }),
    ).toHaveLength(1);
    expect(
      screen.getAllByRole("button", {
        name: /Download Repeat diagnostics CSV \(auto-ta-acoustic-repeats\.csv\)/,
      }),
    ).toHaveLength(1);
    expect(
      screen.getAllByRole("button", { name: "Copy Proposal JSON" }),
    ).toHaveLength(1);
    expect(
      screen.queryByRole("button", { name: /Export JSON/i }),
    ).toBeNull();
    expect(screen.getByText(/channel,repeat_index,lag_samples/))
      .toBeInTheDocument();
    // Warnings deduplicated: human text visible, raw code once.
    expect(
      screen.getAllByText("raw_mapping_inferred"),
    ).toHaveLength(1);
    expect(
      screen.getByText(/Device raw delay mapping is INFERRED/i),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: /apply|stage|play|record/i }),
    ).toBeNull();
  });

  it("validates WAV roles, assignments, SNR and reference placement before calling", async () => {
    const stereoImpulse: MeasurementSummaryDto = {
      ...refWav,
      measurementId: "m4",
      channelLabel: "BAD",
      recordingKind: "impulse_response",
      channelCount: 2,
      sourceName: "stereo-impulse.wav",
    };
    const monoBlock: MeasurementSummaryDto = {
      ...refWav,
      measurementId: "m5",
      channelLabel: "BLOCK",
      recordingKind: "measurement_block",
      channelCount: 1,
      sourceName: "mono-block.wav",
    };
    const autoTaAcoustic = vi.fn();
    const user = userEvent.setup();
    const mocks = makeWriteClient({
      measurementList: vi.fn(async () =>
        listWith([
          csvMeasurement,
          refWav,
          spkWav,
          stereoImpulse,
          monoBlock,
        ]),
      ),
      autoTaAcoustic,
    });
    render(<AnalysisScreen client={mocks.client} />);
    await screen.findByText("5 / 32");
    await user.click(screen.getByRole("tab", { name: "Auto TA" }));
    await screen.findByRole("heading", {
      name: "Manual distance delay calculator",
    });
    await openAcousticTab(user);

    // Missing reference / assignment validation.
    await user.click(
      screen.getByRole("button", { name: /Estimate acoustic Auto TA/ }),
    );
    expect(
      await screen.findByText(/Select the reference WAV measurement/i),
    ).toBeInTheDocument();
    expect(autoTaAcoustic).not.toHaveBeenCalled();

    // Stereo impulse response rejected client-side for role/layout.
    await assignAcousticMeasurements(user, "m4", ["m4"], []);
    await user.click(
      screen.getByRole("button", { name: /Estimate acoustic Auto TA/ }),
    );
    expect(
      await screen.findByText(/must be mono/i),
    ).toBeInTheDocument();
    expect(autoTaAcoustic).not.toHaveBeenCalled();

    // Mono measurement block rejected client-side for role/layout.
    // Clear row 1 m4 and assign m2; reference m5 in row 2.
    const row1 = screen.getByRole("group", {
      name: "WAV measurements for row 1",
    });
    await user.click(
      within(row1).getByRole("checkbox", { name: /m4 · / }),
    );
    await user.click(
      within(row1).getByRole("checkbox", { name: /m2 · / }),
    );
    await user.selectOptions(
      screen.getByLabelText(/Reference WAV measurement/i),
      "m5",
    );
    const row2 = screen.getByRole("group", {
      name: "WAV measurements for row 2",
    });
    await user.click(
      within(row2).getByRole("checkbox", { name: /m5 · / }),
    );
    await user.click(
      screen.getByRole("button", { name: /Estimate acoustic Auto TA/ }),
    );
    expect(
      await screen.findByText(/must be stereo \(ch0 test input \/ ch1 measured output\)/i),
    ).toBeInTheDocument();
    expect(autoTaAcoustic).not.toHaveBeenCalled();

    // Valid raw WAV assignments, but missing repeat on a channel and reference
    // not assigned to a row / duplicate assignments.
    await user.click(
      within(row2).getByRole("checkbox", { name: /m5 · / }),
    );
    await user.click(
      within(row1).getByRole("checkbox", { name: /m2 · / }),
    );
    await user.selectOptions(
      screen.getByLabelText(/Reference WAV measurement/i),
      "m2",
    );
    await user.click(
      screen.getByRole("button", { name: /Estimate acoustic Auto TA/ }),
    );
    expect(
      await screen.findByText(/Row 2 \(SPK\): select at least one WAV repeat measurement/i),
    ).toBeInTheDocument();

    await user.click(
      within(row2).getByRole("checkbox", { name: /m3 · / }),
    );
    await user.type(screen.getByLabelText(/Channel 2 declared SNR/i), "abc");
    const latencyUncertainty = screen.getByLabelText(/Latency uncertainty \(ms/i);
    await user.type(latencyUncertainty, "xyz");
    await user.click(
      screen.getByRole("button", { name: /Estimate acoustic Auto TA/ }),
    );
    expect(
      await screen.findByText(/Row 2 \(SPK\): declared SNR must be a finite number/i),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Latency uncertainty \(ms\) must be a finite number/i),
    ).toBeInTheDocument();
    expect(autoTaAcoustic).not.toHaveBeenCalled();

    // Duplicate measurement across rows is rejected client-side.
    await user.clear(screen.getByLabelText(/Channel 2 declared SNR/i));
    await user.clear(latencyUncertainty);
    await user.click(
      within(row2).getByRole("checkbox", { name: /m2 · / }),
    );
    await user.click(screen.getByRole("button", { name: "Add acoustic channel row" }));
    const row3 = screen.getByRole("group", {
      name: "WAV measurements for row 3",
    });
    await user.click(
      within(row3).getByRole("checkbox", { name: /m2 · / }),
    );
    await user.click(
      screen.getByRole("button", { name: /Estimate acoustic Auto TA/ }),
    );
    expect(
      await screen.findByText(/assigned to more than one channel/i),
    ).toBeInTheDocument();
    expect(autoTaAcoustic).not.toHaveBeenCalled();
  });

  it("groups multiple repeats per channel and shows structured backend errors", async () => {
    const spkRepeat: MeasurementSummaryDto = {
      ...spkWav,
      measurementId: "m4",
      sourceName: "SYNTHETIC-demo-spk-repeat.wav",
    };
    const autoTaAcoustic = vi.fn(async (_request: AutoTaAcousticRequest) => makeAutoTaAcousticProposal());
    const user = userEvent.setup();
    const mocks = makeWriteClient({
      measurementList: vi.fn(async () =>
        listWith([csvMeasurement, refWav, spkWav, spkRepeat]),
      ),
      autoTaAcoustic,
    });
    render(<AnalysisScreen client={mocks.client} />);
    await screen.findByText("4 / 32");
    await user.click(screen.getByRole("tab", { name: "Auto TA" }));
    await openAcousticTab(user);
    await assignAcousticMeasurements(user, "m2", ["m2"], ["m3", "m4"]);
    await user.click(
      screen.getByRole("checkbox", { name: /referenceValidated/ }),
    );
    await user.click(screen.getByRole("checkbox", { name: /commonClockSession/ }));
    await user.type(
      screen.getByLabelText(/Latency uncertainty \(ms/i),
      "0.1",
    );
    await user.click(
      screen.getByRole("button", { name: /Estimate acoustic Auto TA/ }),
    );
    await waitFor(() => expect(autoTaAcoustic).toHaveBeenCalledTimes(1));
    expect(autoTaAcoustic.mock.calls[0][0].channels).toEqual([
      { label: "REF", measurementIds: ["m2"], declaredSnrDb: null },
      { label: "SPK", measurementIds: ["m3", "m4"], declaredSnrDb: null },
    ]);

    autoTaAcoustic.mockRejectedValueOnce(
      structuredError(
        "incompatible_measurement",
        "Acoustic Auto TA requires imported WAV measurements; measurement 'm1' is a CSV response measurement.",
        { reason: "wrong_measurement_kind" },
      ),
    );
    await user.click(
      screen.getByRole("button", { name: /Estimate acoustic Auto TA/ }),
    );
    expect(
      await screen.findByText("Acoustic Auto TA request failed"),
    ).toBeInTheDocument();
    expect(screen.getByText("incompatible_measurement")).toBeInTheDocument();
    expect(screen.getByText(/"reason": "wrong_measurement_kind"/)).toBeInTheDocument();
  });

  it("handles missing WAVs before any backend call", async () => {
    const user = userEvent.setup();
    const autoTaAcoustic = vi.fn();
    const mocks = makeWriteClient({
      measurementList: vi.fn(async () => listWith([csvMeasurement])),
      autoTaAcoustic,
    });
    render(<AnalysisScreen client={mocks.client} />);
    await screen.findByText("1 / 32");
    await user.click(screen.getByRole("tab", { name: "Auto TA" }));
    await openAcousticTab(user);
    expect(
      screen.getByText(/No WAV measurements imported yet/i),
    ).toBeInTheDocument();
    await user.click(
      screen.getByRole("button", { name: /Estimate acoustic Auto TA/ }),
    );
    expect(
      await screen.findByText(/Import WAV measurements \(impulse response or measurement block\)/i),
    ).toBeInTheDocument();
    expect(autoTaAcoustic).not.toHaveBeenCalled();
  });

  it("preserves acoustic form state and resolves in-flight responses across inner-tab switches", async () => {
    const pending = deferred<AutoTaAcousticResponse>();
    const autoTaAcoustic = vi.fn((_request: AutoTaAcousticRequest) => pending.promise);
    const { user } = await renderAutoTa({ autoTaAcoustic });
    await openAcousticTab(user);
    await assignAcousticMeasurements(user);
    await user.click(screen.getByRole("checkbox", { name: /referenceValidated/ }));
    await user.click(screen.getByRole("checkbox", { name: /commonClockSession/ }));
    await user.type(
      screen.getByLabelText(/Latency uncertainty \(ms/i),
      "0.1",
    );
    await user.click(
      screen.getByRole("button", { name: /Estimate acoustic Auto TA/ }),
    );
    expect(
      screen.getByRole("button", { name: "Estimating acoustic Auto TA…" }),
    ).toBeDisabled();
    expect(
      screen.getByRole("heading", {
        name: "Estimating relative acoustic arrival proposal…",
      }),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("tab", { name: "Manual calculator" }));
    await openAcousticTab(user);
    // Form state survives the switch.
    expect(
      (screen.getByLabelText(/Reference WAV measurement/i) as HTMLSelectElement)
        .value,
    ).toBe("m2");
    expect(
      screen.getByRole("checkbox", { name: /referenceValidated/ }),
    ).toBeChecked();
    pending.resolve(makeAutoTaAcousticProposal());
    await screen.findByRole("heading", { name: "Acoustic Auto TA proposal" });
    expect(autoTaAcoustic).toHaveBeenCalledTimes(1);
  });

  it("enforces library-aligned repeat and channel caps with visible limits", async () => {
    const wavMeasurements: MeasurementSummaryDto[] = Array.from(
      { length: 17 },
      (_, index) => ({
        ...refWav,
        measurementId: `m${index + 2}`,
        channelLabel: index === 0 ? "REF" : `SPK${index}`,
        sourceName: `SYNTHETIC-repeat-${index + 1}.wav`,
      }),
    );
    const autoTaAcoustic = vi.fn();
    const user = userEvent.setup();
    const mocks = makeWriteClient({
      measurementList: vi.fn(async () =>
        listWith([csvMeasurement, ...wavMeasurements]),
      ),
      autoTaAcoustic,
    });
    render(<AnalysisScreen client={mocks.client} />);
    await screen.findByText("18 / 32");
    await user.click(screen.getByRole("tab", { name: "Auto TA" }));
    await openAcousticTab(user);

    const limitsNote = screen
      .getByText(/Limits aligned with library defaults/i)
      .closest("p") as HTMLElement;
    expect(limitsNote).toHaveTextContent(/up to 32 channel rows/i);
    expect(limitsNote).toHaveTextContent(/16 repeat WAVs per channel/i);
    expect(limitsNote).toHaveTextContent(
      /library defaults also gate min SNR 20 dB/i,
    );

    const row2 = screen.getByRole("group", {
      name: "WAV measurements for row 2",
    });
    const checkboxes = within(row2).getAllByRole("checkbox");
    expect(checkboxes).toHaveLength(17);
    for (let index = 0; index < 16; index += 1) {
      fireEvent.click(checkboxes[index]);
    }
    await waitFor(() =>
      expect(
        screen
          .getByRole("group", { name: "WAV measurements for row 2" })
          .closest(".acoustic-channel-card"),
      ).toHaveTextContent("16 / 16"),
    );
    expect(checkboxes[16]).toBeDisabled();
    await user.click(checkboxes[16]);
    expect(checkboxes[16]).not.toBeChecked();
    expect(autoTaAcoustic).not.toHaveBeenCalled();
  });

  it("caps acoustic channel rows at the library default of 32", async () => {
    const autoTaAcoustic = vi.fn();
    const user = userEvent.setup();
    const mocks = makeWriteClient({
      measurementList: vi.fn(async () => listWith([csvMeasurement, refWav, spkWav])),
      autoTaAcoustic,
    });
    render(<AnalysisScreen client={mocks.client} />);
    await screen.findByText("3 / 32");
    await user.click(screen.getByRole("tab", { name: "Auto TA" }));
    await openAcousticTab(user);

    const addButton = screen.getByRole("button", {
      name: "Add acoustic channel row",
    });
    for (let index = 0; index < 30; index += 1) {
      fireEvent.click(addButton);
    }
    await waitFor(() =>
      expect(addButton).toBeDisabled(),
    );
    expect(
      screen.getByText("32 / 32 acoustic channel rows."),
    ).toBeInTheDocument();
    expect(autoTaAcoustic).not.toHaveBeenCalled();
  });

  it("renders new acoustic refusal reasons safely with human wording and raw details", async () => {
    const reasons = [
      "SPK repeat[0] has no samples outside the peak exclusion window; SNR cannot be measured",
      "sequential capture requires at least 2 repeats per channel to measure drift; got 1",
      "SPK repeat[0] ambiguous peak: peak-to-sidelobe 0.03 dB < 6 dB",
    ];
    const autoTaAcoustic = vi.fn(async (_request: AutoTaAcousticRequest) =>
      makeAutoTaAcousticRefusal({
        refusalReasons: reasons,
        refusal: {
          reasons,
          proposalCreated: false,
          hardwareWriteAttempted: false,
          autoApply: false,
          policyNote:
            "No acoustic time-alignment proposal created; unreliable/invalid inputs refused with reasons, no guessed delay, no clamping; no hardware write attempted.",
        },
        exportCsv:
          "reason_index,reason\n0,SPK repeat[0] has no samples outside the peak exclusion window; SNR cannot be measured\n",
      }),
    );
    const { user } = await renderAutoTa({ autoTaAcoustic });
    await openAcousticTab(user);
    await assignAcousticMeasurements(user);
    await user.click(
      screen.getByRole("button", { name: /Estimate acoustic Auto TA/ }),
    );
    expect(
      await screen.findByRole("heading", {
        name: /Acoustic Auto TA refused — no proposal created/i,
      }),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/SNR not measurable — the trace is too short/i),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Sequential drift not measurable — at least 2 repeats/i),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Ambiguous acoustic peak — competing\/close arrivals/i),
    ).toBeInTheDocument();
    expect(
      screen.getByText(
        /SPK repeat\[0\] has no samples outside the peak exclusion window/i,
      ),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/SPK repeat\[0\] ambiguous peak: peak-to-sidelobe 0\.03 dB/i),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("heading", { name: "Acoustic Auto TA proposal" }),
    ).toBeNull();
    expect(
      screen.getAllByRole("button", { name: "Copy Refusal JSON" }),
    ).toHaveLength(1);
    expect(
      screen.getAllByRole("button", { name: "Copy Refusal CSV" }),
    ).toHaveLength(1);
  });

  it("preserves manual and acoustic inner-section form state across switches", async () => {
    const { user } = await renderAutoTa();
    const temp = screen.getByLabelText(/Temperature/);
    await user.clear(temp);
    await user.type(temp, "21.5");
    await openAcousticTab(user);
    await user.selectOptions(
      screen.getByLabelText(/Reference WAV measurement/i),
      "m2",
    );
    await user.click(screen.getByRole("tab", { name: "Manual calculator" }));
    expect((screen.getByLabelText(/Temperature/) as HTMLInputElement).value).toBe(
      "21.5",
    );
    await openAcousticTab(user);
    expect(
      (screen.getByLabelText(/Reference WAV measurement/i) as HTMLSelectElement)
        .value,
    ).toBe("m2");
  });
});
