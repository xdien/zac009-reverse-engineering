import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import connectionGolden from "../../contracts/connection.json";
import diagnosticsGolden from "../../contracts/diagnostics.json";
import channelGolden from "../../contracts/read_channel_h1.json";
import { App } from "../App";
import type { StudioClient } from "../api/client";
import type {
  ChannelReadResponse,
  ConnectionResponse,
  DiagnosticsResponse,
  StudioError,
} from "../api/types";

const connectionData = connectionGolden as unknown as ConnectionResponse;
const diagnosticsData = diagnosticsGolden as unknown as DiagnosticsResponse;
const channelData = channelGolden as unknown as ChannelReadResponse;

function channelResponseFor(channel: string): ChannelReadResponse {
  const number = Number.parseInt(channel.replace(/^H/i, ""), 10);
  return {
    ...channelData,
    channel: `H${number}`,
    channelNumber: number,
    blockIndex: number - 1,
  };
}

function mockClient(overrides: Partial<StudioClient> = {}) {
  const connection = vi.fn(async () => connectionData);
  const diagnostics = vi.fn(async () => diagnosticsData);
  const readChannel = vi.fn(async (channel: string) =>
    channelResponseFor(channel),
  );
  const client: StudioClient = {
    connection,
    diagnostics,
    readChannel,
    ...overrides,
  };
  return {
    client,
    connection: client.connection as typeof connection,
    diagnostics: client.diagnostics as typeof diagnostics,
    readChannel: client.readChannel as typeof readChannel,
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
    ]) {
      expect(within(nav).getByText(label)).toBeInTheDocument();
    }
    expect(
      within(nav).getByRole("button", { name: /Connection/ }),
    ).toHaveAttribute("aria-current", "page");
    expect(within(nav).getAllByRole("button")).toHaveLength(8);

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
    expect(screen.getByText("Simulated device")).toBeInTheDocument();
    expect(screen.getByText(/This is not real hardware/i)).toBeInTheDocument();
    expect(screen.getAllByText("Read-only").length).toBeGreaterThan(1);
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

  it("renders navigation placeholders without fake controls or data", async () => {
    const user = userEvent.setup();
    const { client } = mockClient();
    render(<App client={client} />);
    await screen.findByRole("region", { name: /device identity/i });

    const nav = screen.getByRole("navigation", { name: /studio sections/i });

    for (const placeholder of [
      "Overview",
      "Mixer",
      "Crossover",
      "Time Alignment",
      "Presets",
    ]) {
      await user.click(
        within(nav).getByRole("button", {
          name: new RegExp(placeholder),
        }),
      );
      expect(
        screen.getByRole("heading", { level: 1, name: placeholder }),
      ).toBeInTheDocument();
      expect(screen.getByText("Planned screen")).toBeInTheDocument();
      expect(screen.getByText("No fake data")).toBeInTheDocument();
      expect(
        screen.getByText(/This route exists only to establish navigation/i),
      ).toBeInTheDocument();
      expect(screen.queryByRole("slider")).toBeNull();
      expect(screen.queryByRole("textbox")).toBeNull();
      expect(screen.queryByRole("spinbutton")).toBeNull();
      expect(screen.queryByRole("checkbox")).toBeNull();
    }

    await user.click(
      within(nav).getByRole("button", { name: /PEQ/ }),
    );
    expect(
      screen.getByRole("heading", { level: 1, name: "PEQ" }),
    ).toBeInTheDocument();
    expect(screen.getByText(/Roadmap Phase 3 · feature slice 4/)).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: /return to connection/i }),
    );
    expect(
      screen.getByRole("heading", { level: 1, name: "Connection" }),
    ).toBeInTheDocument();
    expect(
      screen.getAllByText("0483:5750").length,
    ).toBeGreaterThanOrEqual(1);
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
      screen.getByText(/persistedVerified: false/),
    ).toBeInTheDocument();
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
});
