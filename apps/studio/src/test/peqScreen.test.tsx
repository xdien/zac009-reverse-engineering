import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { PEQScreen } from "../components/PEQScreen";
import type { StudioError } from "../api/types";
import {
  expectReadOnlyClientUse,
  makeChannel,
  makeScreenClient,
} from "./channelFixtures";

beforeEach(() => {
  window.localStorage.clear();
});

describe("PEQ editor screen (read-only backend, local drafts only)", () => {
  it("renders 31 slots, evidence labels, nominal chart and no device-write controls", async () => {
    const mocks = makeScreenClient((channel) => makeChannel(channel));
    render(<PEQScreen client={mocks.client} />);

    expect(
      await screen.findByRole("heading", { level: 1, name: "PEQ" }),
    ).toBeInTheDocument();
    expect(
      await screen.findByRole("heading", { level: 2, name: /Band r00 detail/i }),
    ).toBeInTheDocument();

    expect(
      screen.getByText("Local draft — not written to device; validation only"),
    ).toBeInTheDocument();
    expect(screen.getByText("Simulated device")).toBeInTheDocument();
    expect(screen.getAllByText("Read-only").length).toBeGreaterThan(0);
    expect(
      screen.getAllByText("false · not proven").length,
    ).toBeGreaterThanOrEqual(3);
    expect(screen.getByText(/not a live device capture/i)).toBeInTheDocument();
    expect(screen.queryByText(/\bLIVE\b/)).toBeNull();

    const bandGroup = screen.getByRole("group", { name: "PEQ band slots" });
    const slots = within(bandGroup).getAllByRole("button");
    expect(slots).toHaveLength(31);
    expect(slots[0]).toHaveTextContent("r00");
    expect(slots[30]).toHaveTextContent("r30");
    expect(slots[0]).toHaveTextContent("flat 0.0 dB");
    expect(within(bandGroup).getByRole("button", { name: /r02/ })).toHaveTextContent(
      "2.1 dB",
    );

    expect(
      screen.getByText(
        "Nominal modeled response (not measured, not calibrated)",
      ),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/INFERRED_NOMINAL_MODEL · nominal-unmeasured/),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Nominal modeled response — not measured, not calibrated/i),
    ).toBeInTheDocument();
    expect(screen.getByRole("img", { name: /Nominal modeled PEQ frequency response/i })).toBeInTheDocument();
    expect(
      screen.getByText(/Nominal modeled response, not measured and not calibrated/i),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Q = sqrt\(2\^N\) \/ \(2\^N - 1\) with N = octave bandwidth/),
    ).toBeInTheDocument();
    expect(screen.getByRole("table")).toHaveTextContent("Frequency (Hz)");
    expect(screen.getByRole("table")).toHaveTextContent("Summed nominal (dB)");
    // Explicit chart legend, x-axis endpoints and headroom/clipping caution.
    expect(
      screen.getAllByText(/0 dB baseline \(model reference\)/).length,
    ).toBeGreaterThan(0);
    expect(
      screen.getAllByText(/Selected band r00 contribution \(nominal\)/).length,
    ).toBeGreaterThan(0);
    expect(
      screen.getByText(/logarithmic frequency from 20 Hz \(left\) to 20 kHz \(right\)/i),
    ).toBeInTheDocument();
    expect(
      screen.getAllByText(/Headroom and clipping are not modeled/i).length,
    ).toBeGreaterThanOrEqual(2);
    expect(screen.getAllByText(/20 Hz → 20 kHz/).length).toBeGreaterThan(0);

    // Evidence vocabulary and runtime scope wording.
    expect(screen.getAllByText("freq: VERIFIED_RUNTIME").length).toBeGreaterThan(0);
    expect(screen.getAllByText("gain encoding: INFERRED").length).toBeGreaterThan(0);
    expect(screen.getAllByText("pad: UNKNOWN").length).toBeGreaterThan(0);
    expect(screen.getAllByText(/H3 block 2 r17 only/).length).toBeGreaterThan(0);

    // No apply/write/save/restore controls and no backend calls beyond reads.
    expect(
      screen.queryByRole("button", { name: /apply|write|save|restore/i }),
    ).toBeNull();
    expect(mocks.readChannel).toHaveBeenCalledTimes(1);
    expect(mocks.readChannel).toHaveBeenCalledWith("H1");
    expectReadOnlyClientUse(mocks);
  });

  it("edits a band, validates boundaries without clamping, preserves pad bytes, undo/reset", async () => {
    const user = userEvent.setup();
    const mocks = makeScreenClient((channel) =>
      makeChannel(channel, (data) => {
        data.peq.bands[0] = {
          ...data.peq.bands[0]!,
          rawHex: "140058027000abcd",
          pad: { hex: "abcd", evidenceClass: "UNKNOWN" },
        };
      }),
    );
    render(<PEQScreen client={mocks.client} />);
    await screen.findByRole("heading", { level: 2, name: /Band r00 detail/i });

    const freqInput = screen.getByLabelText("Frequency (Hz)");
    const gainInput = screen.getByLabelText("Gain (dB)");
    const bandwidthInput = screen.getByLabelText("Bandwidth (Oct)");
    expect(freqInput).toHaveValue(20);
    expect(gainInput).toHaveValue(0);
    expect(bandwidthInput).toHaveValue(1.17);
    expect(screen.getByText("No draft changes")).toBeInTheDocument();

    await user.clear(freqInput);
    await user.type(freqInput, "100");
    expect(screen.getByText("Valid draft (local only)")).toBeInTheDocument();
    // Proposed raw record: bytes 0..1 = 0064, 2..3 = 0258, 4..5 = 0070, pad 6..7 preserved abcd.
    expect(screen.getByText("640058027000abcd")).toBeInTheDocument();
    expect(screen.getAllByText(/abcd → abcd/i).length).toBeGreaterThan(0);

    // Out-of-policy values are shown as field errors, never clamped.
    await user.clear(freqInput);
    await user.type(freqInput, "19");
    expect(freqInput).toHaveValue(19);
    expect(screen.getByText("Not valid for apply")).toBeInTheDocument();
    expect(
      screen.getAllByText(
        /Frequency 19 Hz is outside policy range 20\.\.=20000 Hz \(not clamped\)/,
      ).length,
    ).toBeGreaterThan(0);
    expect(
      screen.getByText(/unavailable while draft fields are invalid/),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Undo last change" }));
    expect(freqInput).toHaveValue(100);
    expect(screen.getByText("Valid draft (local only)")).toBeInTheDocument();

    await user.clear(gainInput);
    await user.type(gainInput, "60.1");
    expect(gainInput).toHaveValue(60.1);
    expect(
      screen.getAllByText(/maps to raw 1201, outside policy range 0\.\.=1200/).length,
    ).toBeGreaterThan(0);

    await user.clear(gainInput);
    await user.type(gainInput, "0");
    await user.clear(bandwidthInput);
    await user.type(bandwidthInput, "10.06");
    expect(
      screen.getAllByText(/maps to raw 1001, outside policy range 0\.\.=1000/).length,
    ).toBeGreaterThan(0);

    await user.click(screen.getByRole("button", { name: "Reset draft" }));
    expect(freqInput).toHaveValue(20);
    expect(gainInput).toHaveValue(0);
    expect(bandwidthInput).toHaveValue(1.17);
    expect(screen.getByText("No draft changes")).toBeInTheDocument();
    expect(
      screen.getAllByText("140058027000abcd").length,
    ).toBeGreaterThanOrEqual(1);
    expect(
      screen.getByText("Proposed record hex (local only)").nextElementSibling,
    ).toHaveTextContent("140058027000abcd");

    // Local edits never triggered any additional backend read or write.
    expect(mocks.readChannel).toHaveBeenCalledTimes(1);
    expectReadOnlyClientUse(mocks);
  });

  it("marks padding and outside-policy slots accurately and excludes them from the nominal curve", async () => {
    const user = userEvent.setup();
    const mocks = makeScreenClient((channel) =>
      makeChannel(channel, (data) => {
        data.peq.bands[0] = {
          ...data.peq.bands[0]!,
          rawHex: "140058027000abcd",
          pad: { hex: "abcd", evidenceClass: "UNKNOWN" },
        };
        data.peq.bands[1] = {
          ...data.peq.bands[1]!,
          rawHex: "0000580270000000",
          freq: {
            ...data.peq.bands[1]!.freq,
            raw: 0,
            hz: 0,
            inStaticCandidateRange: false,
          },
        };
      }),
    );
    render(<PEQScreen client={mocks.client} />);
    await screen.findByRole("heading", { level: 2, name: /Band r00 detail/i });

    const bandGroup = screen.getByRole("group", { name: "PEQ band slots" });
    expect(within(bandGroup).getByRole("button", { name: /r00/ })).toHaveTextContent(
      "pad abcd",
    );
    const band1 = within(bandGroup).getByRole("button", { name: /r01/ });
    expect(band1).toHaveTextContent("unknown / outside policy");
    expect(
      screen.getAllByText(/Bands excluded from summed curve \(outside policy or invalid\): r01/).length,
    ).toBeGreaterThan(0);

    await user.click(band1);
    expect(
      screen.getByLabelText("Frequency (Hz)"),
    ).toHaveValue(0);
    expect(
      screen.getAllByText(/Frequency 0 Hz is outside policy range 20\.\.=20000 Hz \(not clamped\)/).length,
    ).toBeGreaterThan(0);
    expect(
      screen.getByText("Proposed record hex (local only)").nextElementSibling,
    ).toHaveTextContent("unavailable while draft fields are invalid");
    expect(
      screen.getAllByText(
        /Selected band values are invalid or outside policy; its individual curve is not plotted/,
      ).length,
    ).toBeGreaterThan(0);
    expectReadOnlyClientUse(mocks);
  });

  it("switches channels, selects H3 r17 with runtime-verified scope wording", async () => {
    const user = userEvent.setup();
    const mocks = makeScreenClient((channel) =>
      makeChannel(channel, (data) => {
        if (channel === "H3") {
          data.peq.bands[17] = {
            ...data.peq.bands[17]!,
            runtimeVerifiedScope: true,
          };
        }
      }),
    );
    render(<PEQScreen client={mocks.client} />);
    await screen.findByRole("heading", { level: 2, name: /Band r00 detail/i });

    const selector = screen.getByLabelText("Channel");
    expect(within(selector).getAllByRole("option")).toHaveLength(10);
    await user.selectOptions(selector, "H3");
    await screen.findByText(/H3 · block 2/);

    const bandGroup = screen.getByRole("group", { name: "PEQ band slots" });
    await user.click(within(bandGroup).getByRole("button", { name: /r17/ }));
    expect(
      screen.getByRole("heading", { level: 2, name: /Band r17 detail/i }),
    ).toBeInTheDocument();
    expect(screen.getByText("Runtime scope")).toBeInTheDocument();
    expect(
      screen.getAllByText(/inside the documented runtime-verified scope/i).length,
    ).toBeGreaterThan(0);
    expect(mocks.readChannel).toHaveBeenCalledWith("H1");
    expect(mocks.readChannel).toHaveBeenCalledWith("H3");
    expectReadOnlyClientUse(mocks);
  });

  it("shows structured channel-read error and retries the read-only command", async () => {
    const user = userEvent.setup();
    const readChannel = vi
      .fn()
      .mockRejectedValueOnce({
        code: "channel_read_failed",
        message: "Session read failed while decoding channel.",
      } satisfies StudioError)
      .mockResolvedValueOnce(makeChannel("H1"));
    const mocks = makeScreenClient(() => makeChannel("H1"), {
      readChannel: readChannel as never,
    });
    render(<PEQScreen client={mocks.client} />);

    const alert = await screen.findByRole("alert");
    expect(within(alert).getByText("PEQ channel read unavailable")).toBeInTheDocument();
    expect(within(alert).getByText("channel_read_failed")).toBeInTheDocument();
    await user.click(
      within(alert).getByRole("button", { name: /retry peq channel read/i }),
    );
    expect(
      await screen.findByRole("heading", { level: 2, name: /Band r00 detail/i }),
    ).toBeInTheDocument();
    expect(readChannel).toHaveBeenCalledTimes(2);
  });
});
