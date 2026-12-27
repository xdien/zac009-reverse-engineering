import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { CrossoverScreen } from "../components/CrossoverScreen";
import type { StudioError } from "../api/types";
import {
  expectReadOnlyClientUse,
  makeChannel,
  makeScreenClient,
} from "./channelFixtures";

beforeEach(() => {
  window.localStorage.clear();
});

describe("Crossover editor screen (r32 supported fields only, local drafts)", () => {
  it("renders decoded frequencies, disabled type/slope controls, no fake response curve", async () => {
    const mocks = makeScreenClient((channel) => makeChannel(channel));
    render(<CrossoverScreen client={mocks.client} />);

    expect(
      await screen.findByRole("heading", { level: 1, name: "Crossover" }),
    ).toBeInTheDocument();
    expect(
      await screen.findByRole("heading", {
        level: 2,
        name: "Crossover r32 current values",
      }),
    ).toBeInTheDocument();

    expect(
      screen.getByText("Local draft — not written to device; validation only"),
    ).toBeInTheDocument();
    expect(screen.getByText("Simulated device")).toBeInTheDocument();
    expect(screen.queryByText(/\bLIVE\b/)).toBeNull();

    expect(screen.getByText(/20 Hz \(raw 20\)/)).toBeInTheDocument();
    expect(screen.getByText(/16000 Hz \(raw 16000\)/)).toBeInTheDocument();
    expect(screen.getByText("HPF freq: VERIFIED_RUNTIME")).toBeInTheDocument();
    expect(screen.getAllByText("LPF freq: VERIFIED_RUNTIME").length).toBeGreaterThan(0);
    expect(screen.getByText("Toggles unsupported")).toBeInTheDocument();

    for (const pattern of [
      /HPF type — not decoded \/ unsupported/i,
      /HPF slope — not decoded \/ unsupported/i,
      /LPF type — not decoded \/ unsupported/i,
      /LPF slope — not decoded \/ unsupported/i,
    ]) {
      expect(screen.getByLabelText(pattern)).toBeDisabled();
    }
    expect(
      screen.getByLabelText(/Crossover on\/off toggles — not decoded \/ unsupported/i),
    ).toBeDisabled();

    expect(
      screen.getByText(/predicted response model not documented — no curve/i),
    ).toBeInTheDocument();
    expect(screen.getByText("No curve")).toBeInTheDocument();
    expect(screen.queryByRole("img")).toBeNull();

    expect(screen.getByLabelText("Channel")).toHaveValue("H1");
    expect(
      within(screen.getByLabelText("Channel")).getAllByRole("option"),
    ).toHaveLength(10);
    expect(
      screen.queryByRole("button", { name: /apply|write|save|restore/i }),
    ).toBeNull();
    expect(mocks.readChannel).toHaveBeenCalledTimes(1);
    expect(mocks.readChannel).toHaveBeenCalledWith("H1");
    expectReadOnlyClientUse(mocks);
  });

  it("edits HPF/LPF frequencies, validates 1..=20000 without clamp, preserves bytes 2/3/6/7, undo/reset", async () => {
    const user = userEvent.setup();
    const mocks = makeScreenClient((channel) => makeChannel(channel));
    render(<CrossoverScreen client={mocks.client} />);
    await screen.findByRole("heading", {
      level: 2,
      name: "Crossover r32 current values",
    });

    const hpf = screen.getByLabelText("HPF frequency (Hz)");
    const lpf = screen.getByLabelText("LPF frequency (Hz)");
    expect(hpf).toHaveValue(20);
    expect(lpf).toHaveValue(16000);
    expect(screen.getByText("No draft changes")).toBeInTheDocument();

    await user.clear(hpf);
    await user.type(hpf, "100");
    expect(screen.getByText("Valid draft (local only)")).toBeInTheDocument();
    expect(
      screen.getByText(/HPF: current 20 Hz → proposed 100 Hz/),
    ).toBeInTheDocument();
    expect(
      screen.getByText("Proposed r32 hex (local)").nextElementSibling,
    ).toHaveTextContent("64000001803e0001");
    expect(
      screen.getAllByText(/00010001 → 00010001/).length,
    ).toBeGreaterThan(0);

    await user.clear(lpf);
    await user.type(lpf, "20000");
    expect(
      screen.getByText(/LPF: current 16000 Hz → proposed 20000 Hz/),
    ).toBeInTheDocument();
    expect(
      screen.getByText("Proposed r32 hex (local)").nextElementSibling,
    ).toHaveTextContent("64000001204e0001");

    // Out of policy: 0 and 20001 are flagged, not clamped.
    await user.clear(hpf);
    await user.type(hpf, "0");
    expect(hpf).toHaveValue(0);
    expect(screen.getByText("Not valid for apply")).toBeInTheDocument();
    expect(
      screen.getAllByText(
        /HPF frequency 0 Hz is outside policy range 1\.\.=20000 Hz \(not clamped\)/,
      ).length,
    ).toBeGreaterThan(0);
    expect(
      screen.getByText(/unavailable while draft fields are invalid/),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Undo last change" }));
    expect(hpf).toHaveValue(100);
    expect(lpf).toHaveValue(20000);
    expect(screen.getByText("Valid draft (local only)")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Undo last change" }));
    expect(hpf).toHaveValue(100);
    expect(lpf).toHaveValue(16000);
    await user.click(screen.getByRole("button", { name: "Undo last change" }));
    expect(hpf).toHaveValue(20);
    expect(lpf).toHaveValue(16000);
    expect(screen.getByText("No draft changes")).toBeInTheDocument();

    await user.clear(hpf);
    await user.type(hpf, "20001");
    expect(
      screen.getAllByText(
        /HPF frequency 20001 Hz is outside policy range 1\.\.=20000 Hz \(not clamped\)/,
      ).length,
    ).toBeGreaterThan(0);

    await user.click(screen.getByRole("button", { name: "Reset draft" }));
    expect(hpf).toHaveValue(20);
    expect(lpf).toHaveValue(16000);
    expect(screen.getByText("No draft changes")).toBeInTheDocument();

    // Boundary values 1 and 20000 are accepted exactly.
    await user.clear(hpf);
    await user.type(hpf, "1");
    expect(screen.getByText("Valid draft (local only)")).toBeInTheDocument();
    expect(
      screen.getByText("Proposed r32 hex (local)").nextElementSibling,
    ).toHaveTextContent("01000001803e0001");
    await user.clear(hpf);
    expect(
      screen.getAllByText(/HPF frequency is required\./).length,
    ).toBeGreaterThan(0);

    expect(mocks.readChannel).toHaveBeenCalledTimes(1);
    expectReadOnlyClientUse(mocks);
  });

  it("shows error and retries with channel switch support", async () => {
    const user = userEvent.setup();
    const readChannel = vi
      .fn()
      .mockRejectedValueOnce({
        code: "channel_read_failed",
        message: "Session read failed while decoding crossover.",
      } satisfies StudioError)
      .mockResolvedValue(makeChannel("H2"));
    const mocks = makeScreenClient(() => makeChannel("H1"), {
      readChannel: readChannel as never,
    });
    render(<CrossoverScreen client={mocks.client} />);

    const alert = await screen.findByRole("alert");
    expect(
      within(alert).getByText("Crossover channel read unavailable"),
    ).toBeInTheDocument();
    await user.selectOptions(screen.getByLabelText("Channel"), "H2");
    expect(
      await screen.findByText(/H2 · block 1/),
    ).toBeInTheDocument();
    expect(readChannel).toHaveBeenCalledWith("H2");
  });
});
