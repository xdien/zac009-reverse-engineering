import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useEffect, useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { ApplyFlow } from "../components/ApplyFlow";
import { RestoreFlow } from "../components/RestoreFlow";
import { StudioDraftProvider, useStudioDrafts } from "../studioDraftStore";
import type { StageContribution } from "../presetStaging";
import {
  makePlanApply,
  makePlanRestore,
  makeWriteClient,
} from "./writeClientFixtures";

const PEQ_STAGE: StageContribution = {
  kind: "peq",
  dirty: true,
  valid: true,
  errors: [],
  changes: { peqBands: [{ band: 0, freqHz: 100 }] },
  summaries: ["r00: frequency 20 → 100 Hz"],
};

function StageSeeder({ contribution }: { contribution: StageContribution }) {
  const { setContribution } = useStudioDrafts();
  useEffect(() => {
    setContribution("H1", contribution.kind, contribution);
  }, [contribution, setContribution]);
  return null;
}

function renderApplyFlow() {
  const mocks = makeWriteClient();
  render(
    <StudioDraftProvider>
      <StageSeeder contribution={PEQ_STAGE} />
      <ApplyFlow
        client={mocks.client}
        onBackupSnapshot={vi.fn()}
        onUseRestoreSnapshot={vi.fn()}
      />
    </StudioDraftProvider>,
  );
  return mocks;
}

let restoreMocks: ReturnType<typeof makeWriteClient> | null = null;

function RestoreHarness() {
  const [snapshotId, setSnapshotId] = useState("snap_restore_1");
  const mocks = restoreMocks!;
  return (
    <StudioDraftProvider>
      <RestoreFlow
        client={mocks.client}
        snapshotOptions={[
          { id: "snap_restore_1", label: "Backup snapshot", origin: "test" },
        ]}
        snapshotId={snapshotId}
        onSnapshotChange={setSnapshotId}
        onBackupSnapshot={vi.fn()}
      />
    </StudioDraftProvider>
  );
}

function renderRestoreFlow() {
  restoreMocks = makeWriteClient();
  render(<RestoreHarness />);
  return restoreMocks;
}

function setVisibility(state: DocumentVisibilityState) {
  Object.defineProperty(document, "visibilityState", {
    configurable: true,
    get: () => state,
  });
}

async function fireVisibility(state: DocumentVisibilityState) {
  setVisibility(state);
  await act(async () => {
    document.dispatchEvent(new Event("visibilitychange"));
  });
}

afterEach(() => {
  setVisibility("visible");
});

