import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { AnalysisScreen } from "../components/AnalysisScreen";
import {
  MAX_CSV_CONTENT_BYTES,
  encodePcm16MonoWav,
  makeSyntheticImpulseSamples,
} from "../components/analysis/analysisUtils";
import type {
  MeasurementImportCsvRequest,
  MeasurementImportWavRequest,
  MeasurementListResponse,
  MeasurementPreviewResponse,
  MeasurementSummaryDto,
} from "../api/types";
import {
  clone,
  makeMeasurementImportCsv,
  makeMeasurementImportWav,
  makeMeasurementList,
  makeMeasurementPreviewCsv,
  makeMeasurementPreviewWav,
  makeWriteClient,
  structuredError,
} from "./writeClientFixtures";

const listGolden = makeMeasurementList();
const csvMeasurement = listGolden.measurements[0];
const wavMeasurement = listGolden.measurements[1];

function listWith(
  measurements: MeasurementSummaryDto[],
  overrides: Partial<MeasurementListResponse> = {},
): MeasurementListResponse {
  return makeMeasurementList({
    count: measurements.length,
    measurements,
    totalStoredBytes:
      measurements.length * 900,
    ...overrides,
  });
}

function renderAndWait(
  overrides: Parameters<typeof makeWriteClient>[0] = {},
) {
  const mocks = makeWriteClient(overrides);
  render(<AnalysisScreen client={mocks.client} />);
  return mocks;
}

