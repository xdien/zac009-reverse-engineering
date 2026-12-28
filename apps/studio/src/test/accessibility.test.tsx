import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { App } from "../App";
import {
  makeAutoEqProposal,
  makeAutoEqRefusal,
  makeAutoTaAcousticProposal,
  makeAutoTaAcousticRefusal,
  makeMeasurementList,
  makeWriteClient,
} from "./writeClientFixtures";

beforeEach(() => {
  window.localStorage.clear();
});

function formatViolations(violations: axe.Result[]): string {
  return violations
    .map((violation) => {
      const nodes = violation.nodes
        .map((node) => `  - ${node.target.join(" ")}: ${node.failureSummary}`)
        .join("\n");
      return `[${violation.impact ?? "unknown"}] ${violation.id}: ${violation.help}\n${nodes}`;
    })
    .join("\n\n");
}

/**
 * Runs axe-core WCAG 2 A/AA rules in jsdom over the current document.
 *
 * jsdom has no layout/paint engine, so `color-contrast` cannot be evaluated
 * here and is disabled; dark-theme token contrast (--text/--muted/--faint/
 * --signal/--amber/--danger on --bg-* surfaces) is checked manually in review.
 */
async function expectNoAxeViolations(label: string) {
  const results = await axe.run(document.body, {
    runOnly: {
      type: "tag",
      values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"],
    },
    rules: {
      "color-contrast": { enabled: false },
    },
  });
  expect(results.violations, `${label}:\n${formatViolations(results.violations)}`).toEqual([]);
}

describe("Automated accessibility (axe-core WCAG A/AA in jsdom)", () => {
  it("has no axe violations across the 8 existing main screens and loaded diagnostics/preset states", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    render(<App client={mocks.client} />);

    await screen.findByRole("region", { name: /device identity/i });
    await expectNoAxeViolations("Connection");

    const nav = screen.getByRole("navigation", { name: /studio sections/i });

    await user.click(within(nav).getByRole("button", { name: /Overview/ }));
    await screen.findByRole("heading", {
      level: 2,
      name: /channel summary h1–h10/i,
    });
    await expectNoAxeViolations("Overview");

    await user.click(within(nav).getByRole("button", { name: /Mixer/ }));
    await screen.findByRole("heading", {
      level: 2,
      name: /routing matrix \(current\)/i,
    });
    await expectNoAxeViolations("Mixer");

    await user.click(within(nav).getByRole("button", { name: /PEQ/ }));
    await screen.findByRole("heading", {
      level: 2,
      name: /peq channel summary/i,
    });
    await expectNoAxeViolations("PEQ");

    await user.click(within(nav).getByRole("button", { name: /Crossover/ }));
    await screen.findByRole("heading", {
      level: 2,
      name: /crossover r32 current values/i,
    });
    await expectNoAxeViolations("Crossover");

    await user.click(
      within(nav).getByRole("button", { name: /Time Alignment/ }),
    );
    await screen.findByRole("heading", {
      level: 2,
      name: /current r31 time-alignment decode/i,
    });
    await expectNoAxeViolations("Time Alignment");

    await user.click(within(nav).getByRole("button", { name: /Presets/ }));
    await screen.findByRole("heading", { level: 1, name: "Presets" });
    await screen.findByRole("heading", { level: 3, name: "Listed Preset" });
    await expectNoAxeViolations("Presets library");

    // Load a prior-session preset snapshot (zero writes) and check the
    // expanded load-result panel.
    await user.click(
      screen.getByRole("button", {
        name: /Load source snapshot for restore \(zero writes\)/i,
      }),
    );
    await screen.findByRole("heading", {
      level: 4,
      name: /Snapshot loaded for restore \(not applied\)/i,
    });
    await expectNoAxeViolations("Presets loaded snapshot");

    await user.click(within(nav).getByRole("button", { name: /Diagnostics/ }));
    await screen.findByText("Trace counts");
    await user.click(
      screen.getByRole("button", {
        name: /Generate sanitized export \(in-memory\)/i,
      }),
    );
    await screen.findByLabelText("Sanitized diagnostic bundle preview");
    await user.click(
      screen.getByRole("button", { name: /Read channel \(read-only\)/i }),
    );
    await screen.findByRole("heading", { level: 3, name: /H1 · block 0/i });
    await expectNoAxeViolations("Diagnostics trace/export/channel");
  }, 30000);
});

