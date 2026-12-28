import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import connectionGolden from "../../contracts/connection.json";
import diagnosticsGolden from "../../contracts/diagnostics.json";
import diagnosticsExportGolden from "../../contracts/diagnostics_export.json";
import diagnosticsTraceGolden from "../../contracts/diagnostics_trace.json";
import overviewGolden from "../../contracts/overview.json";
import channelGolden from "../../contracts/read_channel_h1.json";
import presetListGolden from "../../contracts/preset_list.json";
import presetLoadSnapshotGolden from "../../contracts/preset_load_snapshot.json";
import { App } from "../App";
import type { StudioBackendClient, StudioClient } from "../api/client";
import type {
  ChannelReadResponse,
  ConnectionResponse,
  DiagnosticsExportResponse,
  DiagnosticsResponse,
  DiagnosticsTraceResponse,
  OverviewResponse,
  PresetListResponse,
  PresetLoadSnapshotResponse,
  StudioError,
} from "../api/types";
import { CHANNEL_LABELS_STORAGE_KEY } from "../channelLabels";

const connectionData = connectionGolden as unknown as ConnectionResponse;
const diagnosticsData = diagnosticsGolden as unknown as DiagnosticsResponse;
const diagnosticsTraceData =
  diagnosticsTraceGolden as unknown as DiagnosticsTraceResponse;
const diagnosticsExportData =
  diagnosticsExportGolden as unknown as DiagnosticsExportResponse;
const presetLoadSnapshotData =
  presetLoadSnapshotGolden as unknown as PresetLoadSnapshotResponse;
const overviewData = overviewGolden as unknown as OverviewResponse;
const channelData = channelGolden as unknown as ChannelReadResponse;
const presetListData = presetListGolden as unknown as PresetListResponse;

beforeEach(() => {
  window.localStorage.clear();
});

function channelCard(channel: string): HTMLElement {
  const heading = screen.getByRole("heading", { level: 3, name: channel });
  const card = heading.closest("article");
  if (!card) {
    throw new Error(`Missing overview card for ${channel}`);
  }
  return card;
}

function channelResponseFor(channel: string): ChannelReadResponse {
  const number = Number.parseInt(channel.replace(/^H/i, ""), 10);
  return {
    ...channelData,
    channel: `H${number}`,
    channelNumber: number,
    blockIndex: number - 1,
  };
}

function mockClient(overrides: Partial<StudioBackendClient> = {}) {
  const connection = vi.fn(async () => connectionData);
  const diagnostics = vi.fn(async () => diagnosticsData);
  const diagnosticsTrace = vi.fn(async () => diagnosticsTraceData);
  const diagnosticsExport = vi.fn(async () => diagnosticsExportData);
  const readChannel = vi.fn(async (channel: string) =>
    channelResponseFor(channel),
  );
  const overview = vi.fn(async () => overviewData);
  const presetsList = vi.fn(async () => presetListData);
  const presetLoadSnapshot = vi.fn(async () => presetLoadSnapshotData);
  const client: StudioBackendClient = {
    connection,
    diagnostics,
    diagnosticsTrace,
    diagnosticsExport,
    readChannel,
    overview,
    snapshotCapture: vi.fn(),
    presetsList,
    presetSave: vi.fn(),
    presetGet: vi.fn(),
    presetDelete: vi.fn(),
    presetLoadSnapshot,
    compare: vi.fn(),
    planApply: vi.fn(),
    executePlan: vi.fn(),
    verifyState: vi.fn(),
    planRestore: vi.fn(),
    executeRestore: vi.fn(),
    measurementImportCsv: vi.fn(),
    measurementImportWav: vi.fn(),
    measurementList: vi.fn(),
    measurementPreview: vi.fn(),
    measurementDelete: vi.fn(),
    autoEqPropose: vi.fn(),
    autoTaManual: vi.fn(),
    autoTaAcoustic: vi.fn(),
    ...overrides,
  };
  return {
    client,
    connection: client.connection as typeof connection,
    diagnostics: client.diagnostics as typeof diagnostics,
    diagnosticsTrace: client.diagnosticsTrace as typeof diagnosticsTrace,
    diagnosticsExport: client.diagnosticsExport as typeof diagnosticsExport,
    readChannel: client.readChannel as typeof readChannel,
    overview: client.overview as typeof overview,
    presetsList: client.presetsList as typeof presetsList,
    presetLoadSnapshot: client.presetLoadSnapshot as typeof presetLoadSnapshot,
  };
}

