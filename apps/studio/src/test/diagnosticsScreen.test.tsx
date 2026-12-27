import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { DiagnosticsScreen } from "../components/DiagnosticsScreen";
import {
  makeDiagnosticsExport,
  makeDiagnosticsTrace,
  makeWriteClient,
  structuredError,
} from "./writeClientFixtures";

function renderDiagnostics(mocks: ReturnType<typeof makeWriteClient>) {
  return render(<DiagnosticsScreen client={mocks.client} />);
}

describe("Diagnostics raw trace and operation history (M4)", () => {
  it("renders bounded raw simulator log entries and operation history fields", async () => {
    const mocks = makeWriteClient();
    renderDiagnostics(mocks);

    expect(await screen.findByText("Trace counts")).toBeInTheDocument();
    expect(mocks.diagnosticsTrace).toHaveBeenCalledTimes(1);

    const rawRegion = screen.getByRole("region", {
      name: /raw simulator log entries/i,
    });
    expect(
      within(rawRegion).getByText(
        /Bounded raw simulator protocol log \(16 entries shown\)/,
      ),
    ).toBeInTheDocument();
    // Seq 2: request frame with decoded fields and hex.
    expect(within(rawRegion).getAllByText("request").length).toBeGreaterThanOrEqual(1);
    expect(within(rawRegion).getAllByText("162 (0xA2)").length).toBeGreaterThanOrEqual(1);
    expect(within(rawRegion).getAllByText("1 / 0 / 9").length).toBeGreaterThanOrEqual(1);
    expect(within(rawRegion).getAllByText("4 / 0").length).toBeGreaterThanOrEqual(1);
    expect(within(rawRegion).getAllByText("0000").length).toBeGreaterThanOrEqual(1);
    expect(
      within(rawRegion).getAllByText(
        "777777eea2010009040000000000aeaa",
      ).length,
    ).toBeGreaterThanOrEqual(1);
    expect(within(rawRegion).getAllByText("16").length).toBeGreaterThanOrEqual(1);

    const historyRegion = screen.getByRole("region", {
      name: /simulator operation history/i,
    });
    expect(
      within(historyRegion).getByText("read_channel"),
    ).toBeInTheDocument();
    expect(
      within(historyRegion).getByText("read H1 block 0"),
    ).toBeInTheDocument();
    expect(
      within(historyRegion).getByText("0 / 1"),
    ).toBeInTheDocument();
    expect(
      within(historyRegion).getAllByText(
        /attempted 0 · performed false/,
      ).length,
    ).toBeGreaterThanOrEqual(1);
    expect(
      within(historyRegion).getByText(
        /ack — · readback true \(matches true\)/,
      ),
    ).toBeInTheDocument();

    expect(
      screen.getByText(/simulated: true · readOnly: true · hardwareAccess: false/),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/persistedVerified: false · dspEffectVerified: false/),
    ).toBeInTheDocument();
    expect(
      screen.getAllByText(/Raw frames are simulator-only/i).length,
    ).toBeGreaterThanOrEqual(1);
  });

  it("shows counts, limits and truncation indicators and refreshes read-only", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    mocks.diagnosticsTrace
      .mockResolvedValueOnce(
        makeDiagnosticsTrace({
          logLimit: 200,
          logTotal: 500,
          logTruncated: true,
          historyLimit: 200,
          historyTotal: 450,
          historyTruncated: true,
          a1FramesTotal: 3,
          a2FramesTotal: 17,
        }),
      )
      .mockResolvedValueOnce(makeDiagnosticsTrace());
    renderDiagnostics(mocks);

    expect(
      await screen.findByText("Bounded — older entries omitted"),
    ).toBeInTheDocument();
    expect(
      screen.getByText(
        /showing 16 of 500 · limit 200 · truncated: true/,
      ),
    ).toBeInTheDocument();
    expect(
      screen.getByText(
        /showing 2 of 450 · limit 200 · truncated: true/,
      ),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/A1 write requests: 3 · A2 read requests: 17/),
    ).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: /Refresh trace \(read-only\)/i }),
    );
    await waitFor(() =>
      expect(mocks.diagnosticsTrace).toHaveBeenCalledTimes(2),
    );
    expect(
      await screen.findByText("Complete within limits"),
    ).toBeInTheDocument();
  });

  it("shows empty trace/history states and trace error with retry", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    mocks.diagnosticsTrace
      .mockRejectedValueOnce(
        structuredError("trace_failed", "Trace log could not be read."),
      )
      .mockResolvedValueOnce(
        makeDiagnosticsTrace({
          rawLog: [],
          operationHistory: [],
          logTotal: 0,
          historyTotal: 0,
        }),
      );
    renderDiagnostics(mocks);

    expect(
      await screen.findByText("Diagnostics trace unavailable"),
    ).toBeInTheDocument();
    expect(screen.getByText("trace_failed")).toBeInTheDocument();
    await user.click(
      screen.getByRole("button", { name: /Retry trace \(read-only\)/i }),
    );
    expect(
      await screen.findByText(
        "No raw simulator log entries recorded yet.",
      ),
    ).toBeInTheDocument();
    expect(
      screen.getByText("No operation history entries recorded yet."),
    ).toBeInTheDocument();
    expect(mocks.diagnosticsTrace).toHaveBeenCalledTimes(2);
  });
});

