import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { beforeEach, describe, expect, it } from "vitest";

import { App } from "../App";
import { makeWriteClient } from "./writeClientFixtures";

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
  it("has no axe violations across all 8 main screens and loaded diagnostics/preset states", async () => {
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
