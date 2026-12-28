import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";

import { App } from "../App";
import { makeWriteClient } from "./writeClientFixtures";

describe("Analysis navigation shell", () => {
  it("adds Analysis nav/status with truthful offline scope and announcements", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    render(<App client={mocks.client} />);
    await screen.findByRole("region", { name: /device identity/i });

    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    const buttons = within(nav).getAllByRole("button");
    expect(buttons).toHaveLength(9);
    const analysisButton = within(nav).getByRole("button", {
      name: /Analysis/,
    });
    expect(analysisButton).toHaveTextContent("09");
    expect(analysisButton).toHaveTextContent("Analysis");
    expect(analysisButton).toHaveTextContent("Ready");
    expect(
      within(nav).getByRole("button", { name: /Connection/ }),
    ).toHaveTextContent("Default");
    expect(
      within(nav).getByRole("button", { name: /Connection/ }),
    ).not.toHaveTextContent(/\bActive\b/i);
    expect(within(nav).queryByText(/LIVE/i)).toBeNull();
    expect(
      within(nav).getByText(/Phase 3–4 · offline & simulator/i),
    ).toBeInTheDocument();

    await user.click(analysisButton);
    expect(
      await screen.findByRole("heading", { level: 1, name: "Analysis" }),
    ).toBeInTheDocument();
    expect(analysisButton).toHaveAttribute("aria-current", "page");
    // Only the selected page has active state; Connection never carries a
    // static "Active" tag/indicator.
    expect(
      within(nav).getByRole("button", { name: /Connection/ }),
    ).not.toHaveAttribute("aria-current");
    expect(
      within(nav).getByRole("button", { name: /Overview/ }),
    ).not.toHaveAttribute("aria-current");
    await waitFor(() => expect(screen.getByRole("main")).toHaveFocus());

    const banner = screen.getByRole("banner");
    expect(
      within(banner).getByText(
        "Analysis commands: zero device/simulator I/O",
      ),
    ).toBeInTheDocument();
    expect(
      within(banner).getByText("Other screens: device reads read-only"),
    ).toBeInTheDocument();
    expect(
      within(banner).queryByText("Device reads: read-only"),
    ).toBeNull();
    expect(
      within(banner).queryByText("Simulator writes: explicit confirm"),
    ).toBeNull();
    expect(document.getElementById("view-announcement")).toHaveTextContent(
      /Navigated to Analysis\. Offline analysis commands perform zero device\/simulator reads or writes; proposal-only outputs\./i,
    );
  });

  it("supports accessible Analysis tabs, roving tabindex and arrow/home/end keys", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    render(<App client={mocks.client} />);
    await screen.findByRole("region", { name: /device identity/i });

    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    await user.click(within(nav).getByRole("button", { name: /Analysis/ }));
    await screen.findByRole("heading", { level: 1, name: "Analysis" });

    const tablist = screen.getByRole("tablist", { name: "Analysis sections" });
    const measurementsTab = within(tablist).getByRole("tab", {
      name: "Measurements",
    });
    const autoEqTab = within(tablist).getByRole("tab", { name: "Auto EQ" });
    const autoTaTab = within(tablist).getByRole("tab", { name: "Auto TA" });
    expect(measurementsTab).toHaveAttribute("aria-selected", "true");
    expect(measurementsTab).toHaveAttribute("tabindex", "0");
    expect(autoEqTab).toHaveAttribute("aria-selected", "false");
    expect(autoEqTab).toHaveAttribute("tabindex", "-1");
    expect(measurementsTab).toHaveAttribute(
      "aria-controls",
      "analysis-panel-measurements",
    );
    expect(
      screen.getByRole("tabpanel", { name: "Measurements" }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("tabpanel", { name: "Auto EQ" }),
    ).toBeNull(); // hidden panels are excluded from the accessibility tree

    measurementsTab.focus();
    await user.keyboard("{ArrowRight}");
    expect(autoEqTab).toHaveFocus();
    expect(autoEqTab).toHaveAttribute("aria-selected", "true");
    expect(
      await screen.findByRole("heading", { name: "Auto EQ workspace" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("tabpanel", { name: "Auto EQ" })).toHaveAttribute(
      "id",
      "analysis-panel-auto-eq",
    );

    await user.keyboard("{ArrowRight}");
    expect(autoTaTab).toHaveFocus();
    expect(
      await screen.findByRole("heading", {
        name: "Manual distance delay calculator",
      }),
    ).toBeInTheDocument();
    await user.keyboard("{Home}");
    expect(measurementsTab).toHaveFocus();
    expect(measurementsTab).toHaveAttribute("aria-selected", "true");
    await user.keyboard("{End}");
    expect(autoTaTab).toHaveFocus();
    expect(autoTaTab).toHaveAttribute("aria-selected", "true");

    // Inner Auto TA tablist uses the same accessible pattern.
    const manualTab = screen.getByRole("tab", { name: "Manual calculator" });
    const acousticTab = screen.getByRole("tab", {
      name: "Acoustic estimator",
    });
    expect(manualTab).toHaveAttribute("aria-selected", "true");
    expect(manualTab).toHaveAttribute(
      "aria-controls",
      "auto-ta-panel-manual",
    );
    manualTab.focus();
    await user.keyboard("{ArrowRight}");
    expect(acousticTab).toHaveFocus();
    expect(acousticTab).toHaveAttribute("aria-selected", "true");
    expect(
      await screen.findByRole("heading", {
        name: "Acoustic Auto TA estimator",
      }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("tabpanel", { name: "Acoustic estimator" }),
    ).toBeInTheDocument();
    await user.keyboard("{ArrowLeft}");
    expect(manualTab).toHaveFocus();
    expect(manualTab).toHaveAttribute("aria-selected", "true");
  });
});
