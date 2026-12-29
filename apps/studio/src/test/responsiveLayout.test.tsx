import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import overviewGolden from "../../contracts/overview.json";
import { OverviewScreen } from "../components/OverviewScreen";
import { SectionJump } from "../components/SectionJump";
import type { OverviewResponse } from "../api/types";

const overviewData = overviewGolden as unknown as OverviewResponse;

function setInnerWidth(width: number) {
  Object.defineProperty(window, "innerWidth", {
    configurable: true,
    writable: true,
    value: width,
  });
}

afterEach(() => {
  setInnerWidth(1024);
});

describe("P5-02 narrow layouts and disclosure", () => {
  it("Overview channel detail starts collapsed at 390px with aria-expanded, and toggles by keyboard", async () => {
    const user = userEvent.setup();
    setInnerWidth(390);
    const client = {
      overview: vi.fn(async () => overviewData),
    } as unknown as import("../api/client").StudioClient;
    render(<OverviewScreen client={client} />);

    const toggle = await screen.findByRole("button", {
      name: /Show H1 detail/i,
    });
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    const bodyId = toggle.getAttribute("aria-controls");
    expect(bodyId).toBeTruthy();
    const body = document.getElementById(bodyId!);
    expect(body).not.toBeNull();
    expect(body).toHaveAttribute("hidden");

    toggle.focus();
    await user.keyboard("{Enter}");

    expect(
      screen.getByRole("button", { name: /Hide H1 detail/i }),
    ).toHaveAttribute("aria-expanded", "true");
    expect(document.getElementById(bodyId!)).not.toHaveAttribute("hidden");
  });

  it("Overview channel detail starts expanded at desktop width", async () => {
    setInnerWidth(1280);
    const client = {
      overview: vi.fn(async () => overviewData),
    } as unknown as import("../api/client").StudioClient;
    render(<OverviewScreen client={client} />);

    const toggle = await screen.findByRole("button", {
      name: /Hide H1 detail/i,
    });
    expect(toggle).toHaveAttribute("aria-expanded", "true");
  });

  it("section jump renders labelled anchor links to existing sections", () => {
    render(
      <SectionJump
        links={[
          { href: "#preset-library", label: "Library" },
          { href: "#staged-apply", label: "Apply" },
        ]}
      />,
    );
    const nav = screen.getByRole("navigation", { name: /jump to section/i });
    expect(screen.getByRole("link", { name: "Library" })).toHaveAttribute(
      "href",
      "#preset-library",
    );
    expect(screen.getByRole("link", { name: "Apply" })).toHaveAttribute(
      "href",
      "#staged-apply",
    );
    expect(nav).toBeInTheDocument();
  });

  it("styles.css carries safe-area, dvh, 44px touch rows, sticky column and reduced-motion rules", () => {
    const css = readFileSync(
      resolve(__dirname, "../styles.css"),
      "utf8",
    );
    expect(css).toContain("env(safe-area-inset-left");
    expect(css).toContain("env(safe-area-inset-right");
    expect(css).toContain("env(safe-area-inset-top");
    expect(css).toContain("env(safe-area-inset-bottom");
    expect(css).toContain("100dvh");
    expect(css).toContain("min-height: 44px");
    expect(css).toContain(".routing-matrix-table th[scope=\"row\"]");
    expect(css).toContain("position: sticky");
    expect(css).toContain("@media (prefers-reduced-motion: reduce)");
    expect(css).toContain(".table-scroll-hint");
    expect(css).toContain(".section-jump");
  });

  it("index.html declares viewport-fit=cover", () => {
    const html = readFileSync(resolve(__dirname, "../../index.html"), "utf8");
    expect(html).toContain("viewport-fit=cover");
  });
});