describe("Automated accessibility — Analysis workspace (axe-core WCAG A/AA in jsdom)", () => {
  it("has no axe violations for Measurements, Auto EQ proposal/refusal, Auto TA manual proposal and acoustic refusal/proposal", async () => {
    const user = userEvent.setup();
    const list = makeMeasurementList();
    const refWav = list.measurements[1];
    const spkWav = {
      ...refWav,
      measurementId: "m3",
      channelLabel: "SPK",
      sourceName: "SYNTHETIC-demo-spk-impulse.wav",
    };
    const measurementList = vi.fn(async () =>
      makeMeasurementList({
        count: 3,
        measurements: [list.measurements[0], refWav, spkWav],
      }),
    );
    const autoEqPropose = vi.fn(async (request: {
      measurementFlags?: { clippingDetected?: boolean };
    }) =>
      request.measurementFlags?.clippingDetected
        ? makeAutoEqRefusal()
        : makeAutoEqProposal(),
    );
    const autoTaAcoustic = vi.fn(async (request: {
      calibration?: { referenceValidated?: boolean };
    }) =>
      request.calibration?.referenceValidated
        ? makeAutoTaAcousticProposal()
        : makeAutoTaAcousticRefusal(),
    );
    const mocks = makeWriteClient({
      measurementList,
      autoEqPropose,
      autoTaAcoustic,
    });
    render(<App client={mocks.client} />);
    await screen.findByRole("region", { name: /device identity/i });
    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    await user.click(within(nav).getByRole("button", { name: /Analysis/ }));
    await screen.findByRole("heading", { level: 1, name: "Analysis" });
    await screen.findByText("3 / 32");
    await expectNoAxeViolations("Analysis Measurements list");

    await user.click(screen.getByRole("button", { name: "Preview m1" }));
    await screen.findByRole("img", {
      name: /CSV frequency response preview/i,
    });
    await expectNoAxeViolations("Analysis Measurements preview");

    const tabs = screen.getByRole("tablist", { name: "Analysis sections" });
    await user.click(within(tabs).getByRole("tab", { name: "Auto EQ" }));
    await screen.findByRole("heading", { name: "Auto EQ workspace" });
    await expectNoAxeViolations("Auto EQ form");
    await user.click(screen.getByRole("checkbox", { name: /m1 · csv_response/ }));
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    await screen.findByRole("heading", { name: "Auto EQ proposal" });
    await expectNoAxeViolations("Auto EQ proposal");

    await user.click(screen.getByRole("checkbox", { name: "Clipping detected" }));
    await user.click(
      screen.getByRole("button", { name: /Run Auto EQ proposal/ }),
    );
    await screen.findByRole("heading", {
      name: /Auto EQ refused — no proposal created/i,
    });
    await expectNoAxeViolations("Auto EQ refusal");

    await user.click(within(tabs).getByRole("tab", { name: "Auto TA" }));
    await screen.findByRole("heading", {
      name: "Manual distance delay calculator",
    });
    await user.click(
      screen.getByRole("button", { name: /Calculate manual Auto TA/ }),
    );
    await screen.findByRole("heading", { name: "Manual Auto TA proposal" });
    await expectNoAxeViolations("Auto TA manual proposal");

    await user.click(
      screen.getByRole("tab", { name: "Acoustic estimator" }),
    );
    await screen.findByRole("heading", {
      name: "Acoustic Auto TA estimator",
    });
    await user.selectOptions(
      screen.getByLabelText(/Reference WAV measurement/i),
      "m2",
    );
    const row1 = screen.getByRole("group", {
      name: "WAV measurements for row 1",
    });
    await user.click(
      within(row1).getByRole("checkbox", { name: /m2 · / }),
    );
    const row2 = screen.getByRole("group", {
      name: "WAV measurements for row 2",
    });
    await user.click(
      within(row2).getByRole("checkbox", { name: /m3 · / }),
    );
    await expectNoAxeViolations("Acoustic Auto TA form");
    await user.click(
      screen.getByRole("button", { name: /Estimate acoustic Auto TA/ }),
    );
    await screen.findByRole("heading", {
      name: /Acoustic Auto TA refused — no proposal created/i,
    });
    await expectNoAxeViolations("Acoustic Auto TA refusal");

    await user.click(screen.getByRole("checkbox", { name: /referenceValidated/ }));
    await user.click(screen.getByRole("checkbox", { name: /commonClockSession/ }));
    await user.type(
      screen.getByLabelText(/Latency uncertainty \(ms/i),
      "0.1",
    );
    await user.click(
      screen.getByRole("button", { name: /Estimate acoustic Auto TA/ }),
    );
    await screen.findByRole("heading", { name: "Acoustic Auto TA proposal" });
    await expectNoAxeViolations("Acoustic Auto TA proposal");
  }, 120000);
});