describe("P5-02 lifecycle invalidation", () => {
  it("hidden clears a ready apply plan + typed confirmation and invalidates the backend", async () => {
    const user = userEvent.setup();
    const mocks = renderApplyFlow();
    mocks.planApply.mockResolvedValueOnce(makePlanApply());
    await user.click(await screen.findByRole("radio", { name: "H1" }));
    await user.click(
      screen.getByRole("button", { name: /Review plan \(dry run — no writes\)/i }),
    );
    await screen.findByRole("heading", { level: 3, name: "Plan apply_plan_1" });
    const confirm = screen.getByLabelText(/Type plan id to confirm apply/i);
    await user.type(confirm, "apply_plan_1");
    expect(
      screen.getByRole("button", { name: /Apply to simulator/i }),
    ).not.toBeDisabled();

    await fireVisibility("hidden");

    await screen.findByRole("button", {
      name: /Review plan \(dry run — no writes\)/i,
    });
    expect(screen.queryByLabelText(/Type plan id to confirm apply/i)).toBeNull();
    expect(
      screen.queryByRole("button", { name: /Apply to simulator/i }),
    ).toBeNull();
    expect(mocks.client.lifecycleInvalidate).toHaveBeenCalledWith({
      reason: "hidden",
    });
    expect(mocks.executePlan).not.toHaveBeenCalled();
  });

  it("in-flight plan response resolving after hidden is ignored (token guard)", async () => {
    const user = userEvent.setup();
    const mocks = renderApplyFlow();
    let resolvePlan!: (plan: ReturnType<typeof makePlanApply>) => void;
    mocks.planApply.mockImplementationOnce(
      () =>
        new Promise<ReturnType<typeof makePlanApply>>((resolve) => {
          resolvePlan = resolve;
        }),
    );
    await user.click(await screen.findByRole("radio", { name: "H1" }));
    await user.click(
      screen.getByRole("button", { name: /Review plan \(dry run — no writes\)/i }),
    );
    expect(screen.getByRole("status").textContent).toContain("Building");

    await fireVisibility("hidden");
    await act(async () => {
      resolvePlan(makePlanApply());
    });

    expect(
      screen.queryByRole("heading", { level: 3, name: "Plan apply_plan_1" }),
    ).toBeNull();
    expect(screen.queryByLabelText(/Type plan id to confirm apply/i)).toBeNull();
    expect(mocks.executePlan).not.toHaveBeenCalled();
  });

  it("pagehide clears a restore confirmation and invalidates the backend", async () => {
    const user = userEvent.setup();
    const mocks = renderRestoreFlow();
    mocks.planRestore.mockResolvedValueOnce(makePlanRestore());
    await user.click(
      screen.getByRole("button", {
        name: /Prepare restore \(dry run — no writes\)/i,
      }),
    );
    await screen.findByRole("heading", { level: 3, name: "Plan restore_plan_1" });
    await user.type(
      screen.getByLabelText(/Type restore plan id to confirm restore/i),
      "restore_plan_1",
    );
    expect(
      screen.getByRole("button", { name: /Execute restore on simulator/i }),
    ).not.toBeDisabled();

    await act(async () => {
      window.dispatchEvent(new Event("pagehide"));
    });

    expect(
      screen.queryByLabelText(/Type restore plan id to confirm restore/i),
    ).toBeNull();
    expect(mocks.client.lifecycleInvalidate).toHaveBeenCalledWith({
      reason: "hidden",
    });
    expect(mocks.executeRestore).not.toHaveBeenCalled();
  });

  it("blur while visible does not clear the confirmation (only hidden/pagehide do)", async () => {
    const user = userEvent.setup();
    const mocks = renderApplyFlow();
    mocks.planApply.mockResolvedValueOnce(makePlanApply());
    await user.click(await screen.findByRole("radio", { name: "H1" }));
    await user.click(
      screen.getByRole("button", { name: /Review plan \(dry run — no writes\)/i }),
    );
    await screen.findByRole("heading", { level: 3, name: "Plan apply_plan_1" });
    await user.type(
      screen.getByLabelText(/Type plan id to confirm apply/i),
      "apply_plan_1",
    );

    setVisibility("visible");
    await act(async () => {
      window.dispatchEvent(new Event("blur"));
      window.dispatchEvent(new Event("focus"));
    });

    expect(
      screen.getByRole("button", { name: /Apply to simulator/i }),
    ).not.toBeDisabled();
    expect(mocks.client.lifecycleInvalidate).not.toHaveBeenCalled();
  });

  it("in-flight execute response after hidden cannot paint a result or clear drafts", async () => {
    const user = userEvent.setup();
    const mocks = renderApplyFlow();
    const { makeExecutePlan } = await import("./writeClientFixtures");
    mocks.planApply.mockResolvedValueOnce(makePlanApply());
    let resolveExecute!: (value: ReturnType<typeof makeExecutePlan>) => void;
    mocks.executePlan.mockImplementationOnce(
      () =>
        new Promise<ReturnType<typeof makeExecutePlan>>((resolve) => {
          resolveExecute = resolve;
        }),
    );
    await user.click(await screen.findByRole("radio", { name: "H1" }));
    await user.click(
      screen.getByRole("button", { name: /Review plan \(dry run — no writes\)/i }),
    );
    await screen.findByRole("heading", { level: 3, name: "Plan apply_plan_1" });
    await user.type(
      screen.getByLabelText(/Type plan id to confirm apply/i),
      "apply_plan_1",
    );
    await user.click(
      screen.getByRole("button", { name: /Apply to simulator/i }),
    );
    expect(mocks.executePlan).toHaveBeenCalledTimes(1);

    await fireVisibility("hidden");
    await act(async () => {
      resolveExecute(makeExecutePlan());
    });

    // Stale execute response is token-guarded: no result panel, no replay.
    expect(screen.queryByText(/Applying to in-memory simulator/i)).toBeNull();
    expect(
      screen.getByRole("button", { name: /Review plan \(dry run — no writes\)/i }),
    ).toBeInTheDocument();
  });
});
