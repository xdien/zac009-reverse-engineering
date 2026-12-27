import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { TimeAlignmentScreen } from "../components/TimeAlignmentScreen";
import type { StudioError } from "../api/types";
import {
  expectReadOnlyClientUse,
  makeChannel,
  makeScreenClient,
} from "./channelFixtures";

beforeEach(() => {
  window.localStorage.clear();
});

type User = ReturnType<typeof userEvent.setup>;

async function setDistance(
  user: User,
  channel: string,
  value: string,
  unit: "cm" | "in" = "cm",
) {
  const input = screen.getByLabelText(`Distance for ${channel} (${unit})`);
  await user.clear(input);
  await user.type(input, value);
}

function resultCard(channel: string): HTMLElement {
  return screen.getByRole("listitem", {
    name: `Proposed delay for ${channel}`,
  });
}

describe("Time Alignment screen (read-only r31, local calculator + drafts)", () => {
  it("shows raw/engineering values, evidence classes, hypotheses and local-only banner", async () => {
    const mocks = makeScreenClient((channel) => makeChannel(channel));
    render(<TimeAlignmentScreen client={mocks.client} />);

    expect(
      await screen.findByRole("heading", { level: 1, name: "Time Alignment" }),
    ).toBeInTheDocument();
    expect(
      await screen.findByRole("heading", {
        level: 2,
        name: "Current r31 time-alignment decode",
      }),
    ).toBeInTheDocument();

    expect(
      screen.getByText("Local draft — not written to device; validation only"),
    ).toBeInTheDocument();
    expect(screen.getByText("Simulated device")).toBeInTheDocument();
    expect(screen.queryByText(/\bLIVE\b/)).toBeNull();

    expect(screen.getByText(/0 \(0x0000\)/)).toBeInTheDocument();
    expect(screen.getByText(/inside H3-tested runtime set/)).toBeInTheDocument();
    expect(screen.getByText(/raw \/ 48000 s/)).toBeInTheDocument();
    expect(screen.getAllByText(/0\.0 ms/).length).toBeGreaterThan(0);
    expect(screen.getByText("functional: VERIFIED_RUNTIME")).toBeInTheDocument();
    expect(screen.getAllByText("encoding: INFERRED").length).toBeGreaterThan(0);
    expect(screen.getByText("DCP680: INFERRED")).toBeInTheDocument();
    expect(screen.getByText("max delay: UNKNOWN")).toBeInTheDocument();
    expect(screen.getByText("persistence: UNKNOWN")).toBeInTheDocument();
    expect(screen.getByText("r31[6]: UNKNOWN")).toBeInTheDocument();
    expect(screen.getByText("r31[7]: UNKNOWN")).toBeInTheDocument();
    expect(screen.getAllByText(/34\.3 cm/).length).toBeGreaterThan(0);
    expect(screen.getAllByText(/0106/).length).toBeGreaterThan(0);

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

  it("validates manual time raw against u16 + H3-tested policy without clamping, preserves bytes, undo/reset", async () => {
    const user = userEvent.setup();
    const mocks = makeScreenClient((channel) => makeChannel(channel));
    render(<TimeAlignmentScreen client={mocks.client} />);
    await screen.findByRole("heading", {
      level: 2,
      name: "Current r31 time-alignment decode",
    });

    const rawInput = screen.getByLabelText("Draft time raw (u16, r31[4:6])");
    expect(rawInput).toHaveValue(0);
    expect(screen.getByText("No draft changes")).toBeInTheDocument();

    await user.clear(rawInput);
    await user.type(rawInput, "6");
    expect(rawInput).toHaveValue(6);
    expect(
      screen.getAllByText("Not valid for apply").length,
    ).toBeGreaterThanOrEqual(1);
    expect(
      screen.getAllByText(
        /Time raw 6 is transport-valid \(u16\) but outside the H3-tested policy set \{0, 5, 10, 20\}; local draft is not valid for apply \(not clamped\)/,
      ).length,
    ).toBeGreaterThan(0);
    expect(
      screen.getByText("Proposed r31 hex (local)").nextElementSibling,
    ).toHaveTextContent("0000580206000106");
    expect(
      screen.getByText("Preserved bytes 0..3 and 6..7").nextElementSibling,
    ).toHaveTextContent("0106 → 0106");

    await user.clear(rawInput);
    await user.type(rawInput, "20");
    expect(rawInput).toHaveValue(20);
    expect(screen.getByText("Valid draft (local only)")).toBeInTheDocument();
    expect(
      screen.getByText(/raw 20 → Core 48 kHz 0\.417 ms \(INFERRED\)/),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/DCP680 hypothesis 2\.000 ms \/ 68\.60 cm/),
    ).toBeInTheDocument();
    expect(
      screen.getByText("Proposed r31 hex (local)").nextElementSibling,
    ).toHaveTextContent("0000580214000106");

    await user.clear(rawInput);
    await user.type(rawInput, "65536");
    expect(rawInput).toHaveValue(65536);
    expect(
      screen.getAllByText(/outside u16 transport range 0\.\.=65535 \(not clamped\)/)
        .length,
    ).toBeGreaterThan(0);
    expect(screen.getByText("Invalid u16 raw")).toBeInTheDocument();
    expect(
      screen.getByText("Proposed r31 hex (local)").nextElementSibling,
    ).toHaveTextContent("unavailable while draft raw is invalid");

    await user.clear(rawInput);
    await user.type(rawInput, "1.5");
    expect(
      screen.getAllByText(/must be an integer in 0\.\.=65535/).length,
    ).toBeGreaterThan(0);

    await user.click(screen.getByRole("button", { name: "Undo last change" }));
    expect(rawInput).toHaveValue(65536);
    await user.click(screen.getByRole("button", { name: "Undo last change" }));
    expect(rawInput).toHaveValue(20);
    await user.click(screen.getByRole("button", { name: "Undo last change" }));
    expect(rawInput).toHaveValue(6);
    await user.click(screen.getByRole("button", { name: "Undo last change" }));
    expect(rawInput).toHaveValue(0);
    expect(screen.getByText("No draft changes")).toBeInTheDocument();

    await user.clear(rawInput);
    await user.type(rawInput, "5");
    expect(screen.getByText("Valid draft (local only)")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Reset draft" }));
    expect(rawInput).toHaveValue(0);
    expect(screen.getByText("No draft changes")).toBeInTheDocument();

    expect(mocks.readChannel).toHaveBeenCalledTimes(1);
    expectReadOnlyClientUse(mocks);
  });

  it("converts local delay to draft raw via the selected INFERRED model without clamping", async () => {
    const user = userEvent.setup();
    const mocks = makeScreenClient((channel) => makeChannel(channel));
    render(<TimeAlignmentScreen client={mocks.client} />);
    await screen.findByRole("heading", {
      level: 2,
      name: "Current r31 time-alignment decode",
    });

    const delayInput = screen.getByLabelText("Delay (ms)");
    const rawInput = screen.getByLabelText("Draft time raw (u16, r31[4:6])");
    const convert = screen.getByRole("button", {
      name: "Convert delay to draft raw",
    });

    await user.type(delayInput, "0.5");
    await user.click(convert);
    expect(rawInput).toHaveValue(24);
    expect(
      screen.getAllByText("Not valid for apply").length,
    ).toBeGreaterThanOrEqual(1);
    expect(
      screen.getAllByText(/Time raw 24 is transport-valid \(u16\) but outside/).length,
    ).toBeGreaterThan(0);

    // Switching model to DCP680 hypothesis: 0.5 ms -> raw 5 (policy-valid set).
    await user.selectOptions(
      screen.getByLabelText("Draft raw encoding model (INFERRED)"),
      "dcp680",
    );
    await user.click(convert);
    expect(rawInput).toHaveValue(5);
    expect(screen.getByText("Valid draft (local only)")).toBeInTheDocument();
    expect(
      screen.getByText(/DCP680 formatter hypothesis: raw<100 -> raw\*0\.1 ms/),
    ).toBeInTheDocument();

    // Negative delay is rejected, draft unchanged.
    await user.clear(delayInput);
    await user.type(delayInput, "-1");
    await user.click(convert);
    expect(rawInput).toHaveValue(5);
    expect(
      screen.getAllByText(/Delay must be a non-negative finite number of ms/).length,
    ).toBeGreaterThan(0);

    // Out-of-u16-ceiling delay is rejected, not clamped.
    await user.selectOptions(
      screen.getByLabelText("Draft raw encoding model (INFERRED)"),
      "core48k",
    );
    await user.clear(delayInput);
    await user.type(delayInput, "2000");
    await user.click(convert);
    expect(rawInput).toHaveValue(5);
    expect(
      screen.getAllByText(/exceeds the u16 48 kHz ceiling/).length,
    ).toBeGreaterThan(0);
    expectReadOnlyClientUse(mocks);
  });

  it("computes proposed delays with temperature, reference, units and rounding", async () => {
    const user = userEvent.setup();
    const mocks = makeScreenClient((channel) => makeChannel(channel));
    render(<TimeAlignmentScreen client={mocks.client} />);
    await screen.findByRole("heading", {
      level: 2,
      name: "Current r31 time-alignment decode",
    });

    expect(
      screen.getByText(/Local model — not device values/),
    ).toBeInTheDocument();
    expect(screen.getByText(/343\.000 m\/s/)).toBeInTheDocument();
    expect(
      screen.getByText(/c\(T\) = 343\.0 × sqrt\(\(273\.15 \+ T\) \/ 293\.15\) m\/s/),
    ).toBeInTheDocument();
    expect(
      screen.getAllByText(/ms to 3 decimals, cm\/in to 2 decimals/).length,
    ).toBeGreaterThan(0);
    expect(screen.getAllByLabelText(/Distance for H\d+ \(cm\)/)).toHaveLength(10);

    await setDistance(user, "H1", "100");
    await setDistance(user, "H2", "300");
    await setDistance(user, "H3", "200");

    expect(screen.getByText(/reference output H2/)).toBeInTheDocument();
    expect(screen.getByText(/farthest speaker \(auto\)/)).toBeInTheDocument();

    let h1 = resultCard("H1");
    expect(within(h1).getByText(/5\.831 ms/)).toBeInTheDocument();
    expect(within(h1).getByText("Out of policy")).toBeInTheDocument();
    expect(within(h1).getByText(/280 \(Core 48 kHz\)/)).toBeInTheDocument();
    expect(
      within(h1).getByText(/outside the H3-tested policy set/),
    ).toBeInTheDocument();

    const h2 = resultCard("H2");
    expect(within(h2).getByText(/0\.000 ms/)).toBeInTheDocument();
    expect(within(h2).getByText("Policy-valid candidate")).toBeInTheDocument();
    expect(within(h2).getByText(/raw in tested set/)).toBeInTheDocument();

    const h3 = resultCard("H3");
    expect(within(h3).getByText(/2\.915 ms/)).toBeInTheDocument();
    expect(within(h3).getByText(/140 \(Core 48 kHz\)/)).toBeInTheDocument();
    expect(within(h3).getByText("Out of policy")).toBeInTheDocument();

    // Temperature variation changes speed of sound and delays.
    const tempInput = screen.getByLabelText("Ambient temperature (°C)");
    await user.clear(tempInput);
    await user.type(tempInput, "0");
    expect(screen.getByText(/331\.093 m\/s/)).toBeInTheDocument();
    h1 = resultCard("H1");
    expect(within(h1).getByText(/6\.041 ms/)).toBeInTheDocument();
    await user.clear(tempInput);
    await user.type(tempInput, "30");
    expect(screen.getByText(/348\.801 m\/s/)).toBeInTheDocument();
    h1 = resultCard("H1");
    expect(within(h1).getByText(/5\.734 ms/)).toBeInTheDocument();

    // Result units: cm and in conversions of the same delay.
    await user.clear(tempInput);
    await user.type(tempInput, "20");
    const outputUnit = screen.getByLabelText("Delay result unit");
    await user.selectOptions(outputUnit, "cm");
    h1 = resultCard("H1");
    expect(within(h1).getByText(/200\.00 cm/)).toBeInTheDocument();
    await user.selectOptions(outputUnit, "in");
    h1 = resultCard("H1");
    expect(within(h1).getByText(/78\.74 in/)).toBeInTheDocument();

    // Distance input unit: inches.
    await user.selectOptions(screen.getByLabelText("Distance input unit"), "in");
    expect(screen.getAllByLabelText(/Distance for H\d+ \(in\)/)).toHaveLength(10);
    await setDistance(user, "H1", "39.37007874", "in");
    await setDistance(user, "H2", "118.11023622", "in");
    await setDistance(user, "H3", "78.74015748", "in");
    await user.selectOptions(outputUnit, "ms");
    h1 = resultCard("H1");
    expect(within(h1).getByText(/5\.831 ms/)).toBeInTheDocument();
    expectReadOnlyClientUse(mocks);
  });

  it("uses explicit reference, flags negative delays, and disables draft for out-of-policy raw", async () => {
    const user = userEvent.setup();
    const mocks = makeScreenClient((channel) => makeChannel(channel));
    render(<TimeAlignmentScreen client={mocks.client} />);
    await screen.findByRole("heading", {
      level: 2,
      name: "Current r31 time-alignment decode",
    });

    await setDistance(user, "H1", "100");
    await setDistance(user, "H2", "300");
    await setDistance(user, "H3", "200");
    await user.selectOptions(screen.getByLabelText("Reference output"), "H1");

    expect(screen.getByText(/reference output H1/)).toBeInTheDocument();
    const h1Card = resultCard("H1");
    expect(within(h1Card).getByText(/0\.000 ms/)).toBeInTheDocument();
    expect(within(h1Card).getByText("Policy-valid candidate")).toBeInTheDocument();

    const h2Card = resultCard("H2");
    expect(within(h2Card).getByText(/-5\.831 ms/)).toBeInTheDocument();
    expect(within(h2Card).getByText(/Negative delay/)).toBeInTheDocument();
    expect(within(h2Card).getAllByText(/not clamped/).length).toBeGreaterThan(0);
    expect(within(h2Card).getByText("Out of policy")).toBeInTheDocument();
    expect(within(h2Card).getByText(/not valid for apply \(flagged, not clamped\)/)).toBeInTheDocument();

    // Switch selected channel to H2; calculator state persists, and the
    // out-of-policy negative delay cannot be placed into the draft.
    await user.selectOptions(screen.getByLabelText("Channel"), "H2");
    await screen.findByRole("heading", {
      level: 2,
      name: "Time-alignment draft for H2",
    });
    const h2After = resultCard("H2");
    const useButton = within(h2After).getByRole("button", {
      name: /Use H2 derived raw as local draft/,
    });
    expect(useButton).toBeDisabled();
    expect(
      within(resultCard("H1")).queryByRole("button", {
        name: /Use H1 derived raw/,
      }),
    ).toBeNull();
    expect(screen.getByText(/-5\.831 ms/)).toBeInTheDocument();
    expectReadOnlyClientUse(mocks);
  });

  it("maps a policy-valid calculator raw into the selected local draft and flags invalid inputs", async () => {
    const user = userEvent.setup();
    const mocks = makeScreenClient((channel) => makeChannel(channel));
    render(<TimeAlignmentScreen client={mocks.client} />);
    await screen.findByRole("heading", {
      level: 2,
      name: "Current r31 time-alignment decode",
    });

    await setDistance(user, "H1", "100");
    await setDistance(user, "H2", "114.2916667");

    const h1 = resultCard("H1");
    expect(within(h1).getByText(/0\.417 ms/)).toBeInTheDocument();
    expect(within(h1).getByText(/20 \(Core 48 kHz\)/)).toBeInTheDocument();
    expect(within(h1).getByText("Policy-valid candidate")).toBeInTheDocument();

    const useButton = within(h1).getByRole("button", {
      name: "Use H1 derived raw as local draft (local only)",
    });
    expect(useButton).toBeEnabled();
    await user.click(useButton);
    expect(screen.getByLabelText("Draft time raw (u16, r31[4:6])")).toHaveValue(20);
    expect(screen.getByText("Valid draft (local only)")).toBeInTheDocument();

    // Invalid negative distance and temperature are flagged, never clamped.
    await setDistance(user, "H1", "-5");
    expect(
      screen.getAllByText(/must be non-negative; negative distance is not clamped/)
        .length,
    ).toBeGreaterThan(0);
    expect(screen.getByLabelText("Distance for H1 (cm)")).toHaveValue(-5);

    const tempInput = screen.getByLabelText("Ambient temperature (°C)");
    await user.clear(tempInput);
    await user.type(tempInput, "-300");
    expect(
      screen.getAllByText(/Ambient temperature -300 °C is invalid/).length,
    ).toBeGreaterThan(0);
    expectReadOnlyClientUse(mocks);
  });

  it("shows structured error and retries the read-only channel read", async () => {
    const user = userEvent.setup();
    const readChannel = vi
      .fn()
      .mockRejectedValueOnce({
        code: "channel_read_failed",
        message: "Session read failed while decoding time alignment.",
      } satisfies StudioError)
      .mockResolvedValue(makeChannel("H1"));
    const mocks = makeScreenClient(() => makeChannel("H1"), {
      readChannel: readChannel as never,
    });
    render(<TimeAlignmentScreen client={mocks.client} />);

    const alert = await screen.findByRole("alert");
    expect(
      within(alert).getByText("Time-alignment channel read unavailable"),
    ).toBeInTheDocument();
    await user.click(
      within(alert).getByRole("button", {
        name: /retry time-alignment channel read/i,
      }),
    );
    expect(
      await screen.findByRole("heading", {
        level: 2,
        name: "Current r31 time-alignment decode",
      }),
    ).toBeInTheDocument();
    expect(readChannel).toHaveBeenCalledTimes(2);
  });
});
