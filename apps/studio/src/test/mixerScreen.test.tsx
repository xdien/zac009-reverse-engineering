import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { MixerScreen } from "../components/MixerScreen";
import type { StudioError } from "../api/types";
import { validateRoutingLaneRaw } from "../routing";
import {
  expectReadOnlyClientUse,
  makeChannel,
  makeScreenClient,
} from "./channelFixtures";

beforeEach(() => {
  window.localStorage.clear();
});

function matrixRowFor(channel: string): HTMLElement {
  const table = screen.getByRole("table", {
    name: /Routing r33 lane bytes/i,
  });
  const row = within(table)
    .getAllByRole("row")
    .find(
      (item) =>
        within(item).queryByRole("rowheader", { name: new RegExp(`^${channel}`) }) !==
        null,
    );
  if (!row) {
    throw new Error(`missing matrix row for ${channel}`);
  }
  return row;
}

describe("Mixer / routing screen (read-only r33, local drafts only)", () => {
  it("renders the H1–H10 matrix with verified lane modes, hypothesis and evidence", async () => {
    const mocks = makeScreenClient((channel) =>
      makeChannel(channel, (data) => {
        if (channel === "H2") {
          data.routing.rawHex = "6400000064646464";
          data.routing.activeLanes = [0, 4, 5, 6, 7];
          data.routing.offLanes = [1, 2, 3];
          data.routing.lanes[0] = {
            ...data.routing.lanes[0]!,
            raw: 0x64,
            rawHex: "0x64",
            physicalPercentCandidate: 100,
            inConservativeVerifiedValues: true,
          };
        }
        if (channel === "H8") {
          data.routing.runtimeVerifiedScope = true;
        }
      }),
    );
    render(<MixerScreen client={mocks.client} />);

    expect(
      await screen.findByRole("heading", { level: 1, name: "Mixer" }),
    ).toBeInTheDocument();
    expect(
      await screen.findByRole("heading", {
        level: 2,
        name: "Routing matrix (current)",
      }),
    ).toBeInTheDocument();

    expect(
      screen.getByText("Local draft — not written to device; validation only"),
    ).toBeInTheDocument();
    expect(screen.getByText("Simulated device")).toBeInTheDocument();
    expect(screen.getAllByText("Read-only").length).toBeGreaterThan(0);
    expect(screen.getByText(/not a live device capture/i)).toBeInTheDocument();
    expect(screen.queryByText(/\bLIVE\b/)).toBeNull();

    const table = screen.getByRole("table", {
      name: /Routing r33 lane bytes/i,
    });
    expect(within(table).getAllByRole("row")).toHaveLength(11);
    const matrixRegion = screen.getByRole("region", {
      name: "Routing matrix table",
    });
    expect(matrixRegion).toContainElement(table);
    expect(table).toHaveTextContent("left-hypothesis");
    expect(table).toHaveTextContent("right-hypothesis");
    expect(
      screen.getAllByText(/Left=even lanes 0,2,4,6 \/ Right=odd lanes 1,3,5,7/).length,
    ).toBeGreaterThan(0);

    const h1Row = matrixRowFor("H1");
    const h1Cells = within(h1Row).getAllByRole("cell");
    expect(h1Cells).toHaveLength(8);
    expect(h1Cells[0]).toHaveTextContent("0x00");
    expect(h1Cells[0]).toHaveTextContent("off");
    expect(h1Cells[4]).toHaveTextContent("0x64");
    expect(h1Cells[4]).toHaveTextContent("on");

    const h2Row = matrixRowFor("H2");
    expect(within(h2Row).getAllByRole("cell")[0]).toHaveTextContent("0x64");
    expect(h2Row).toHaveTextContent("on");

    expect(
      screen.getByText(/inside runtime-verified scope \(H8 block 7\)/),
    ).toBeInTheDocument();
    expect(
      screen.getAllByText(/outside runtime-verified scope \(H8 block 7 only\)/)
        .length,
    ).toBeGreaterThan(0);
    expect(screen.getAllByText("lane semantics: INFERRED").length).toBeGreaterThan(0);

    const laneControls = screen.getByRole("group", {
      name: "Routing lane draft controls",
    });
    expect(within(laneControls).getAllByRole("combobox")).toHaveLength(8);
    expect(screen.getByLabelText("Channel")).toHaveValue("H1");
    expect(within(screen.getByLabelText("Channel")).getAllByRole("option")).toHaveLength(
      10,
    );

    expect(
      screen.queryByRole("button", { name: /apply|write|save|restore/i }),
    ).toBeNull();
    expect(mocks.readChannel).toHaveBeenCalledTimes(10);
    expect(mocks.readChannel.mock.calls.map((call) => call[0])).toEqual([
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
    ]);
    expectReadOnlyClientUse(mocks);
  });

  it("edits only the selected channel lanes, shows diff, preserves other channels, undo/reset", async () => {
    const user = userEvent.setup();
    const mocks = makeScreenClient((channel) =>
      makeChannel(channel, (data) => {
        if (channel === "H2") {
          data.routing.rawHex = "6400000064646464";
          data.routing.activeLanes = [0, 4, 5, 6, 7];
          data.routing.offLanes = [1, 2, 3];
          data.routing.lanes[0] = {
            ...data.routing.lanes[0]!,
            raw: 0x64,
            rawHex: "0x64",
            physicalPercentCandidate: 100,
            inConservativeVerifiedValues: true,
          };
        }
      }),
    );
    render(<MixerScreen client={mocks.client} />);
    await screen.findByRole("heading", { level: 2, name: "Routing matrix (current)" });

    const lane0 = screen.getByLabelText("Lane 0 (left-hypothesis)");
    expect(lane0).toHaveValue("0");
    await user.selectOptions(lane0, "100");
    expect(lane0).toHaveValue("100");

    expect(screen.getByText("Valid draft (local only)")).toBeInTheDocument();
    expect(
      screen.getByText(/Lane 0: current 0x00 → proposed 0x64/),
    ).toBeInTheDocument();
    expect(
      screen.getByText("Proposed r33 hex (local)").nextElementSibling,
    ).toHaveTextContent("6400000064646464");
    expect(
      screen.getByText(/Draft covers only H1 r33/i),
    ).toBeInTheDocument();

    // Matrix stays read-only current: H1 lane 0 remains 0x00, H2 untouched.
    const h1Row = matrixRowFor("H1");
    expect(within(h1Row).getAllByRole("cell")[0]).toHaveTextContent("0x00");
    const h2Row = matrixRowFor("H2");
    expect(within(h2Row).getAllByRole("cell")[0]).toHaveTextContent("0x64");
    expect(screen.getAllByText("6400000064646464").length).toBeGreaterThan(0);

    // Local edits invoke no additional backend calls.
    expect(mocks.readChannel).toHaveBeenCalledTimes(10);

    await user.click(screen.getByRole("button", { name: "Undo last change" }));
    expect(lane0).toHaveValue("0");
    expect(screen.getByText("No draft changes")).toBeInTheDocument();

    const lane4 = screen.getByLabelText("Lane 4 (left-hypothesis)");
    expect(lane4).toHaveValue("100");
    await user.selectOptions(lane4, "0");
    expect(
      screen.getByText(/Lane 4: current 0x64 → proposed 0x00/),
    ).toBeInTheDocument();
    expect(
      screen.getByText("Proposed r33 hex (local)").nextElementSibling,
    ).toHaveTextContent("0000000000646464");
    await user.click(screen.getByRole("button", { name: "Reset draft" }));
    expect(lane4).toHaveValue("100");
    expect(screen.getByText("No draft changes")).toBeInTheDocument();

    // No device-write controls or write commands exist.
    expect(
      screen.queryByRole("button", { name: /apply|write|save|restore/i }),
    ).toBeNull();
    expectReadOnlyClientUse(mocks);
  });

  it("rejects unsupported lane values with a clear error (no clamp)", async () => {
    const user = userEvent.setup();
    const rejected = validateRoutingLaneRaw(0x32);
    expect(rejected.ok).toBe(false);
    if (!rejected.ok) {
      expect(rejected.error).toContain("0x32");
      expect(rejected.error).toContain("0x00, 0x64");
      expect(rejected.error).toContain("never clamped");
    }

    const mocks = makeScreenClient((channel) =>
      makeChannel(channel, (data) => {
        if (channel === "H1") {
          data.routing.rawHex = "3200000064646464";
          data.routing.activeLanes = [4, 5, 6, 7];
          data.routing.offLanes = [1, 2, 3];
          data.routing.lanes[0] = {
            ...data.routing.lanes[0]!,
            raw: 0x32,
            rawHex: "0x32",
            physicalPercentCandidate: 50,
            inConservativeVerifiedValues: false,
          };
          data.routing.outsideVerifiedValues = [
            { lane: 0, raw: 0x32, rawHex: "0x32" },
          ];
        }
      }),
    );
    render(<MixerScreen client={mocks.client} />);
    await screen.findByRole("heading", { level: 2, name: "Routing matrix (current)" });

    const alert = screen.getByRole("alert");
    expect(
      within(alert).getByText(/Current read-only r33 contains unsupported lane value/),
    ).toBeInTheDocument();
    expect(
      screen.getAllByText(
        /Lane 0: Routing lane raw 0x32 is outside conservative verified values \{0x00, 0x64\}/,
      ).length,
    ).toBeGreaterThan(0);
    expect(
      screen.getByText(/outside verified values: lane 0=0x32/),
    ).toBeInTheDocument();

    const lane0 = screen.getByLabelText("Lane 0 (left-hypothesis)");
    expect(lane0).toHaveValue("50");
    await user.selectOptions(lane0, "0");
    expect(lane0).toHaveValue("0");
    expect(screen.getByText("Valid draft (local only)")).toBeInTheDocument();
    expect(
      screen.queryByText(/Current read-only r33 contains unsupported lane value/),
    ).toBeNull();
    expect(screen.getByText(/Lane 0: current 0x32 → proposed 0x00/)).toBeInTheDocument();
    expect(
      screen.getByText("Proposed r33 hex (local)").nextElementSibling,
    ).toHaveTextContent("0000000064646464");
    expectReadOnlyClientUse(mocks);
  });

  it("shows a structured matrix error and retries all channel reads", async () => {
    const user = userEvent.setup();
    let failedOnce = false;
    const readChannel = vi.fn(async (channel: string) => {
      if (channel === "H1" && !failedOnce) {
        failedOnce = true;
        throw {
          code: "channel_read_failed",
          message: "Session read failed while decoding routing.",
        } satisfies StudioError;
      }
      return makeChannel(channel);
    });
    const mocks = makeScreenClient(() => makeChannel("H1"), {
      readChannel: readChannel as never,
    });
    render(<MixerScreen client={mocks.client} />);

    const alert = await screen.findByRole("alert");
    expect(within(alert).getByText("Routing matrix unavailable")).toBeInTheDocument();
    await user.click(
      within(alert).getByRole("button", { name: /retry routing matrix read/i }),
    );
    expect(
      await screen.findByRole("heading", { level: 2, name: "Routing matrix (current)" }),
    ).toBeInTheDocument();
    expect(readChannel).toHaveBeenCalledTimes(20);
  });
});
