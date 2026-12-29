import { act, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import connectionGolden from "../../contracts/connection.json";
import { App } from "../App";
import type { StudioBackendClient } from "../api/client";
import type { ConnectionResponse } from "../api/types";

const connectionData = connectionGolden as unknown as ConnectionResponse;

function setVisibility(state: DocumentVisibilityState) {
  Object.defineProperty(document, "visibilityState", {
    configurable: true,
    get: () => state,
  });
}

function appClient(
  lifecycleInvalidate = vi.fn(async () => ({
    ok: true as const,
    simulated: true as const,
    transport: "simulator" as const,
    reason: "hidden" as const,
    lifecycleGeneration: 1,
    invalidatedPending: 0,
    writesPerformed: false as const,
    a1Frames: 0,
    a2Frames: 0,
    verification: {
      persistedVerified: false as const,
      dspAudioEffectVerified: false as const,
      hardwareValidated: false as const,
    },
  })),
  connection = vi.fn(async () => connectionData),
): StudioBackendClient {
  return {
    connection,
    diagnostics: vi.fn(async () => {
      throw new Error("unused");
    }),
    diagnosticsTrace: vi.fn(async () => {
      throw new Error("unused");
    }),
    diagnosticsExport: vi.fn(async () => {
      throw new Error("unused");
    }),
    readChannel: vi.fn(async () => {
      throw new Error("unused");
    }),
    overview: vi.fn(async () => {
      throw new Error("unused");
    }),
    snapshotCapture: vi.fn(async () => {
      throw new Error("unused");
    }),
    presetsList: vi.fn(async () => {
      throw new Error("unused");
    }),
    presetSave: vi.fn(async () => {
      throw new Error("unused");
    }),
    presetGet: vi.fn(async () => {
      throw new Error("unused");
    }),
    presetDelete: vi.fn(async () => {
      throw new Error("unused");
    }),
    presetLoadSnapshot: vi.fn(async () => {
      throw new Error("unused");
    }),
    compare: vi.fn(async () => {
      throw new Error("unused");
    }),
    planApply: vi.fn(async () => {
      throw new Error("unused");
    }),
    executePlan: vi.fn(async () => {
      throw new Error("unused");
    }),
    verifyState: vi.fn(async () => {
      throw new Error("unused");
    }),
    planRestore: vi.fn(async () => {
      throw new Error("unused");
    }),
    executeRestore: vi.fn(async () => {
      throw new Error("unused");
    }),
    lifecycleInvalidate,
    measurementImportCsv: vi.fn(async () => {
      throw new Error("unused");
    }),
    measurementImportWav: vi.fn(async () => {
      throw new Error("unused");
    }),
    measurementList: vi.fn(async () => {
      throw new Error("unused");
    }),
    measurementPreview: vi.fn(async () => {
      throw new Error("unused");
    }),
    measurementDelete: vi.fn(async () => {
      throw new Error("unused");
    }),
    autoEqPropose: vi.fn(async () => {
      throw new Error("unused");
    }),
    autoTaManual: vi.fn(async () => {
      throw new Error("unused");
    }),
    autoTaAcoustic: vi.fn(async () => {
      throw new Error("unused");
    }),
  } as unknown as StudioBackendClient;
}

beforeEach(() => {
  window.localStorage.clear();
  setVisibility("visible");
});

describe("P5-02 app lifecycle", () => {
  it("hidden invalidates the backend and shows a notice; resume reloads connection without replaying", async () => {
    const lifecycleInvalidate = vi.fn(async () => ({
      ok: true as const,
      simulated: true as const,
      transport: "simulator" as const,
      reason: "hidden" as const,
      lifecycleGeneration: 1,
      invalidatedPending: 0,
      writesPerformed: false as const,
      a1Frames: 0,
      a2Frames: 0,
      verification: {
        persistedVerified: false as const,
        dspAudioEffectVerified: false as const,
        hardwareValidated: false as const,
      },
    }));
    const connection = vi.fn(async () => connectionData);
    render(<App client={appClient(lifecycleInvalidate, connection)} />);
    await screen.findByText(/Offline Demo · Simulator/i);
    expect(connection).toHaveBeenCalledTimes(1);

    setVisibility("hidden");
    await act(async () => {
      document.dispatchEvent(new Event("visibilitychange"));
    });
    expect(await screen.findByRole("status")).toHaveTextContent(
      /pending plans invalidated/i,
    );
    expect(lifecycleInvalidate).toHaveBeenCalledWith({ reason: "hidden" });

    setVisibility("visible");
    await act(async () => {
      document.dispatchEvent(new Event("visibilitychange"));
    });
    await waitFor(() => expect(connection).toHaveBeenCalledTimes(2));
  });

  it("disconnect (backend invalidation rejects) still clears locally and never throws", async () => {
    const lifecycleInvalidate = vi.fn(async () => {
      throw new Error("backend unreachable");
    });
    const connection = vi.fn(async () => connectionData);
    render(<App client={appClient(lifecycleInvalidate, connection)} />);
    await screen.findByText(/Offline Demo · Simulator/i);

    setVisibility("hidden");
    await act(async () => {
      document.dispatchEvent(new Event("visibilitychange"));
    });
    expect(await screen.findByRole("status")).toHaveTextContent(
      /pending plans invalidated/i,
    );

    setVisibility("visible");
    await act(async () => {
      window.dispatchEvent(new Event("focus"));
    });
    await waitFor(() => expect(connection).toHaveBeenCalledTimes(2));
  });
});