describe("Diagnostics sanitized export (M4)", () => {
  it("shows MIME/filename/SHA-256/byte length and sanitized preview after generation", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    const exported = makeDiagnosticsExport();
    mocks.diagnosticsExport.mockResolvedValueOnce(exported);

    renderDiagnostics(mocks);
    await screen.findByText("Trace counts");

    expect(mocks.diagnosticsExport).not.toHaveBeenCalled();
    await user.click(
      screen.getByRole("button", {
        name: /Generate sanitized export \(in-memory\)/i,
      }),
    );

    expect(mocks.diagnosticsExport).toHaveBeenCalledTimes(1);
    expect(await screen.findByText("application/json")).toBeInTheDocument();
    expect(screen.getByText("zac-studio-diagnostics.json")).toBeInTheDocument();
    expect(
      screen.getByText(`${exported.contentBytes} bytes`),
    ).toBeInTheDocument();
    expect(screen.getByText(exported.contentSha256)).toBeInTheDocument();
    expect(screen.getByText("zac-studio-diagnostics-export/1")).toBeInTheDocument();
    expect(
      screen.getByLabelText("Sanitized diagnostic bundle preview"),
    ).toHaveTextContent('"schema": "zac-studio-diagnostics-export/1"');
    expect(
      screen.getByText(/no file is written by the app/i),
    ).toBeInTheDocument();
  });

  it("copies the sanitized JSON to the clipboard and reports status", async () => {
    const user = userEvent.setup();
    const writeText = vi.fn().mockResolvedValue(undefined);
    const originalClipboard = navigator.clipboard;
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText },
    });
    try {
      const mocks = makeWriteClient();
      const exported = makeDiagnosticsExport();
      renderDiagnostics(mocks);
      await screen.findByText("Trace counts");
      await user.click(
        screen.getByRole("button", {
          name: /Generate sanitized export \(in-memory\)/i,
        }),
      );
      await user.click(
        await screen.findByRole("button", { name: /Copy sanitized JSON/i }),
      );
      expect(writeText).toHaveBeenCalledWith(exported.content);
      expect(
        await screen.findByText(
          new RegExp(
            `Copied ${exported.contentBytes} bytes of sanitized diagnostics JSON`,
          ),
        ),
      ).toBeInTheDocument();
    } finally {
      Object.defineProperty(navigator, "clipboard", {
        configurable: true,
        value: originalClipboard,
      });
    }
  });

  it("falls back safely when clipboard is unavailable and reports copy failure", async () => {
    const user = userEvent.setup();
    const originalClipboard = navigator.clipboard;
    const originalExecCommand = document.execCommand;
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: {
        writeText: vi.fn().mockRejectedValue(new Error("denied")),
      },
    });
    document.execCommand = vi.fn().mockReturnValue(true);
    try {
      const mocks = makeWriteClient();
      renderDiagnostics(mocks);
      await screen.findByText("Trace counts");
      await user.click(
        screen.getByRole("button", {
          name: /Generate sanitized export \(in-memory\)/i,
        }),
      );
      await user.click(
        await screen.findByRole("button", { name: /Copy sanitized JSON/i }),
      );
      expect(document.execCommand).toHaveBeenCalledWith("copy");
      expect(
        await screen.findByText(/Copied \d+ bytes of sanitized diagnostics JSON/),
      ).toBeInTheDocument();
    } finally {
      Object.defineProperty(navigator, "clipboard", {
        configurable: true,
        value: originalClipboard,
      });
      document.execCommand = originalExecCommand;
    }

    cleanup();

    // Now simulate both clipboard API and legacy fallback failing.
    // userEvent.setup() installs its own clipboard stub, so set up the user
    // first and then force the unavailable-clipboard condition.
    const user2 = userEvent.setup();
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: undefined,
    });
    const execSpy = vi.fn().mockReturnValue(false);
    document.execCommand = execSpy;
    try {
      const mocks = makeWriteClient();
      renderDiagnostics(mocks);
      await screen.findByText("Trace counts");
      await user2.click(
        screen.getByRole("button", {
          name: /Generate sanitized export \(in-memory\)/i,
        }),
      );
      await user2.click(
        await screen.findByRole("button", { name: /Copy sanitized JSON/i }),
      );
      expect(execSpy).toHaveBeenCalledWith("copy");
      expect(
        await screen.findByText(
          /Clipboard unavailable — select the bundle preview and copy it manually/i,
        ),
      ).toBeInTheDocument();
    } finally {
      Object.defineProperty(navigator, "clipboard", {
        configurable: true,
        value: originalClipboard,
      });
      document.execCommand = originalExecCommand;
    }
  });

  it("downloads the sanitized JSON via a Blob browser download without filesystem plugins", async () => {
    const user = userEvent.setup();
    const originalCreate = URL.createObjectURL;
    const originalRevoke = URL.revokeObjectURL;
    const createObjectURL = vi.fn((_blob: Blob) => "blob:mock-diagnostics");
    const revokeObjectURL = vi.fn();
    Object.defineProperty(URL, "createObjectURL", {
      configurable: true,
      value: createObjectURL,
    });
    Object.defineProperty(URL, "revokeObjectURL", {
      configurable: true,
      value: revokeObjectURL,
    });
    let clickedAnchor: { download: string; href: string } | null = null;
    const clickSpy = vi
      .spyOn(HTMLAnchorElement.prototype, "click")
      .mockImplementation(function mockAnchorClick(this: HTMLAnchorElement) {
        clickedAnchor = { download: this.download, href: this.href };
      });
    try {
      const mocks = makeWriteClient();
      const exported = makeDiagnosticsExport();
      renderDiagnostics(mocks);
      await screen.findByText("Trace counts");
      await user.click(
        screen.getByRole("button", {
          name: /Generate sanitized export \(in-memory\)/i,
        }),
      );
      await user.click(
        await screen.findByRole("button", {
          name: /Download sanitized JSON \(zac-studio-diagnostics\.json\)/i,
        }),
      );
      expect(createObjectURL).toHaveBeenCalledTimes(1);
      const blob = createObjectURL.mock.calls[0][0];
      expect(blob).toBeInstanceOf(Blob);
      expect(blob.type).toBe("application/json");
      expect(clickSpy).toHaveBeenCalledTimes(1);
      expect(clickedAnchor).toEqual({
        download: "zac-studio-diagnostics.json",
        href: "blob:mock-diagnostics",
      });
      expect(revokeObjectURL).toHaveBeenCalledWith("blob:mock-diagnostics");
      expect(
        await screen.findByText(
          `Download prepared: zac-studio-diagnostics.json (${exported.contentBytes} bytes).`,
        ),
      ).toBeInTheDocument();
    } finally {
      clickSpy.mockRestore();
      Object.defineProperty(URL, "createObjectURL", {
        configurable: true,
        value: originalCreate,
      });
      Object.defineProperty(URL, "revokeObjectURL", {
        configurable: true,
        value: originalRevoke,
      });
    }
  });

  it("shows export errors safely with retry, never writes state and handles empty content", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    mocks.diagnosticsExport
      .mockRejectedValueOnce(
        structuredError("export_failed", "Export bundle could not be built."),
      )
      .mockResolvedValueOnce(makeDiagnosticsExport({ content: "", contentBytes: 0 }));
    renderDiagnostics(mocks);
    await screen.findByText("Trace counts");

    await user.click(
      screen.getByRole("button", {
        name: /Generate sanitized export \(in-memory\)/i,
      }),
    );
    expect(
      await screen.findByText("Sanitized diagnostics export failed"),
    ).toBeInTheDocument();
    expect(screen.getByText("export_failed")).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: /Retry sanitized export/i }),
    );
    expect(
      await screen.findByText("Export bundle content is empty."),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: /Copy sanitized JSON/i }),
    ).toBeDisabled();
    expect(
      screen.getByRole("button", { name: /Download sanitized JSON/i }),
    ).toBeDisabled();
    expect(mocks.diagnosticsExport).toHaveBeenCalledTimes(2);
  });
});