async function waitForListCount(count: number) {
  await screen.findByText(`${count} / 32`);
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

describe("Analysis Measurements workspace", () => {
  it("shows offline scope, session-only storage note and loading -> empty states", async () => {
    const pending = deferred<MeasurementListResponse>();
    const mocks = makeWriteClient({
      measurementList: vi.fn(() => pending.promise),
    });
    render(<AnalysisScreen client={mocks.client} />);

    expect(
      screen.getByRole("heading", { level: 1, name: "Analysis" }),
    ).toBeInTheDocument();
    const page = screen.getByRole("region", { name: "Analysis" });
    expect(page).toHaveTextContent(
      /Analysis commands perform zero device\/simulator reads or writes/i,
    );
    expect(page).toHaveTextContent(
      /read locally in the browser renderer \(FileReader\/file picker\)/i,
    );
    expect(page).toHaveTextContent(/browser Copy\/Download only/i);
    expect(page).toHaveTextContent(
      /browser may save a downloaded file where you choose/i,
    );
    expect(page).not.toHaveTextContent(/no filesystem/i);
    expect(page).not.toHaveTextContent(/no file system write/i);
    expect(page).toHaveTextContent(
      /SPL calibration validation is not implemented in this offline build/i,
    );
    expect(screen.getByText("Proposal only")).toBeInTheDocument();
    expect(screen.getByText("No device writes")).toBeInTheDocument();
    expect(screen.getByText("Hardware gate required")).toBeInTheDocument();
    expect(screen.getByText("Not measured before/after")).toBeInTheDocument();
    expect(screen.getByText("Not DSP-verified")).toBeInTheDocument();
    expect(
      screen.getAllByText(/held only in memory for this application session/i)
        .length,
    ).toBeGreaterThan(0);
    expect(screen.getByText("Loading imported measurements…")).toBeInTheDocument();

    pending.resolve(listWith([]));
    expect(
      await screen.findByText(/No measurements imported in this app session/i),
    ).toBeInTheDocument();
    await waitForListCount(0);
  });

  it("shows structured list error and retries", async () => {
    const user = userEvent.setup();
    const measurementList = vi
      .fn()
      .mockRejectedValueOnce(
        structuredError("analysis_unavailable", "Store temporarily unavailable.", {
          reason: "busy",
        }),
      )
      .mockResolvedValueOnce(listWith([csvMeasurement]));
    const mocks = makeWriteClient({ measurementList });
    render(<AnalysisScreen client={mocks.client} />);

    expect(
      await screen.findByText("Measurement list unavailable"),
    ).toBeInTheDocument();
    expect(screen.getByText("analysis_unavailable")).toBeInTheDocument();
    expect(screen.getByText("Store temporarily unavailable.")).toBeInTheDocument();
    expect(
      screen.getByText(/"reason": "busy"/),
    ).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: "Retry measurement list" }),
    );
    await waitForListCount(1);
    expect(measurementList).toHaveBeenCalledTimes(2);
  });

  it("imports pasted CSV text and refreshes the list", async () => {
    const user = userEvent.setup();
    const imported = makeMeasurementImportCsv();
    const measurementImportCsv = vi.fn(async (_request: MeasurementImportCsvRequest) => imported);
    const measurementList = vi
      .fn()
      .mockResolvedValueOnce(listWith([]))
      .mockResolvedValue(listWith([csvMeasurement]));
    const mocks = makeWriteClient({ measurementList, measurementImportCsv });
    render(<AnalysisScreen client={mocks.client} />);
    await waitForListCount(0);

    const csv = [
      "# sample_rate_hz: 48000",
      "frequency_hz,magnitude_db",
      "100,0",
      "1000,-1.5",
      "4000,-3",
      "10000,-6",
    ].join("\n");
    await user.type(screen.getByLabelText(/CSV source name \(optional\)/i), "my.csv");
    await user.type(
      screen.getByLabelText(/CSV channel label \(optional\)/i),
      "H1",
    );
    await user.click(screen.getByLabelText(/CSV response text/i));
    await user.paste(csv);
    await user.click(screen.getByRole("button", { name: "Import CSV response" }));

    await waitFor(() => expect(measurementImportCsv).toHaveBeenCalledTimes(1));
    expect(measurementImportCsv).toHaveBeenCalledWith({
      content: csv,
      sourceName: "my.csv",
      channelLabel: "H1",
    });
    expect(
      await screen.findByText(/Imported m1 \(csv_response/),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Levels are uncalibrated\/relative \(not SPL\)/),
    ).toBeInTheDocument();
    await waitForListCount(1);
    expect((screen.getByLabelText(/CSV response text/i) as HTMLTextAreaElement).value).toBe("");
  });

  it("loads a .csv file locally via FileReader and sends it on import", async () => {
    const user = userEvent.setup();
    const measurementImportCsv = vi.fn(
      async (_request: MeasurementImportCsvRequest) =>
        makeMeasurementImportCsv({
          measurement: { ...csvMeasurement, sourceName: "local-response.csv" },
        }),
    );
    const mocks = makeWriteClient({
      measurementList: vi.fn(async () => listWith([])),
      measurementImportCsv,
    });
    render(<AnalysisScreen client={mocks.client} />);
    await waitForListCount(0);

    const content =
      "# source: local-synthetic\nfrequency_hz,magnitude_db\n100,0\n200,1\n400,2\n800,3\n";
    const file = new File([content], "local-response.csv", {
      type: "text/csv",
    });
    await user.upload(screen.getByLabelText(/Choose CSV file/i), file);
    await waitFor(() =>
      expect(
        (screen.getByLabelText(/CSV response text/i) as HTMLTextAreaElement)
          .value,
      ).toBe(content),
    );
    expect(screen.getByText(/Loaded "local-response\.csv" locally via FileReader/)).toBeInTheDocument();
    expect(
      (screen.getByLabelText(/CSV source name \(optional\)/i) as HTMLInputElement)
        .value,
    ).toBe("local-response.csv");

    await user.click(screen.getByRole("button", { name: "Import CSV response" }));
    await waitFor(() => expect(measurementImportCsv).toHaveBeenCalledTimes(1));
    expect(measurementImportCsv).toHaveBeenCalledWith({
      content,
      sourceName: "local-response.csv",
      channelLabel: null,
    });
  });

  it("loads the clearly-labeled SYNTHETIC demo CSV and rejects empty input", async () => {
    const user = userEvent.setup();
    const measurementImportCsv = vi.fn(
      async (_request: MeasurementImportCsvRequest) => makeMeasurementImportCsv(),
    );
    const mocks = makeWriteClient({
      measurementList: vi.fn(async () => listWith([])),
      measurementImportCsv,
    });
    render(<AnalysisScreen client={mocks.client} />);
    await waitForListCount(0);

    await user.click(screen.getByRole("button", { name: "Import CSV response" }));
    expect(
      await screen.findByText(/Paste CSV response text or choose a \.csv file first/i),
    ).toBeInTheDocument();
    expect(measurementImportCsv).not.toHaveBeenCalled();

    await user.click(
      screen.getByRole("button", {
        name: /Load SYNTHETIC demo CSV \(not hardware capture\)/i,
      }),
    );
    expect(
      screen.getByText(/Loaded SYNTHETIC nominal demo CSV/i),
    ).toBeInTheDocument();
    expect(
      (screen.getByLabelText(/CSV source name \(optional\)/i) as HTMLInputElement)
        .value,
    ).toBe("SYNTHETIC-demo-response.csv");
    expect(
      (screen.getByLabelText(/CSV response text/i) as HTMLTextAreaElement).value,
    ).toContain("SYNTHETIC-demo-response-not-hardware-capture");

    await user.click(screen.getByRole("button", { name: "Import CSV response" }));
    await waitFor(() => expect(measurementImportCsv).toHaveBeenCalledTimes(1));
    expect(measurementImportCsv.mock.calls[0][0].sourceName).toBe(
      "SYNTHETIC-demo-response.csv",
    );
    expect(measurementImportCsv.mock.calls[0][0].channelLabel).toBe("H1");
  });

  it("guards CSV size (>2 MiB) before calling the backend, for text and file", async () => {
    const user = userEvent.setup();
    const measurementImportCsv = vi.fn();
    const mocks = makeWriteClient({
      measurementList: vi.fn(async () => listWith([])),
      measurementImportCsv,
    });
    render(<AnalysisScreen client={mocks.client} />);
    await waitForListCount(0);

    const bigText = "x".repeat(MAX_CSV_CONTENT_BYTES + 1);
    fireEvent.change(screen.getByLabelText(/CSV response text/i), {
      target: { value: bigText },
    });
    await user.click(screen.getByRole("button", { name: "Import CSV response" }));
    expect(
      await screen.findByText(/CSV text exceeds the 2097152 byte \(2 MiB\) import cap/i),
    ).toBeInTheDocument();
    expect(measurementImportCsv).not.toHaveBeenCalled();

    const bigFile = new File(
      [new Uint8Array(MAX_CSV_CONTENT_BYTES + 1)],
      "oversize.csv",
      { type: "text/csv" },
    );
    await user.upload(screen.getByLabelText(/Choose CSV file/i), bigFile);
    expect(
      await screen.findByText(/CSV file is 2097153 bytes/i),
    ).toBeInTheDocument();
    expect(measurementImportCsv).not.toHaveBeenCalled();
  });

  it("shows structured CSV import errors safely without crashing", async () => {
    const user = userEvent.setup();
    const measurementImportCsv = vi.fn(async () => {
      throw structuredError(
        "measurement_import_rejected",
        "CSV measurement rejected: invalid number on line 2.",
        { format: "csv", reason: "invalid_number", line: 2, column: 2 },
      );
    });
    const mocks = makeWriteClient({
      measurementList: vi.fn(async () => listWith([])),
      measurementImportCsv,
    });
    render(<AnalysisScreen client={mocks.client} />);
    await waitForListCount(0);

    await user.click(screen.getByLabelText(/CSV response text/i));
    await user.paste("frequency_hz,magnitude_db\n100,abc\n");
    await user.click(screen.getByRole("button", { name: "Import CSV response" }));
    expect(
      await screen.findByText("CSV response import rejected"),
    ).toBeInTheDocument();
    expect(screen.getByText("measurement_import_rejected")).toBeInTheDocument();
    expect(
      screen.getByText(/invalid number on line 2/i),
    ).toBeInTheDocument();
    expect(screen.getByText(/"reason": "invalid_number"/)).toBeInTheDocument();
  });

  it("reads a .wav ArrayBuffer, base64-encodes it and calls measurementImportWav", async () => {
    const user = userEvent.setup();
    const measurementImportWav = vi.fn(
      async (_request: MeasurementImportWavRequest) => makeMeasurementImportWav(),
    );
    const mocks = makeWriteClient({
      measurementList: vi.fn(async () => listWith([])),
      measurementImportWav,
    });
    render(<AnalysisScreen client={mocks.client} />);
    await waitForListCount(0);

    const wavBytes = encodePcm16MonoWav(
      makeSyntheticImpulseSamples(128, 64, 1),
      48_000,
    );
    const file = new File([wavBytes.buffer as ArrayBuffer], "impulse.wav", {
      type: "audio/wav",
    });
    await user.type(
      screen.getByLabelText(/WAV channel label \(optional\)/i),
      "REF",
    );
    await user.selectOptions(
      screen.getByLabelText(/Recording role/i),
      "measurement_block",
    );
    await user.upload(screen.getByLabelText(/Choose WAV file/i), file);

    await waitFor(() => expect(measurementImportWav).toHaveBeenCalledTimes(1));
    const request = measurementImportWav.mock.calls[0][0];
    expect(request.recordingKind).toBe("measurement_block");
    expect(request.sourceName).toBe("impulse.wav");
    expect(request.channelLabel).toBe("REF");
    expect(typeof request.contentBase64).toBe("string");
    expect(atob(request.contentBase64).slice(0, 4)).toBe("RIFF");
    expect(
      await screen.findByText(/Imported m2 \(impulse_response/),
    ).toBeInTheDocument();
  });

  it("guards WAV encoded size (>4 MiB base64) before reading or calling", async () => {
    const user = userEvent.setup();
    const measurementImportWav = vi.fn();
    const mocks = makeWriteClient({
      measurementList: vi.fn(async () => listWith([])),
      measurementImportWav,
    });
    render(<AnalysisScreen client={mocks.client} />);
    await waitForListCount(0);

    const bigWav = new File(
      [new Uint8Array(3 * 1024 * 1024 + 1)],
      "huge.wav",
      { type: "audio/wav" },
    );
    await user.upload(screen.getByLabelText(/Choose WAV file/i), bigWav);
    expect(
      await screen.findByText(/exceeding the 4194304 byte \(4 MiB\) encoded cap/i),
    ).toBeInTheDocument();
    expect(measurementImportWav).not.toHaveBeenCalled();
  });

  it("surfaces structured WAV import errors and imports the labeled SYNTHETIC impulse pair", async () => {
    const user = userEvent.setup();
    const measurementImportWav = vi
      .fn(async (_request: MeasurementImportWavRequest) =>
        makeMeasurementImportWav(),
      )
      .mockRejectedValueOnce(
        structuredError(
          "measurement_import_rejected",
          "WAV measurement rejected: not a RIFF/WAVE file.",
          { format: "wav", reason: "invalid_riff_header" },
        ),
      )
      .mockResolvedValueOnce(makeMeasurementImportWav())
      .mockResolvedValueOnce(
        makeMeasurementImportWav({
          measurement: {
            ...wavMeasurement,
            measurementId: "m3",
            channelLabel: "SPK",
            sourceName: "SYNTHETIC-demo-spk-impulse.wav",
          },
        }),
      );
    const mocks = makeWriteClient({
      measurementList: vi.fn(async () => listWith([])),
      measurementImportWav,
    });
    render(<AnalysisScreen client={mocks.client} />);
    await waitForListCount(0);

    const badFile = new File(["not-a-wav"], "bad.wav", { type: "audio/wav" });
    await user.upload(screen.getByLabelText(/Choose WAV file/i), badFile);
    expect(
      await screen.findByText("WAV import rejected"),
    ).toBeInTheDocument();
    expect(screen.getByText(/not a RIFF\/WAVE file/i)).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", {
        name: /Import SYNTHETIC impulse pair/i,
      }),
    );
    await waitFor(() => expect(measurementImportWav).toHaveBeenCalledTimes(3));
    expect(measurementImportWav.mock.calls[1][0]).toMatchObject({
      recordingKind: "impulse_response",
      sourceName: "SYNTHETIC-demo-ref-impulse.wav",
      channelLabel: "REF",
    });
    expect(measurementImportWav.mock.calls[2][0]).toMatchObject({
      recordingKind: "impulse_response",
      sourceName: "SYNTHETIC-demo-spk-impulse.wav",
      channelLabel: "SPK",
    });
    expect(
      await screen.findByText(/Imported SYNTHETIC demo impulse pair: REF=m2, SPK=m3/i),
    ).toBeInTheDocument();
  });

  it("lists measurements with uncalibrated flags, limits and session-only messaging", async () => {
    const measurementList = vi.fn(async () =>
      listWith([csvMeasurement, wavMeasurement]),
    );
    renderAndWait({ measurementList });
    await waitForListCount(2);
    const cards = screen.getAllByRole("article");
    expect(cards).toHaveLength(2);

    const csvCard = screen
      .getByRole("heading", { name: /m1 · csv_response/ })
      .closest("article") as HTMLElement;
    expect(within(csvCard).getByText(/calibratedSpl: false/)).toBeInTheDocument();
    expect(
      within(csvCard).getByText(/calibrationValidated: false/),
    ).toBeInTheDocument();
    expect(within(csvCard).getByText(/8 points/)).toBeInTheDocument();
    expect(within(csvCard).getByText(/dB/)).toBeInTheDocument();
    expect(within(csvCard).getByText(/uncalibrated\/relative, not SPL/)).toBeInTheDocument();

    const wavCard = screen
      .getByRole("heading", { name: /m2 · wav · impulse_response/ })
      .closest("article") as HTMLElement;
    expect(within(wavCard).getByText(/1 channels/)).toBeInTheDocument();
    expect(within(wavCard).getByText(/128 frames/)).toBeInTheDocument();
    expect(within(wavCard).getByText(/2\.667 ms/)).toBeInTheDocument();
    expect(within(wavCard).getByText(/peak \|x\|/)).toBeInTheDocument();
    expect(within(wavCard).getByText(/Channel REF/)).toBeInTheDocument();

    expect(
      screen.getByText(/In-memory app session only; lost on exit/),
    ).toBeInTheDocument();
    expect(measurementList).toHaveBeenCalledTimes(1);
  });

  it("previews CSV and WAV measurements with bounded SVG charts and accessible tables", async () => {
    const user = userEvent.setup();
    const measurementPreview = vi.fn(async ({ measurementId }: { measurementId: string }) =>
      measurementId === "m2"
        ? makeMeasurementPreviewWav()
        : makeMeasurementPreviewCsv(),
    );
    renderAndWait({
      measurementList: vi.fn(async () => listWith([csvMeasurement, wavMeasurement])),
      measurementPreview,
    });
    await waitForListCount(2);

    await user.click(screen.getByRole("button", { name: "Preview m1" }));
    await waitFor(() =>
      expect(measurementPreview).toHaveBeenCalledWith({ measurementId: "m1" }),
    );
    const chart = await screen.findByRole("img", {
      name: /CSV frequency response preview \(uncalibrated dB vs log frequency\)/i,
    });
    expect(chart.tagName.toLowerCase()).toBe("svg");
    expect(screen.getByText(/8 \/ 8 points \(cap 256\)/)).toBeInTheDocument();
    expect(
      screen.getByText(/Uncalibrated\/nominal preview/i),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/CSV frequency response preview \(uncalibrated dB vs log frequency\)/i, {
        selector: "title",
      }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("table", { name: /Bounded CSV preview points/i }),
    ).toBeInTheDocument();
    expect(screen.getByText("10000")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Preview m2" }));
    const wavChart = await screen.findByRole("img", {
      name: /WAV waveform preview \(channel 0 amplitude vs time\)/i,
    });
    expect(wavChart.tagName.toLowerCase()).toBe("svg");
    expect(screen.getByText(/128 \/ 128 points \(cap 256\)/)).toBeInTheDocument();
    expect(
      screen.getByText(/channel-0 amplitude versus time/i),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("table", { name: /Bounded channel-0 waveform preview points/i }),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/No audio playback or capture/i),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/the browser may save the file where you choose/i),
    ).toBeInTheDocument();
    expect(
      screen.queryByText(/no file system write/i),
    ).toBeNull();
  });

  it("preserves measurement form and preview state across Analysis sub-tab switches", async () => {
    const user = userEvent.setup();
    const measurementPreview = vi.fn(async () => makeMeasurementPreviewCsv());
    renderAndWait({
      measurementList: vi.fn(async () => listWith([csvMeasurement])),
      measurementPreview,
    });
    await waitForListCount(1);

    await user.click(screen.getByLabelText(/CSV source name \(optional\)/i));
    await user.paste("kept-source.csv");
    await user.click(screen.getByRole("button", { name: "Preview m1" }));
    await screen.findByRole("img", {
      name: /CSV frequency response preview/i,
    });

    await user.click(screen.getByRole("tab", { name: "Auto EQ" }));
    await screen.findByRole("heading", { name: "Auto EQ workspace" });
    await user.click(screen.getByRole("tab", { name: "Measurements" }));
    expect(
      screen.getByRole("img", { name: /CSV frequency response preview/i }),
    ).toBeInTheDocument();
    expect(
      (
        screen.getByLabelText(/CSV source name \(optional\)/i) as HTMLInputElement
      ).value,
    ).toBe("kept-source.csv");
  });

  it("shows preview errors and ignores stale slow preview responses (race guard)", async () => {
    const user = userEvent.setup();
    const first = deferred<MeasurementPreviewResponse>();
    const second = deferred<MeasurementPreviewResponse>();
    const measurementPreview = vi
      .fn()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    renderAndWait({
      measurementList: vi.fn(async () => listWith([csvMeasurement, wavMeasurement])),
      measurementPreview,
    });
    await waitForListCount(2);

    await user.click(screen.getByRole("button", { name: "Preview m1" }));
    await user.click(screen.getByRole("button", { name: "Preview m2" }));
    expect(measurementPreview).toHaveBeenCalledTimes(2);

    second.resolve(makeMeasurementPreviewWav());
    await screen.findByRole("img", {
      name: /WAV waveform preview/i,
    });
    // Stale first response resolves later and must be ignored.
    first.resolve(makeMeasurementPreviewCsv());
    await waitFor(() =>
      expect(
        screen.getByRole("img", { name: /WAV waveform preview/i }),
      ).toBeInTheDocument(),
    );
    expect(
      screen.queryByRole("img", { name: /CSV frequency response preview/i }),
    ).toBeNull();

    // Preview error path (structured) with retry.
    measurementPreview.mockRejectedValueOnce(
      structuredError("measurement_not_found", "Measurement m2 was not found.", {
        measurementId: "m2",
      }),
    );
    await user.click(screen.getByRole("button", { name: "Preview m2" }));
    expect(
      await screen.findByText("Preview unavailable for m2"),
    ).toBeInTheDocument();
    expect(screen.getByText("measurement_not_found")).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Retry preview m2" }),
    ).toBeInTheDocument();
  });

  it("deletes a measurement only after inline confirmation, clears preview and refreshes", async () => {
    const user = userEvent.setup();
    const measurementDelete = vi.fn(async () =>
      clone({
        ...listGolden,
        deletedMeasurementId: "m1",
        remainingCount: 1,
      }),
    );
    const measurementPreview = vi.fn(async () => makeMeasurementPreviewCsv());
    const measurementList = vi
      .fn()
      .mockResolvedValueOnce(listWith([csvMeasurement, wavMeasurement]))
      .mockResolvedValueOnce(listWith([wavMeasurement]));
    renderAndWait({ measurementList, measurementDelete, measurementPreview });
    await waitForListCount(2);

    await user.click(screen.getByRole("button", { name: "Preview m1" }));
    await screen.findByRole("img", { name: /CSV frequency response preview/i });

    await user.click(screen.getByRole("button", { name: "Delete m1" }));
    expect(measurementDelete).not.toHaveBeenCalled();
    expect(
      screen.getByRole("group", { name: "Confirm delete m1" }),
    ).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Cancel delete m1" }));
    expect(
      screen.queryByRole("button", { name: "Confirm delete m1" }),
    ).toBeNull();
    expect(measurementDelete).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Delete m1" }));
    await user.click(screen.getByRole("button", { name: "Confirm delete m1" }));
    await waitFor(() =>
      expect(measurementDelete).toHaveBeenCalledWith({ measurementId: "m1" }),
    );
    expect(
      await screen.findByText(/Deleted m1 from the in-memory session store \(1 remaining\)/i),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("img", { name: /CSV frequency response preview/i }),
    ).toBeNull();
    await waitForListCount(1);
    expect(measurementList).toHaveBeenCalledTimes(2);
  });

  it("surfaces structured delete errors without removing the row", async () => {
    const user = userEvent.setup();
    const measurementDelete = vi.fn(async () => {
      throw structuredError("measurement_not_found", "Measurement m1 was not found.");
    });
    renderAndWait({
      measurementList: vi.fn(async () => listWith([csvMeasurement])),
      measurementDelete,
    });
    await waitForListCount(1);

    await user.click(screen.getByRole("button", { name: "Delete m1" }));
    await user.click(screen.getByRole("button", { name: "Confirm delete m1" }));
    expect(
      await screen.findByText("Measurement delete failed"),
    ).toBeInTheDocument();
    expect(screen.getByText("measurement_not_found")).toBeInTheDocument();
    expect(
      screen.getByRole("heading", { name: /m1 · csv_response/ }),
    ).toBeInTheDocument();
  });

  it("ignores a stale initial list race when an import refresh resolves first", async () => {
    const user = userEvent.setup();
    const initialList = deferred<MeasurementListResponse>();
    const refreshedList = deferred<MeasurementListResponse>();
    const measurementList = vi
      .fn()
      .mockReturnValueOnce(initialList.promise)
      .mockReturnValueOnce(refreshedList.promise);
    const measurementImportCsv = vi.fn(async () => makeMeasurementImportCsv());
    renderAndWait({ measurementList, measurementImportCsv });

    // Forms remain available while the initial list request is pending.
    await user.click(screen.getByLabelText(/CSV response text/i));
    await user.paste("frequency_hz,magnitude_db\n100,0\n");
    await user.click(screen.getByRole("button", { name: "Import CSV response" }));
    await waitFor(() => expect(measurementImportCsv).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(measurementList).toHaveBeenCalledTimes(2));

    refreshedList.resolve(listWith([csvMeasurement]));
    await waitForListCount(1);
    initialList.resolve(listWith([]));
    await waitFor(() => expect(measurementList).toHaveBeenCalledTimes(2));
    expect(
      screen.getByRole("heading", { name: /m1 · csv_response/ }),
    ).toBeInTheDocument();
    expect(
      screen.queryByText(/No measurements imported in this app session/i),
    ).toBeNull();
  });
});