describe("ZAC Studio connection shell", () => {
  it("shows Offline Demo / Simulator identity, fixtures and read-only state", async () => {
    const { client, connection } = mockClient();
    render(<App client={client} />);

    expect(screen.getByRole("banner")).toBeInTheDocument();
    expect(
      screen.getByRole("navigation", { name: /studio sections/i }),
    ).toBeInTheDocument();
    expect(screen.getByRole("main")).toBeInTheDocument();
    expect(
      screen.getByRole("heading", { level: 1, name: "Connection" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("link", { name: /skip to main content/i }),
    ).toHaveAttribute("href", "#main-content");

    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    for (const label of [
      "Connection",
      "Overview",
      "Mixer",
      "PEQ",
      "Crossover",
      "Time Alignment",
      "Presets",
      "Diagnostics",
      "Analysis",
    ]) {
      expect(within(nav).getByText(label)).toBeInTheDocument();
    }
    expect(
      within(nav).getByRole("button", { name: /Connection/ }),
    ).toHaveAttribute("aria-current", "page");
    expect(within(nav).getAllByRole("button")).toHaveLength(9);

    // Loading state first, then resolved simulator connection.
    const readyDeviceRegion = await screen.findByRole("region", {
      name: /device identity/i,
    });
    expect(within(readyDeviceRegion).getByText("0483:5750")).toBeInTheDocument();
    expect(
      within(readyDeviceRegion).getByText("ZAC009-SIMULATOR"),
    ).toBeInTheDocument();
    expect(connection).toHaveBeenCalledTimes(1);

    // Explicit simulated + read-only labelling in header and banner.
    expect(screen.getByText("Offline Demo · Simulator")).toBeInTheDocument();
    expect(screen.getByText("Device reads: read-only")).toBeInTheDocument();
    expect(screen.getByText("Simulated device")).toBeInTheDocument();
    expect(screen.getByText(/This is not real hardware/i)).toBeInTheDocument();
    expect(screen.getAllByText("Read-only").length).toBeGreaterThan(1);
    expect(
      screen.queryByText("Simulator writes: explicit confirm"),
    ).toBeNull();
    expect(screen.queryByText(/Connected to real hardware/i)).toBeNull();

    const deviceRegion = screen.getByRole("region", {
      name: /device identity/i,
    });
    expect(within(deviceRegion).getByText("0483:5750")).toBeInTheDocument();
    expect(within(deviceRegion).getByText("MLPH-EV1.03")).toBeInTheDocument();
    expect(
      within(deviceRegion).getByText("ZAC009-SIMULATOR"),
    ).toBeInTheDocument();
    expect(within(deviceRegion).getByText("unknown")).toBeInTheDocument();
    expect(within(deviceRegion).getByText("mode: null")).toBeInTheDocument();
    expect(within(deviceRegion).getByText("Read-only")).toBeInTheDocument();
    expect(within(deviceRegion).getByText("ready")).toBeInTheDocument();

    const protocolRegion = screen.getByRole("region", {
      name: /session & protocol/i,
    });
    expect(within(protocolRegion).getByText(/64 bytes per report/i)).toBeInTheDocument();
    expect(
      within(protocolRegion).getByText(/A2\/09\/04/),
    ).toBeInTheDocument();
    expect(
      within(protocolRegion).getAllByText("false · not proven"),
    ).toHaveLength(3);
    expect(
      within(protocolRegion).queryByText(/true · claimed/),
    ).toBeNull();

    const fixturesRegion = screen.getByRole("region", {
      name: /tracked fixture bundle/i,
    });
    expect(
      within(fixturesRegion).getByText(
        "python-zac009/export-01/bank-03.bin",
      ),
    ).toBeInTheDocument();
    expect(
      within(fixturesRegion).getByText(
        "python-zac009/export-01/bank-04.bin",
      ),
    ).toBeInTheDocument();
    expect(
      within(fixturesRegion).getAllByText(
        "f11f8713d85faef971c1391476781f3b3a81c2d93cea28926f92a12c0b61ad72",
      ).length,
    ).toBeGreaterThanOrEqual(1);
    expect(
      within(fixturesRegion).getAllByText("VERIFIED_RUNTIME"),
    ).toHaveLength(2);
    expect(
      within(fixturesRegion).getByText(
        /Documented runtime mode-02 Bank04 export/,
      ),
    ).toBeInTheDocument();
    expect(
      within(fixturesRegion).getAllByText(/verified against manifest/),
    ).toHaveLength(2);

    const globalsRegion = screen.getByRole("region", {
      name: /simulator default globals/i,
    });
    expect(within(globalsRegion).getByText("Not a device capture")).toBeInTheDocument();
    expect(
      within(globalsRegion).getByText(
        "04000100000000003c00190000320100060c0f1216170000",
      ),
    ).toBeInTheDocument();
    expect(
      within(globalsRegion).getByText(/not a captured device global read/i),
    ).toBeInTheDocument();

    const limitsRegion = screen.getByRole("region", {
      name: /warnings & limitations/i,
    });
    expect(
      within(limitsRegion).getByText(
        /Hardware gates H1\/H2 remain unauthorized/,
      ),
    ).toBeInTheDocument();
  });

  it("shows a structured error state and retries without hardware fallback", async () => {
    const user = userEvent.setup();
    const failure: StudioError = {
      code: "fixture_load_failed",
      message:
        "Fixture python-zac009/export-01/bank-03.bin failed to load (io_error). Set ZAC_STUDIO_FIXTURE_DIR to a directory containing bank-03.bin and bank-04.bin.",
      details: {
        fixture: "python-zac009/export-01/bank-03.bin",
        reason: "io_error",
      },
    };
    const connection = vi
      .fn<StudioClient["connection"]>()
      .mockRejectedValueOnce(failure)
      .mockResolvedValueOnce(connectionData);
    const { client } = mockClient({ connection });

    render(<App client={client} />);

    const alert = await screen.findByRole("alert");
    expect(
      within(alert).getByText("Simulator connection unavailable"),
    ).toBeInTheDocument();
    expect(within(alert).getByText("fixture_load_failed")).toBeInTheDocument();
    expect(
      within(alert).getByText(/ZAC_STUDIO_FIXTURE_DIR/),
    ).toBeInTheDocument();
    expect(screen.getByText("Simulator Unavailable")).toBeInTheDocument();
    expect(screen.queryByText("0483:5750")).toBeNull();
    expect(screen.queryByText("Offline Demo · Simulator")).toBeNull();
    expect(
      within(alert).getByText(/No hardware fallback exists/i),
    ).toBeInTheDocument();

    await user.click(
      within(alert).getByRole("button", { name: /retry simulator connection/i }),
    );
    expect(
      await screen.findByRole("region", { name: /device identity/i }),
    ).toBeInTheDocument();
    expect(connection).toHaveBeenCalledTimes(2);
    expect(screen.getByText("Offline Demo · Simulator")).toBeInTheDocument();
  });

  it("opens the implemented Presets screen with local-library and dry-run semantics", async () => {
    const user = userEvent.setup();
    const { client, presetsList } = mockClient();
    render(<App client={client} />);
    await screen.findByRole("region", { name: /device identity/i });

    const nav = screen.getByRole("navigation", { name: /studio sections/i });

    await user.click(
      within(nav).getByRole("button", { name: /Presets/ }),
    );
    expect(
      await screen.findByRole("heading", { level: 1, name: "Presets" }),
    ).toBeInTheDocument();
    expect(presetsList).toHaveBeenCalledTimes(1);
    expect(await screen.findByText("Listed Preset")).toBeInTheDocument();
    expect(screen.queryByText("Planned screen")).toBeNull();
    expect(
      screen.getByRole("heading", {
        level: 2,
        name: /Staged changes & explicit apply/i,
      }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("heading", {
        level: 2,
        name: /Separate explicit restore flow/i,
      }),
    ).toBeInTheDocument();
    expect(screen.queryByText(/\bLIVE\b/)).toBeNull();
    expect(
      screen.getAllByText(/Local library only|local JSON/i).length,
    ).toBeGreaterThan(0);
    // No write commands are invoked just by opening the screen.
    expect(client.planApply).not.toHaveBeenCalled();
    expect(client.executePlan).not.toHaveBeenCalled();
    expect(client.planRestore).not.toHaveBeenCalled();
    expect(client.executeRestore).not.toHaveBeenCalled();
    expect(client.presetSave).not.toHaveBeenCalled();
  });

  it("opens the read-only editor screens from navigation and labels them Ready", async () => {
    const user = userEvent.setup();
    const { client, readChannel } = mockClient();
    render(<App client={client} />);
    await screen.findByRole("region", { name: /device identity/i });

    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    for (const label of ["Mixer", "PEQ", "Crossover", "Time Alignment"]) {
      expect(
        within(nav).getByRole("button", { name: new RegExp(label) }),
      ).toHaveTextContent("Ready");
    }

    for (const [label, heading] of [
      ["PEQ", "PEQ"],
      ["Mixer", "Mixer"],
      ["Crossover", "Crossover"],
      ["Time Alignment", "Time Alignment"],
    ] as const) {
      await user.click(
        within(nav).getByRole("button", { name: new RegExp(label) }),
      );
      expect(
        await screen.findByRole("heading", { level: 1, name: heading }),
      ).toBeInTheDocument();
      expect(
        screen.getAllByText(
          "Local draft — not written to device; validation only",
        ).length,
      ).toBeGreaterThanOrEqual(1);
      expect(screen.queryByText(/\bLIVE\b/)).toBeNull();
      expect(
        screen.queryByRole("button", { name: /^apply|write to device|save to device|restore/i }),
      ).toBeNull();
    }

    // All screen reads were read-only channel reads only.
    const calledChannels = readChannel.mock.calls.map((call) => call[0]);
    expect(calledChannels).toContain("H1");
    expect(calledChannels.every((channel) => /^H([1-9]|10)$/.test(channel))).toBe(
      true,
    );
  });

  it("runs diagnostics and read-only channel inspection with selected channel", async () => {
    const user = userEvent.setup();
    const { client, diagnostics, readChannel } = mockClient();
    render(<App client={client} />);
    await screen.findByRole("region", { name: /device identity/i });

    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    await user.click(
      within(nav).getByRole("button", { name: /Diagnostics/ }),
    );

    expect(
      await screen.findByRole("heading", { level: 1, name: "Diagnostics" }),
    ).toBeInTheDocument();
    expect(diagnostics).toHaveBeenCalledTimes(1);
    expect(await screen.findByText("Service ready")).toBeInTheDocument();

    const serviceRegion = screen.getByRole("region", {
      name: /service & transport/i,
    });
    expect(within(serviceRegion).getByText("Hardware access")).toBeInTheDocument();
    expect(within(serviceRegion).getAllByText("false").length).toBeGreaterThanOrEqual(3);

    const sessionRegion = screen.getByRole("region", { name: /^session$/i });
    expect(within(sessionRegion).getByText("read-only")).toBeInTheDocument();
    expect(within(sessionRegion).getByText("0")).toBeInTheDocument();

    const select = screen.getByLabelText("Channel");
    expect(select).toHaveValue("H1");
    expect(within(select).getAllByRole("option")).toHaveLength(10);
    await user.selectOptions(select, "H3");
    expect(select).toHaveValue("H3");

    await user.click(
      screen.getByRole("button", { name: /read channel \(read-only\)/i }),
    );
    expect(readChannel).toHaveBeenCalledWith("H3");
    expect(
      await screen.findByRole("heading", { level: 3, name: /H3 · block 2/i }),
    ).toBeInTheDocument();
    expect(
      screen.getByText(
        "2c590c298830931aff31383c67e23409a0abd55de76fb33262e3dcc26b1abe1f",
      ),
    ).toBeInTheDocument();
    expect(screen.getByText("Unknown records (read-only)")).toBeInTheDocument();
    expect(screen.getAllByText("r34").length).toBeGreaterThanOrEqual(1);
    expect(screen.getAllByText("r35").length).toBeGreaterThanOrEqual(1);
    expect(screen.getAllByText("r36").length).toBeGreaterThanOrEqual(1);
    expect(
      screen.getByText(/Raw block hex \(296 bytes\)/),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: /apply|write|save|restore/i }),
    ).toBeNull();
    expect(
      screen.getAllByText(/persistedVerified: false/).length,
    ).toBeGreaterThanOrEqual(1);
  });

  it("shows structured channel-read errors without losing diagnostics", async () => {
    const user = userEvent.setup();
    const readChannel = vi
      .fn<StudioClient["readChannel"]>()
      .mockRejectedValue({
        code: "invalid_channel",
        message:
          "Channel must be a public channel id in H1..H10; H0, H11+ and non-channel strings are rejected.",
        details: { channel: "H0", allowed: ["H1", "H2"] },
      } satisfies StudioError);
    const { client } = mockClient({ readChannel });
    render(<App client={client} />);
    await screen.findByRole("region", { name: /device identity/i });

    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    await user.click(
      within(nav).getByRole("button", { name: /Diagnostics/ }),
    );
    await screen.findByText("Service ready");

    await user.click(
      screen.getByRole("button", { name: /read channel \(read-only\)/i }),
    );

    const alert = await screen.findByRole("alert");
    expect(within(alert).getByText("Channel read failed")).toBeInTheDocument();
    expect(within(alert).getByText("invalid_channel")).toBeInTheDocument();
    expect(
      within(alert).getByText(/Channel must be a public channel id/),
    ).toBeInTheDocument();
    expect(screen.getByText("Service ready")).toBeInTheDocument();
  });

  it("shows diagnostics load failure with a retry action", async () => {
    const user = userEvent.setup();
    const diagnostics = vi
      .fn<StudioClient["diagnostics"]>()
      .mockRejectedValueOnce({
        code: "backend_unreachable",
        message: "Simulator service unavailable.",
      } satisfies StudioError)
      .mockResolvedValueOnce(diagnosticsData);
    const { client } = mockClient({ diagnostics });
    render(<App client={client} />);
    await screen.findByRole("region", { name: /device identity/i });

    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    await user.click(
      within(nav).getByRole("button", { name: /Diagnostics/ }),
    );

    const alert = await screen.findByRole("alert");
    expect(
      within(alert).getByText("Diagnostics unavailable"),
    ).toBeInTheDocument();
    expect(
      within(alert).getByText("backend_unreachable"),
    ).toBeInTheDocument();

    await user.click(
      within(alert).getByRole("button", { name: /retry diagnostics/i }),
    );
    expect(await screen.findByText("Service ready")).toBeInTheDocument();
    expect(diagnostics).toHaveBeenCalledTimes(2);
  });

  it("uses honest nav status labels, no LIVE badge, and clarifies fixture export mode", async () => {
    const { client } = mockClient();
    render(<App client={client} />);
    await screen.findByRole("region", { name: /device identity/i });

    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    expect(
      within(nav).getByRole("button", { name: /Connection/ }),
    ).toHaveTextContent("Default");
    expect(
      within(nav).getByRole("button", { name: /Connection/ }),
    ).not.toHaveTextContent(/\bActive\b/i);
    expect(
      within(nav).getByRole("button", { name: /Overview/ }),
    ).toHaveTextContent("Ready");
    expect(
      within(nav).getByRole("button", { name: /Mixer/ }),
    ).toHaveTextContent("Ready");
    expect(
      within(nav).getByRole("button", { name: /PEQ/ }),
    ).toHaveTextContent("Ready");
    expect(
      within(nav).getByRole("button", { name: /Crossover/ }),
    ).toHaveTextContent("Ready");
    expect(
      within(nav).getByRole("button", { name: /Time Alignment/ }),
    ).toHaveTextContent("Ready");
    expect(
      within(nav).getByRole("button", { name: /Presets/ }),
    ).toHaveTextContent("Ready");
    expect(
      within(nav).getByRole("button", { name: /Diagnostics/ }),
    ).toHaveTextContent("Ready");
    expect(
      within(nav).getByRole("button", { name: /Analysis/ }),
    ).toHaveTextContent("Ready");
    expect(within(nav).queryByText(/live/i)).toBeNull();
    expect(screen.queryByText("Live")).toBeNull();
    expect(screen.queryByText(/\bLIVE\b/)).toBeNull();

    const fixturesRegion = screen.getByRole("region", {
      name: /tracked fixture bundle/i,
    });
    expect(within(fixturesRegion).getAllByText("export mode 2")).toHaveLength(2);
    expect(within(fixturesRegion).queryByText("mode 2")).toBeNull();
    expect(
      screen.getByText(/export mode.*capture metadata, not device or preset mode/i),
    ).toBeInTheDocument();
  });

  it("shows overview loading then renders H1–H10 summaries with evidence labels", async () => {
    const user = userEvent.setup();
    let resolveOverview: (value: OverviewResponse) => void = () => undefined;
    const pendingOverview = new Promise<OverviewResponse>((resolve) => {
      resolveOverview = resolve;
    });
    const overview = vi.fn<StudioClient["overview"]>(
      () => pendingOverview,
    );
    const { client } = mockClient({ overview });
    render(<App client={client} />);
    await screen.findByRole("region", { name: /device identity/i });

    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    await user.click(within(nav).getByRole("button", { name: /Overview/ }));

    expect(
      screen.getByRole("heading", { level: 1, name: "Overview" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent(
      /loading read-only overview/i,
    );
    expect(overview).toHaveBeenCalledTimes(1);

    resolveOverview(overviewData);
    expect(
      await screen.findByRole("heading", {
        level: 2,
        name: /channel summary h1–h10/i,
      }),
    ).toBeInTheDocument();

    expect(screen.getByText("Simulated device")).toBeInTheDocument();
    expect(screen.getAllByText("Read-only").length).toBeGreaterThan(1);
    expect(
      screen.getAllByText(/not a live device capture/i).length,
    ).toBeGreaterThan(0);
    expect(
      screen.getAllByText(/not a live measurement/i).length,
    ).toBeGreaterThan(0);

    for (const channel of [
      "H1",
      "H2",
      "H3",
      "H4",
      "H5",
      "H6",
      "H7",
      "H8",
      "H9",
      "H10",
    ]) {
      expect(
        screen.getByRole("heading", { level: 3, name: channel }),
      ).toBeInTheDocument();
    }

    const globalsRegion = screen.getByRole("region", {
      name: /global state summary/i,
    });
    expect(within(globalsRegion).getByText("Not a device capture")).toBeInTheDocument();
    expect(within(globalsRegion).getByText("0400010000000000")).toBeInTheDocument();
    expect(within(globalsRegion).getByText("3c00190000320100")).toBeInTheDocument();
    expect(within(globalsRegion).getByText("060c0f1216170000")).toBeInTheDocument();
    expect(within(globalsRegion).getByText("0x003c")).toBeInTheDocument();
    expect(
      within(globalsRegion).getByText(/inside verified window 48\.\.=66/),
    ).toBeInTheDocument();
    expect(within(globalsRegion).getByText(/boot\/ready bit0 true/i)).toBeInTheDocument();
    expect(within(globalsRegion).getByText(/peer status bit1 false/i)).toBeInTheDocument();
    expect(within(globalsRegion).getByText(/no source name is invented/i)).toBeInTheDocument();

    expect(
      screen.getAllByText(overviewData.fixtureModeNote).length,
    ).toBeGreaterThanOrEqual(1);
    expect(screen.getByText("deviceMode: null")).toBeInTheDocument();
    expect(screen.getAllByText("false · not proven")).toHaveLength(3);
    expect(screen.getByText(/LIMITER_SUPPORTED=false · r34\.\.r36 read-only UNKNOWN/)).toBeInTheDocument();

    const h1 = channelCard("H1");
    expect(h1).toHaveTextContent("0000580200000106");
    expect(h1).toHaveTextContent("muted (raw 0x00 → muted)");
    expect(h1).toHaveTextContent("Normal (raw 0x00 → normal)");
    expect(h1).toHaveTextContent("0.0 dB (raw 600, window 480..=600, in verified window");
    expect(h1).toHaveTextContent("modeled (48 kHz inferred, not measured)");
    expect(h1).toHaveTextContent("31 slots · 31 decoded · 12 non-flat gain bands · gain range -0.4..7.1 dB");
    expect(h1).toHaveTextContent("HPF 20 Hz");
    expect(h1).toHaveTextContent("LPF 16000 Hz");
    expect(h1).toHaveTextContent("Toggles unsupported");
    expect(h1).toHaveTextContent("Active lanes [4, 5, 6, 7] · off lanes [0, 1, 2, 3]");
    expect(h1).toHaveTextContent("r31 bytes 6..7: 0106");
    expect(within(h1).getByText("enable: VERIFIED_RUNTIME")).toBeInTheDocument();
    expect(within(h1).getByText("time encoding: INFERRED")).toBeInTheDocument();
    expect(within(h1).getByText("PEQ pad: UNKNOWN")).toBeInTheDocument();
    expect(within(h1).getByText("r31[6]: UNKNOWN")).toBeInTheDocument();
    const h1Unknown = within(h1).getByRole("list", {
      name: /H1 unknown records/i,
    });
    expect(within(h1Unknown).getByText("r34")).toBeInTheDocument();
    expect(within(h1Unknown).getByText("01003800f4010100")).toBeInTheDocument();
    expect(within(h1Unknown).getByText("a4013800f4010000")).toBeInTheDocument();
    expect(within(h1Unknown).getAllByText("UNKNOWN")).toHaveLength(3);
    expect(within(h1Unknown).getAllByText("read-only")).toHaveLength(3);

    const h3 = channelCard("H3");
    expect(h3).toHaveTextContent("enabled (raw 0x01 → enabled)");
    expect(h3).toHaveTextContent(
      "Runtime-verified scope bands in this channel: 1",
    );

    const h5 = channelCard("H5");
    expect(h5).toHaveTextContent("0 non-flat gain bands");
    expect(h5).toHaveTextContent("Active lanes [none] · off lanes [0, 1, 2, 3, 4, 5, 6, 7]");

    const h6 = channelCard("H6");
    expect(h6).toHaveTextContent("HPF 1000 Hz");
    expect(h6).toHaveTextContent("Active lanes [2, 3]");

    expect(channelCard("H8")).toHaveTextContent(
      "Runtime-verified routing scope (H8 block 7)",
    );
    expect(channelCard("H9")).toHaveTextContent("21 non-flat gain bands");
    expect(channelCard("H10")).toHaveTextContent("Active lanes [0, 1, 2, 3, 4, 5, 6, 7]");

    expect(screen.queryByText("Live")).toBeNull();
    expect(screen.queryByText(/\bLIVE\b/)).toBeNull();
    expect(
      screen.queryByRole("button", { name: /apply|write|save|restore/i }),
    ).toBeNull();
    expect(
      screen.queryByRole("slider"),
    ).toBeNull();
  });

  it("shows overview error state and retries the read-only command", async () => {
    const user = userEvent.setup();
    const overview = vi
      .fn<StudioClient["overview"]>()
      .mockRejectedValueOnce({
        code: "overview_read_failed",
        message: "Session read failed while decoding overview.",
        details: { reason: "session_faulted" },
      } satisfies StudioError)
      .mockResolvedValueOnce(overviewData);
    const { client } = mockClient({ overview });
    render(<App client={client} />);
    await screen.findByRole("region", { name: /device identity/i });

    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    await user.click(within(nav).getByRole("button", { name: /Overview/ }));

    const alert = await screen.findByRole("alert");
    expect(within(alert).getByText("Overview unavailable")).toBeInTheDocument();
    expect(within(alert).getByText("overview_read_failed")).toBeInTheDocument();
    expect(
      within(alert).getByText(/Session read failed while decoding overview/i),
    ).toBeInTheDocument();
    expect(
      within(alert).getByText(/No hardware fallback exists/i),
    ).toBeInTheDocument();

    await user.click(
      within(alert).getByRole("button", { name: /retry overview/i }),
    );
    expect(
      await screen.findByRole("heading", { level: 3, name: "H1" }),
    ).toBeInTheDocument();
    expect(overview).toHaveBeenCalledTimes(2);
  });

  it("stores local channel labels/roles in localStorage only and reloads them", async () => {
    const user = userEvent.setup();
    const { client, overview, readChannel, diagnostics } = mockClient();
    const first = render(<App client={client} />);
    await screen.findByRole("region", { name: /device identity/i });

    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    await user.click(within(nav).getByRole("button", { name: /Overview/ }));
    await screen.findByRole("heading", { level: 2, name: /channel summary/i });

    const nameInput = screen.getByLabelText("Local label for H1");
    const roleInput = screen.getByLabelText("Role for H1");
    expect(nameInput).toHaveValue("");
    expect(roleInput).toHaveValue("");

    await user.type(nameInput, "Front Left");
    await user.type(roleInput, "Subwoofer");

    expect(screen.getByLabelText("Local label for H1")).toHaveValue("Front Left");
    expect(screen.getByLabelText("Role for H1")).toHaveValue("Subwoofer");
    expect(channelCard("H1")).toHaveTextContent(
      "Local label: Front Left · Subwoofer",
    );
    expect(channelCard("H1")).toHaveTextContent("not device data");
    expect(
      screen.getAllByText(/never written to the device/i).length,
    ).toBeGreaterThan(0);

    const stored = JSON.parse(
      window.localStorage.getItem(CHANNEL_LABELS_STORAGE_KEY) ?? "{}",
    ) as Record<string, { name: string; role: string }>;
    expect(stored.H1).toEqual({ name: "Front Left", role: "Subwoofer" });

    // Local edits must not invoke any backend command or device write.
    expect(overview).toHaveBeenCalledTimes(1);
    expect(readChannel).not.toHaveBeenCalled();
    expect(diagnostics).not.toHaveBeenCalled();
    expect(
      screen.queryByRole("button", { name: /apply|write|save|restore/i }),
    ).toBeNull();

    first.unmount();
    render(<App client={mockClient().client} />);
    await screen.findByRole("region", { name: /device identity/i });
    const navAgain = screen.getByRole("navigation", {
      name: /studio sections/i,
    });
    await user.click(
      within(navAgain).getByRole("button", { name: /Overview/ }),
    );
    await screen.findByRole("heading", { level: 2, name: /channel summary/i });
    expect(screen.getByLabelText("Local label for H1")).toHaveValue("Front Left");
    expect(screen.getByLabelText("Role for H1")).toHaveValue("Subwoofer");
  });

  it("shows empty and partial overview states without inventing channels", async () => {
    const user = userEvent.setup();
    const overview = vi
      .fn<StudioClient["overview"]>()
      .mockResolvedValueOnce({ ...overviewData, channels: [] })
      .mockResolvedValueOnce({
        ...overviewData,
        channels: overviewData.channels.slice(0, 4),
      });
    const { client } = mockClient({ overview });
    render(<App client={client} />);
    await screen.findByRole("region", { name: /device identity/i });

    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    await user.click(within(nav).getByRole("button", { name: /Overview/ }));

    expect(
      await screen.findByText(/No channel summaries returned/i),
    ).toBeInTheDocument();
    expect(screen.getByText(/Empty overview/i)).toBeInTheDocument();
    expect(screen.queryByRole("heading", { level: 3, name: "H1" })).toBeNull();

    await user.click(
      screen.getByRole("button", { name: /refresh overview/i }),
    );
    expect(await screen.findByText(/Partial overview:/i)).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent(
      /only 4 of 10 channel summaries were returned\.\s*Missing: H5, H6, H7, H8, H9, H10\./,
    );
    expect(
      screen.getByRole("heading", { level: 3, name: "H1" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 3, name: "H4" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { level: 3, name: "H5" })).toBeNull();
    expect(overview).toHaveBeenCalledTimes(2);
  });
});

describe("Copy truthfulness, scoped header badge and keyboard focus (M1/M2/M6)", () => {
  it("states the current simulator-only write boundary on Connection without stale no-command claims", async () => {
    const { client } = mockClient();
    render(<App client={client} />);
    await screen.findByRole("region", { name: /device identity/i });

    const main = screen.getByRole("main");
    expect(main).toHaveTextContent(/Device reads are read-only/i);
    expect(main).toHaveTextContent(
      /snapshot and save presets locally, dry-run a zero-write plan, explicitly confirm simulator-only apply\/verify, and run a separate explicit restore/i,
    );
    expect(main).toHaveTextContent(
      /No hardware\/HID write, device reset, mode-change, EEPROM flush or persistence command exists/i,
    );
    expect(main).toHaveTextContent(
      /writes affect only the in-memory simulator and prove no DSP audio effect, hardware validation or EEPROM persistence/i,
    );
    expect(main).not.toHaveTextContent(/this scaffold exposes no write/i);
    expect(main).not.toHaveTextContent(
      /no write, apply, restore, reset, mode or save command/i,
    );
    expect(
      screen.getByRole("heading", {
        level: 2,
        name: /Read-only source · simulator-only explicit writes/i,
      }),
    ).toBeInTheDocument();
  });

  it("scopes the header status badge: device reads always read-only, simulator writes only on Presets", async () => {
    const user = userEvent.setup();
    const { client } = mockClient();
    render(<App client={client} />);
    await screen.findByRole("region", { name: /device identity/i });

    const banner = screen.getByRole("banner");
    expect(
      within(banner).getByText("Device reads: read-only"),
    ).toBeInTheDocument();
    expect(
      within(banner).queryByText("Simulator writes: explicit confirm"),
    ).toBeNull();
    expect(within(banner).queryByText("Read-only")).toBeNull();

    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    await user.click(within(nav).getByRole("button", { name: /Presets/ }));
    await screen.findByRole("heading", { level: 1, name: "Presets" });
    expect(
      within(banner).getByText("Device reads: read-only"),
    ).toBeInTheDocument();
    expect(
      within(banner).getByText("Simulator writes: explicit confirm"),
    ).toBeInTheDocument();

    await user.click(within(nav).getByRole("button", { name: /Overview/ }));
    await screen.findByRole("heading", { level: 1, name: "Overview" });
    expect(
      within(banner).getByText("Device reads: read-only"),
    ).toBeInTheDocument();
    expect(
      within(banner).queryByText("Simulator writes: explicit confirm"),
    ).toBeNull();
  });

  it("supports skip link, sequential tab through nav buttons and keyboard activation with focus/announcement", async () => {
    const user = userEvent.setup();
    const { client } = mockClient();
    render(<App client={client} />);
    await screen.findByRole("region", { name: /device identity/i });

    const skip = screen.getByRole("link", { name: /skip to main content/i });
    await user.tab();
    expect(skip).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(screen.getByRole("main")).toHaveFocus();

    // From a fresh focus on body, skip link then all 9 nav buttons are in the
    // keyboard tab order.
    (document.activeElement as HTMLElement | null)?.blur();
    await user.tab();
    expect(skip).toHaveFocus();
    const navLabels = [
      "Connection",
      "Overview",
      "Mixer",
      "PEQ",
      "Crossover",
      "Time Alignment",
      "Presets",
      "Diagnostics",
      "Analysis",
    ];
    for (const label of navLabels) {
      await user.tab();
      expect(document.activeElement).toHaveTextContent(label);
    }

    // Activate Presets via keyboard; focus moves to main and the live region
    // announces the view change with the scoped write boundary.
    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    const presetsButton = within(nav).getByRole("button", { name: /Presets/ });
    presetsButton.focus();
    await user.keyboard("{Enter}");
    expect(
      await screen.findByRole("heading", { level: 1, name: "Presets" }),
    ).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("main")).toHaveFocus());
    const announcement = document.getElementById("view-announcement");
    expect(announcement).toHaveAttribute("aria-live", "polite");
    expect(announcement).toHaveTextContent(
      /Navigated to Presets\. Device reads stay read-only; simulator writes require explicit confirmation\./i,
    );

    // Space also activates a focused nav button (read-only screen).
    const overviewButton = within(nav).getByRole("button", { name: /Overview/ });
    overviewButton.focus();
    await user.keyboard(" ");
    expect(
      await screen.findByRole("heading", { level: 1, name: "Overview" }),
    ).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("main")).toHaveFocus());
    expect(document.getElementById("view-announcement")).toHaveTextContent(
      /Navigated to Overview\. Device reads remain read-only; no write command runs on this screen\./i,
    );
  });
});
