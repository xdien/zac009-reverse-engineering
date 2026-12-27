import { useEffect, useState } from "react";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import compareGolden from "../../contracts/compare.json";
import presetListGolden from "../../contracts/preset_list.json";
import snapshotGolden from "../../contracts/snapshot.json";
import verifyStateGolden from "../../contracts/verify_state.json";
import { App } from "../App";
import type {
  CompareResponse,
  PlanResponse,
  PresetListResponse,
  SnapshotDto,
  VerifyStateResponse,
} from "../api/types";
import { ApplyFlow } from "../components/ApplyFlow";
import { PresetsScreen } from "../components/PresetsScreen";
import { RestoreFlow } from "../components/RestoreFlow";
import type { StageContribution } from "../presetStaging";
import { StudioDraftProvider, useStudioDrafts } from "../studioDraftStore";
import {
  clone,
  expectNoEmptyConfirmation,
  makeExecutePlan,
  makeExecuteRestore,
  makePlanApply,
  makePlanRestore,
  makePresetLoadedSnapshot,
  makePresetSaved,
  makeWriteClient,
  structuredError,
  type WriteClientMocks,
} from "./writeClientFixtures";

beforeEach(() => {
  window.localStorage.clear();
});

function renderPresets(mocks: WriteClientMocks) {
  return render(
    <StudioDraftProvider>
      <PresetsScreen client={mocks.client} />
    </StudioDraftProvider>,
  );
}

async function waitForListedPreset() {
  await screen.findByRole("heading", { level: 3, name: "Listed Preset" });
}

function StageSeeder({
  channel = "H1",
  contribution,
}: {
  channel?: string;
  contribution: StageContribution;
}) {
  const { setContribution } = useStudioDrafts();
  useEffect(() => {
    setContribution(channel, contribution.kind, contribution);
  }, [channel, contribution, setContribution]);
  return null;
}

const PEQ_STAGE: StageContribution = {
  kind: "peq",
  dirty: true,
  valid: true,
  errors: [],
  changes: { peqBands: [{ band: 0, freqHz: 100 }] },
  summaries: ["r00: frequency 20 → 100 Hz"],
};

function renderApplyFlow(
  mocks: WriteClientMocks,
  onBackupSnapshot = vi.fn(),
  onUseRestoreSnapshot = vi.fn(),
) {
  render(
    <StudioDraftProvider>
      <StageSeeder contribution={PEQ_STAGE} />
      <ApplyFlow
        client={mocks.client}
        onBackupSnapshot={onBackupSnapshot}
        onUseRestoreSnapshot={onUseRestoreSnapshot}
      />
    </StudioDraftProvider>,
  );
  return { onBackupSnapshot, onUseRestoreSnapshot };
}

async function planAndConfirmApply(
  user: ReturnType<typeof userEvent.setup>,
  planId = "apply_plan_1",
) {
  await user.click(await screen.findByRole("radio", { name: "H1" }));
  await user.click(
    screen.getByRole("button", { name: /Review plan \(dry run — no writes\)/i }),
  );
  await screen.findByRole("heading", { level: 3, name: `Plan ${planId}` });
  await user.type(
    screen.getByLabelText(/Type plan id to confirm apply/i),
    planId,
  );
}

function RestoreHarness({
  mocks,
  initialSnapshot = "snap_restore_1",
  onBackupSnapshot = vi.fn(),
}: {
  mocks: WriteClientMocks;
  initialSnapshot?: string;
  onBackupSnapshot?: (snapshotId: string) => void;
}) {
  const [snapshotId, setSnapshotId] = useState(initialSnapshot);
  const options = [
    {
      id: "snap_restore_1",
      label: "Backup snapshot",
      origin: "test backup",
    },
  ];
  return (
    <StudioDraftProvider>
      <RestoreFlow
        client={mocks.client}
        snapshotOptions={options}
        snapshotId={snapshotId}
        onSnapshotChange={setSnapshotId}
        onBackupSnapshot={onBackupSnapshot}
      />
    </StudioDraftProvider>
  );
}

describe("Presets library, save, detail, delete and compare", () => {
  it("lists presets with provenance/digests, shows corrupt-file diagnostics and read-only detail", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    const list = clone(presetListGolden) as unknown as PresetListResponse;
    list.errors = [
      {
        file: "bad_record.json",
        reason: "invalid_json",
        message: "Preset file is not valid JSON and was skipped.",
      },
    ];
    mocks.presetsList.mockResolvedValueOnce(list);

    renderPresets(mocks);
    await waitForListedPreset();

    expect(screen.getByText("Listed Preset")).toBeInTheDocument();
    expect(screen.getAllByText(/v1/).length).toBeGreaterThan(0);
    expect(screen.getAllByText(/series-normalized/).length).toBeGreaterThan(0);
    expect(
      screen.getAllByText(/snap_c7728ebe6b4ad5e26bb073bac29887f92e5084efe2633b85f13abba14dd0533b/)
        .length,
    ).toBeGreaterThan(0);
    expect(
      screen.getAllByText(/52dbd4365b026555e3382c056240376d3aa319c7e46c1aa7c38caa4883570517/)
        .length,
    ).toBeGreaterThan(0);
    expect(
      screen.getAllByText(/muted|unknown \(null\)|mode unknown/i).length,
    ).toBeGreaterThan(0);

    // Corrupt file diagnostics are rendered safely without host paths.
    const corruptPanel = screen.getByRole("note", {
      name: /Corrupt preset file diagnostics/i,
    });
    expect(within(corruptPanel).getByText("bad_record.json")).toBeInTheDocument();
    expect(within(corruptPanel).getByText("invalid_json")).toBeInTheDocument();
    expect(
      within(corruptPanel).getByText(
        /Preset file is not valid JSON and was skipped/,
      ),
    ).toBeInTheDocument();
    expect(document.body.textContent ?? "").not.toContain("/home/");

    // Inspect opens read-only detail with sizes/digests/typed summaries.
    await user.click(
      screen.getByRole("button", { name: /Inspect preset \(read-only\)/i }),
    );
    expect(mocks.presetGet).toHaveBeenCalledWith({
      presetId: "preset-normalized",
    });
    expect(
      await screen.findByRole("heading", {
        level: 2,
        name: /Preset detail: Contract Preset \(v1\)/i,
      }),
    ).toBeInTheDocument();
    expect(screen.getAllByText(/1440 bytes/).length).toBeGreaterThan(0);
    expect(screen.getAllByText(/2960 bytes/).length).toBeGreaterThan(0);
    expect(screen.getByText(/Typed channel summaries \(10\)/)).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: /apply to simulator/i }),
    ).toBeNull();
    expect(mocks.planApply).not.toHaveBeenCalled();
    expect(mocks.executePlan).not.toHaveBeenCalled();
    expect(mocks.planRestore).not.toHaveBeenCalled();
    expect(mocks.executeRestore).not.toHaveBeenCalled();
  });

  it("rejects empty names client-side, saves trimmed name with optional captured snapshot, and shows structured errors", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    renderPresets(mocks);
    await waitForListedPreset();

    const saveButton = screen.getByRole("button", {
      name: /Save simulator snapshot as local preset/i,
    });
    await user.click(saveButton);
    expect(
      screen.getByText("Preset name is required (non-empty after trimming)."),
    ).toBeInTheDocument();
    expect(mocks.presetSave).not.toHaveBeenCalled();

    // Optional snapshot capture first.
    await user.click(
      screen.getByRole("button", {
        name: /Capture current simulator snapshot \(read-only\)/i,
      }),
    );
    expect(mocks.snapshotCapture).toHaveBeenCalledTimes(1);
    expect(
      await screen.findByLabelText("Captured snapshot summary"),
    ).toHaveTextContent("snap_c7728ebe6b4ad5e26bb073bac29887f92e5084efe2633b85f13abba14dd0533b");
    expect(screen.getAllByText(/1440 bytes/).length).toBeGreaterThan(0);

    mocks.presetSave.mockResolvedValueOnce(
      makePresetSaved({
        presetId: "preset_new_1",
        seriesId: "series_studio",
        version: 2,
        name: "Studio A",
        sourceSnapshotId:
          (snapshotGolden as unknown as SnapshotDto).snapshotId,
      }),
    );
    await user.type(screen.getByLabelText(/Preset name \(required\)/i), "  Studio A  ");
    await user.type(screen.getByLabelText(/Description \(optional\)/i), "  Live room  ");
    await user.click(screen.getByRole("checkbox"));
    await user.click(saveButton);

    expect(mocks.presetSave).toHaveBeenCalledWith({
      name: "Studio A",
      description: "Live room",
      snapshotId:
        (snapshotGolden as unknown as SnapshotDto).snapshotId,
    });
    const savedPanel = await screen.findByRole("status", {
      name: "Preset saved",
    });
    expect(savedPanel).toHaveTextContent("version 2");
    expect(savedPanel).toHaveTextContent("preset_new_1");
    expect(savedPanel).toHaveTextContent("series_studio");
    expect(savedPanel).toHaveTextContent(/Local library only/);
    await waitFor(() => expect(mocks.presetsList).toHaveBeenCalledTimes(2));

    // Structured backend save error.
    mocks.presetSave.mockRejectedValueOnce(
      structuredError(
        "invalid_preset_metadata",
        "Preset name exceeds the maximum length.",
      ),
    );
    await user.type(screen.getByLabelText(/Preset name \(required\)/i), "Too long");
    await user.click(saveButton);
    expect(
      await screen.findByText("Preset save failed"),
    ).toBeInTheDocument();
    expect(
      screen.getByText("Preset name exceeds the maximum length."),
    ).toBeInTheDocument();
    expect(screen.getByText("invalid_preset_metadata")).toBeInTheDocument();
  });

  it("deletes a local preset only after explicit inline confirmation and surfaces delete errors", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    renderPresets(mocks);
    await waitForListedPreset();

    const card = screen.getByRole("article", {
      name: "Preset Listed Preset version 1",
    });
    await user.click(
      within(card).getByRole("button", { name: "Delete preset" }),
    );
    expect(mocks.presetDelete).not.toHaveBeenCalled();
    expect(
      within(card).getByText(/Delete local preset “Listed Preset” v1\?/),
    ).toBeInTheDocument();
    await user.click(within(card).getByRole("button", { name: "Cancel" }));
    expect(mocks.presetDelete).not.toHaveBeenCalled();
    expect(
      within(card).queryByRole("button", { name: "Confirm delete" }),
    ).toBeNull();

    // Error path: confirm triggers the call once and shows structured error.
    mocks.presetDelete.mockRejectedValueOnce(
      structuredError(
        "preset_not_found",
        "Preset preset-normalized was not found in the local library.",
      ),
    );
    await user.click(
      within(card).getByRole("button", { name: "Delete preset" }),
    );
    await user.click(
      within(card).getByRole("button", { name: "Confirm delete" }),
    );
    expect(mocks.presetDelete).toHaveBeenCalledTimes(1);
    expect(mocks.presetDelete).toHaveBeenCalledWith({
      presetId: "preset-normalized",
    });
    expect(await screen.findByText("Preset delete failed")).toBeInTheDocument();
    expect(screen.getByText("preset_not_found")).toBeInTheDocument();

    // Success path refreshes the list and reports the deleted id.
    await user.click(
      within(card).getByRole("button", { name: "Delete preset" }),
    );
    await user.click(
      within(card).getByRole("button", { name: "Confirm delete" }),
    );
    await waitFor(() => expect(mocks.presetDelete).toHaveBeenCalledTimes(2));
    expect(
      await screen.findByText("Deleted local preset preset-normalized."),
    ).toBeInTheDocument();
    await waitFor(() => expect(mocks.presetsList).toHaveBeenCalledTimes(2));
  });

  it("compares current state to a preset read-only and renders metadata warnings and decoded diffs", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    const result = clone(compareGolden) as unknown as CompareResponse;
    result.metadataWarnings = [
      "Device/preset mode is unknown (mode: null) for both references; mode equality cannot be assessed.",
      "Device identity metadata differs between base and target references.",
    ];
    result.bank03Equal = false;
    result.globalsEqual = false;
    result.unchangedRecords = 369;
    result.changedRecords = 1;
    result.channels[0] = {
      ...result.channels[0]!,
      unchangedRecordCount: 36,
      changedRecordCount: 1,
      changedRecords: [
        {
          record: 17,
          kind: "peq",
          baseRawHex: "e803580270000000",
          targetRawHex: "e803510270000000",
          byteDiffs: [
            {
              recordOffset: 2,
              blockOffset: 138,
              base: 0x58,
              target: 0x51,
            },
          ],
          decodedDiff: [
            {
              field: "eq.gain.raw",
              evidenceClass: "INFERRED",
              base: "600",
              target: "593",
            },
          ],
        },
      ],
    };
    mocks.compare.mockResolvedValueOnce(result);

    renderPresets(mocks);
    await waitForListedPreset();

    const targetSelect = screen.getByLabelText("Compare target");
    await user.selectOptions(targetSelect, "preset:preset-normalized");
    await user.click(
      screen.getByRole("button", { name: /Compare base vs target \(read-only\)/i }),
    );
    expect(mocks.compare).toHaveBeenCalledWith({
      base: { current: true },
      target: { presetId: "preset-normalized" },
    });

    const compareResult = await screen.findByLabelText(
      "Read-only compare result",
    );
    expect(compareResult).toHaveTextContent("Base reference");
    expect(compareResult).toHaveTextContent("Target reference");
    expect(compareResult).toHaveTextContent(/export mode metadata is capture metadata/);
    expect(compareResult).toHaveTextContent(/default-export-01/);
    expect(compareResult).toHaveTextContent(
      "Device identity metadata differs between base and target references.",
    );
    expect(compareResult).toHaveTextContent(/Read-only compare — zero writes/);
    expect(compareResult).toHaveTextContent("369");
    expect(compareResult).toHaveTextContent("e803580270000000");
    expect(compareResult).toHaveTextContent("e803510270000000");
    expect(compareResult).toHaveTextContent("byte 2 (block offset 138): base 0x58 → target 0x51");
    expect(compareResult).toHaveTextContent("eq.gain.raw");
    expect(compareResult).toHaveTextContent("INFERRED");
    expect(compareResult).toHaveTextContent("600 → 593");
    expect(compareResult).toHaveTextContent(/Unknown\/opaque records/);
    expect(mocks.planApply).not.toHaveBeenCalled();
    expect(mocks.executePlan).not.toHaveBeenCalled();
    expect(mocks.planRestore).not.toHaveBeenCalled();
    expect(mocks.executeRestore).not.toHaveBeenCalled();

    // Structured compare error.
    mocks.compare.mockRejectedValueOnce(
      structuredError(
        "preset_corrupted",
        "Preset preset-normalized snapshot data is corrupted.",
      ),
    );
    await user.click(
      screen.getByRole("button", { name: /Compare base vs target \(read-only\)/i }),
    );
    expect(await screen.findByText("Compare failed")).toBeInTheDocument();
    expect(screen.getByText("preset_corrupted")).toBeInTheDocument();
  });

  it("shows empty and retryable list states and exposes preset snapshots for restore", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    const emptyList = clone(presetListGolden) as unknown as PresetListResponse;
    emptyList.presets = [];
    emptyList.errors = [];
    mocks.presetsList
      .mockRejectedValueOnce(
        structuredError(
          "preset_store_error",
          "Preset storage root could not be read.",
        ),
      )
      .mockResolvedValueOnce(emptyList)
      .mockResolvedValueOnce(clone(presetListGolden) as unknown as PresetListResponse);

    renderPresets(mocks);
    expect(await screen.findByText("Preset library unavailable")).toBeInTheDocument();
    expect(screen.getByText("preset_store_error")).toBeInTheDocument();
    await user.click(
      screen.getByRole("button", { name: /Retry preset library list/i }),
    );
    expect(
      await screen.findByText(/No local presets saved yet/),
    ).toBeInTheDocument();
    expect(mocks.presetsList).toHaveBeenCalledTimes(2);

    // Refresh brings a prior-session preset whose source snapshot must be
    // loaded explicitly (zero writes) before it can be selected for restore.
    await user.click(
      screen.getByRole("button", { name: /Refresh preset library/i }),
    );
    await waitForListedPreset();
    const restoreSelect = screen.getByLabelText(
      /Restore target snapshot \(in-memory registry\)/i,
    );
    const unavailableOption = within(restoreSelect).getByRole("option", {
      name: /Preset "Listed Preset" v1 source snapshot \(not loaded this session\).*unavailable until loaded/i,
    });
    expect(unavailableOption).toBeDisabled();
    expect(mocks.planRestore).not.toHaveBeenCalled();

    await user.click(
      screen.getByRole("button", {
        name: /Load source snapshot for restore \(zero writes\)/i,
      }),
    );
    expect(mocks.presetLoadSnapshot).toHaveBeenCalledWith({
      presetId: "preset-normalized",
    });
    expect(
      await screen.findByRole("heading", {
        level: 4,
        name: /Snapshot loaded for restore \(not applied\)/i,
      }),
    ).toBeInTheDocument();
    expect(screen.getByText(/The preset is /)).toBeInTheDocument();
    expect(mocks.planRestore).not.toHaveBeenCalled();
    expect(mocks.executeRestore).not.toHaveBeenCalled();

    await user.selectOptions(
      restoreSelect,
      "snap_c7728ebe6b4ad5e26bb073bac29887f92e5084efe2633b85f13abba14dd0533b",
    );
    expect(mocks.planRestore).not.toHaveBeenCalled();
    await user.click(
      screen.getByRole("button", {
        name: /Prepare restore \(dry run — no writes\)/i,
      }),
    );
    expect(mocks.planRestore).toHaveBeenCalledWith({
      snapshotId:
        "snap_c7728ebe6b4ad5e26bb073bac29887f92e5084efe2633b85f13abba14dd0533b",
    });
    expect(await screen.findByText("Plan restore_plan_1")).toBeInTheDocument();
  });
});

describe("Staged drafts and explicit apply flow", () => {
  it("stages PEQ edits from the editor, plans only changed fields, gates execution on exact plan id, shows truthful result and verifies", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    await openPresetsInAppWithStagedPeq(user, mocks, "100");

    // Staged summary appears grouped on H1.
    expect(
      await screen.findByRole("radio", { name: "H1" }),
    ).toBeEnabled();
    expect(screen.getByText(/PEQ: r00: frequency 20 → 100 Hz/)).toBeInTheDocument();

    await user.click(screen.getByRole("radio", { name: "H1" }));
    await user.click(
      screen.getByRole("button", { name: /Review plan \(dry run — no writes\)/i }),
    );
    expect(mocks.planApply).toHaveBeenCalledWith({
      channel: "H1",
      changes: { peqBands: [{ band: 0, freqHz: 100 }] },
    });
    await screen.findByRole("heading", { level: 3, name: "Plan apply_plan_1" });

    // Plan review renders exact diffs, evidence/risk and zero-write reminder.
    expect(screen.getByText(/Dry-run plan — zero writes/)).toBeInTheDocument();
    expect(screen.getByText("e803580270000000")).toBeInTheDocument();
    expect(screen.getByText("e803510270000000")).toBeInTheDocument();
    expect(screen.getByText(/byte 2 \(block offset 138\): 0x58 → 0x51/)).toBeInTheDocument();
    expect(screen.getByText(/evidence: INFERRED/)).toBeInTheDocument();
    expect(screen.getByText(/risk: experimental-unverified/)).toBeInTheDocument();
    expect(
      screen.getByText(/Unknown\/padding bytes outside these diffs remain untouched/),
    ).toBeInTheDocument();

    // No execution without exact typed confirmation.
    const executeButton = screen.getByRole("button", {
      name: "Apply to simulator (ephemeral)",
    });
    expect(executeButton).toBeDisabled();
    expect(mocks.executePlan).not.toHaveBeenCalled();
    const confirmInput = screen.getByLabelText(/Type plan id to confirm apply/i);
    expect(confirmInput).toHaveValue("");
    await user.type(confirmInput, "apply_plan");
    expect(executeButton).toBeDisabled();
    expect(
      screen.getByText(/Confirmation does not match the plan id/),
    ).toBeInTheDocument();
    expect(mocks.executePlan).not.toHaveBeenCalled();

    await user.clear(confirmInput);
    await user.type(confirmInput, "apply_plan_1");
    expect(executeButton).toBeEnabled();
    mocks.executePlan.mockResolvedValueOnce(
      makeExecutePlan({
        planId: "apply_plan_1",
        backupSnapshotId: "snap_backup_1",
      }),
    );
    await user.click(executeButton);

    expect(mocks.executePlan).toHaveBeenCalledTimes(1);
    expect(mocks.executePlan).toHaveBeenCalledWith({
      planId: "apply_plan_1",
      confirmPlanId: "apply_plan_1",
    });
    expectNoEmptyConfirmation(mocks.executePlan);

    const resultPanel = await screen.findByRole("region", {
      name: /Applied to in-memory simulator/i,
    });
    expect(resultPanel).toHaveAttribute("data-result", "applied");
    expect(resultPanel).toHaveClass("result-panel--ok");
    expect(resultPanel).toHaveTextContent(/result: applied/);
    expect(resultPanel).toHaveTextContent(/writesAttempted/);
    expect(resultPanel).toHaveTextContent(/writesPerformed/);
    expect(resultPanel).toHaveTextContent(/a1Frames: 1/);
    expect(resultPanel).toHaveTextContent(/snap_backup_1/);
    expect(resultPanel).toHaveTextContent(/ACK received/);
    expect(resultPanel).toHaveTextContent(/readback matches/);
    expect(resultPanel).toHaveTextContent(/persistedVerified: false/);
    expect(resultPanel).toHaveTextContent(/dspAudioEffectVerified: false/);
    expect(resultPanel).toHaveTextContent(/hardwareValidated: false/);
    expect(resultPanel).toHaveTextContent(
      /Simulator only — in-memory ephemeral mutation/,
    );
    expect(resultPanel).toHaveTextContent(
      /apply never auto-restores/i,
    );
    // No automatic restore flow call happens from apply.
    expect(mocks.planRestore).not.toHaveBeenCalled();
    expect(mocks.executeRestore).not.toHaveBeenCalled();
    expect(
      screen.getByRole("button", {
        name: /Use backup snapshot for restore \(separate flow\)/i,
      }),
    ).toBeInTheDocument();

    // Verification is a separate read-only readback via planId.
    const verifyPanel = screen.getByRole("region", {
      name: /Fresh readback verification/i,
    });
    await user.click(
      within(verifyPanel).getByRole("button", {
        name: /Verify state \(read-only readback\)/i,
      }),
    );
    expect(mocks.verifyState).toHaveBeenCalledWith({
      planId: "apply_plan_1",
    });
    expect(await within(verifyPanel).findByText("Readback matches target")).toBeInTheDocument();
    expect(verifyPanel).toHaveTextContent(/Read-only verification — zero writes/);
    expect(verifyPanel).toHaveTextContent(/writesAttempted: 0/);
    expect(verifyPanel).toHaveTextContent(/a1Frames: 0/);
    expect(verifyPanel).toHaveTextContent(/stateMutated: false/);
    expect(verifyPanel).toHaveTextContent(/persistedVerified: false/);
    expect(verifyPanel).toHaveTextContent(/dspAudioEffectVerified: false/);
    expect(verifyPanel).toHaveTextContent(/hardwareValidated: false/);

    // Applied channel draft was cleared and a fresh read returns the base value.
    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    await user.click(within(nav).getByRole("button", { name: /PEQ/ }));
    expect(
      await screen.findByLabelText("Frequency (Hz)"),
    ).toHaveValue(20);

    // Fresh Overview/channel state is read when navigating after apply.
    await user.click(within(nav).getByRole("button", { name: /Overview/ }));
    await waitFor(() => expect(mocks.overview).toHaveBeenCalledTimes(1));
  });

  it("keeps invalid drafts visibly invalid per channel and blocks planning them", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    render(<App client={mocks.client} />);
    await screen.findByRole("region", { name: /device identity/i });
    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    await user.click(within(nav).getByRole("button", { name: /PEQ/ }));
    const freqInput = await screen.findByLabelText("Frequency (Hz)");

    // H1 valid staged change.
    await user.clear(freqInput);
    await user.type(freqInput, "100");

    // H2 invalid staged change.
    await user.selectOptions(screen.getByLabelText("Channel"), "H2");
    await screen.findByText(/H2 · block 1/);
    const h2Freq = screen.getByLabelText("Frequency (Hz)");
    await user.clear(h2Freq);
    await user.type(h2Freq, "19");

    await user.click(within(nav).getByRole("button", { name: /Presets/ }));
    await screen.findByRole("heading", { level: 1, name: "Presets" });
    expect(await screen.findByRole("radio", { name: "H1" })).toBeEnabled();
    const h2Radio = screen.getByRole("radio", { name: "H2" });
    expect(h2Radio).toBeDisabled();
    expect(
      screen.getByText(
        "PEQ: r00: Frequency 19 Hz is outside policy range 20..=20000 Hz (not clamped).",
      ),
    ).toBeInTheDocument();
    expect(
      screen.getByText(
        /H2 draft is invalid — this channel cannot be staged or planned\./,
      ),
    ).toBeInTheDocument();

    // Make sure a valid channel can still be planned alone with no H2 leakage.
    const reviewButton = screen.getByRole("button", {
      name: /Review plan \(dry run — no writes\)/i,
    });
    expect(reviewButton).toBeDisabled();
    await user.click(screen.getByRole("radio", { name: "H1" }));
    expect(reviewButton).toBeEnabled();
    await user.click(reviewButton);
    expect(mocks.planApply).toHaveBeenCalledWith({
      channel: "H1",
      changes: { peqBands: [{ band: 0, freqHz: 100 }] },
    });
  });

  it("stages Time Alignment invalid draft as blocked and Crossover valid draft as plan-ready", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    render(<App client={mocks.client} />);
    await screen.findByRole("region", { name: /device identity/i });
    const nav = screen.getByRole("navigation", { name: /studio sections/i });

    await user.click(within(nav).getByRole("button", { name: /Time Alignment/ }));
    const rawInput = await screen.findByLabelText("Draft time raw (u16, r31[4:6])");
    await user.clear(rawInput);
    await user.type(rawInput, "6");

    await user.click(within(nav).getByRole("button", { name: /Crossover/ }));
    const hpf = await screen.findByLabelText("HPF frequency (Hz)");
    await user.clear(hpf);
    await user.type(hpf, "100");

    await user.click(within(nav).getByRole("button", { name: /Presets/ }));
    await screen.findByRole("heading", { level: 1, name: "Presets" });

    // Both kinds are on H1: Time invalid blocks the whole channel.
    expect(await screen.findByRole("radio", { name: "H1" })).toBeDisabled();
    expect(
      screen.getByText(
        /Time alignment: Time raw 6 is transport-valid \(u16\) but outside the H3-tested policy set/,
      ),
    ).toBeInTheDocument();
    expect(screen.getByText(/Crossover: HPF: 20 → 100 Hz/)).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: /Review plan \(dry run — no writes\)/i }),
    ).toBeDisabled();
    expect(mocks.planApply).not.toHaveBeenCalled();
  });

  it("handles stale/already-used execution errors with zero automatic retry and a Re-plan action", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    mocks.executePlan.mockRejectedValueOnce(
      structuredError(
        "stale_plan",
        "Stale plan: live predecessor differs from captured predecessor.",
        { reason: "state_changed" },
      ),
    );
    renderApplyFlow(mocks);
    await planAndConfirmApply(user);
    const executeButton = screen.getByRole("button", {
      name: "Apply to simulator (ephemeral)",
    });
    expect(executeButton).toBeEnabled();
    await user.click(executeButton);

    expect(mocks.executePlan).toHaveBeenCalledTimes(1);
    expect(await screen.findByText("Apply execution rejected")).toBeInTheDocument();
    expect(screen.getByText("stale_plan")).toBeInTheDocument();
    expect(
      screen.getByText(/Simulator state changed after this plan was prepared/),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Apply to simulator (ephemeral)" }),
    ).toBeNull();
    expect(
      screen.queryByLabelText(/Type plan id to confirm apply/i),
    ).toBeNull();
    expect(mocks.executePlan).toHaveBeenCalledTimes(1);

    await user.click(
      screen.getByRole("button", { name: /Re-plan \(discard this plan\)/i }),
    );
    expect(
      screen.queryByRole("heading", { level: 3, name: "Plan apply_plan_1" }),
    ).toBeNull();
    expect(
      screen.queryByLabelText(/Type plan id to confirm apply/i),
    ).toBeNull();
    // Draft remains staged for a fresh explicit dry-run plan.
    expect(screen.getByRole("radio", { name: "H1" })).toBeEnabled();
    expect(mocks.executePlan).toHaveBeenCalledTimes(1);
  });

  it("shows structured confirmation rejection without retry or missing-confirm retry", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    mocks.executePlan.mockRejectedValueOnce(
      structuredError("confirmation_mismatch", "Apply confirmation binding mismatch."),
    );
    renderApplyFlow(mocks);
    await planAndConfirmApply(user);
    await user.click(
      screen.getByRole("button", { name: "Apply to simulator (ephemeral)" }),
    );
    expect(mocks.executePlan).toHaveBeenCalledTimes(1);
    expect(mocks.executePlan).toHaveBeenCalledWith({
      planId: "apply_plan_1",
      confirmPlanId: "apply_plan_1",
    });
    expect(await screen.findByText("Apply execution rejected")).toBeInTheDocument();
    expect(screen.getByText("confirmation_mismatch")).toBeInTheDocument();
    expect(screen.getByText("Apply confirmation binding mismatch.")).toBeInTheDocument();
    await user.click(
      screen.getByRole("button", { name: /Re-plan \(discard this plan\)/i }),
    );
    expect(mocks.executePlan).toHaveBeenCalledTimes(1);
  });

  it("renders partial execution truthfully without success styling and leaves backup for separate restore", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    mocks.executePlan.mockResolvedValueOnce(
      makeExecutePlan({
        ok: false,
        result: "partial",
        writesAttempted: 2,
        writesPerformed: true,
        a1Frames: 1,
        stateMutated: true,
        backupSnapshotId: "snap_backup_partial",
        failure: {
          code: "ack_rejected",
          message:
            "Device ACK was rejected/malformed after write send; write state is UNKNOWN.",
          block: 2,
          record: 17,
          stage: "ack-receive",
          writeStateUnknown: true,
          ackReceived: false,
          readbackMatches: false,
        },
        verification: {
          ackReceived: false,
          readbackPerformed: true,
          readbackMatches: false,
          persistedVerified: false,
          dspAudioEffectVerified: false,
          hardwareValidated: false,
        },
        records: [
          {
            block: 2,
            record: 17,
            kind: "peq",
            status: "ack_rejected",
            ackReceived: false,
            readbackPerformed: false,
            readbackMatches: false,
            errorCode: "ack_rejected",
            message:
              "Device ACK was rejected/malformed after write send; write state is UNKNOWN.",
          },
        ],
      }),
    );
    renderApplyFlow(mocks);
    await planAndConfirmApply(user);
    await user.click(
      screen.getByRole("button", { name: "Apply to simulator (ephemeral)" }),
    );

    const resultPanel = await screen.findByRole("region", {
      name: /Partial execution — simulator state may be incomplete/i,
    });
    expect(resultPanel).toHaveAttribute("data-result", "partial");
    expect(resultPanel).toHaveClass("result-panel--danger");
    expect(resultPanel).not.toHaveClass("result-panel--ok");
    expect(resultPanel).toHaveTextContent(/Partial completion/);
    expect(resultPanel).toHaveTextContent(/ack_rejected/);
    expect(resultPanel).toHaveTextContent(/Write state unknown/);
    expect(resultPanel).toHaveTextContent(/true/);
    expect(resultPanel).toHaveTextContent(/snap_backup_partial/);
    expect(resultPanel).toHaveTextContent(/No blind retry or automatic rollback/);
    expect(resultPanel).toHaveTextContent(/persistedVerified: false/);
    expect(mocks.executePlan).toHaveBeenCalledTimes(1);
    expect(mocks.planRestore).not.toHaveBeenCalled();
    expect(mocks.executeRestore).not.toHaveBeenCalled();
  });

  it("renders unknown_after_write as danger and blocks duplicate execution attempts", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    mocks.executePlan.mockResolvedValueOnce(
      makeExecutePlan({
        ok: false,
        result: "unknown_after_write",
        backupSnapshotId: "snap_backup_unknown",
        failure: {
          code: "write_unknown_after_timeout",
          message:
            "Write outcome is UNKNOWN after timeout/ambiguous send; no retry or rollback was performed.",
          block: 2,
          record: 17,
          stage: "send",
          writeStateUnknown: true,
          ackReceived: false,
          readbackMatches: false,
        },
      }),
    );
    renderApplyFlow(mocks);
    await planAndConfirmApply(user);
    const executeButton = screen.getByRole("button", {
      name: "Apply to simulator (ephemeral)",
    });
    await user.click(executeButton);
    const resultPanel = await screen.findByRole("region", {
      name: /Write outcome UNKNOWN after write attempt/i,
    });
    expect(resultPanel).toHaveAttribute("data-result", "unknown_after_write");
    expect(resultPanel).toHaveClass("result-panel--danger");
    expect(resultPanel).toHaveTextContent(/Write state UNKNOWN/);
    expect(resultPanel).toHaveTextContent(/snap_backup_unknown/);
    expect(
      screen.getByRole("button", { name: /Re-plan \(discard this plan\)/i }),
    ).toBeInTheDocument();
    expect(mocks.executePlan).toHaveBeenCalledTimes(1);
    expect(mocks.planRestore).not.toHaveBeenCalled();
    expect(mocks.executeRestore).not.toHaveBeenCalled();
  });

  it("displays plan_already_used rejection safely with zero retry and a Re-plan action", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    mocks.executePlan.mockRejectedValueOnce(
      structuredError("plan_already_used", "Plan has already been consumed."),
    );
    renderApplyFlow(mocks);
    await planAndConfirmApply(user);
    await user.click(
      screen.getByRole("button", { name: "Apply to simulator (ephemeral)" }),
    );
    expect(mocks.executePlan).toHaveBeenCalledTimes(1);
    expect(await screen.findByText("Apply execution rejected")).toBeInTheDocument();
    expect(screen.getByText("plan_already_used")).toBeInTheDocument();
    expect(screen.getByText("Plan has already been consumed.")).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Apply to simulator (ephemeral)" }),
    ).toBeNull();
    expect(
      screen.getByRole("button", { name: /Re-plan \(discard this plan\)/i }),
    ).toBeInTheDocument();
    expect(mocks.executePlan).toHaveBeenCalledTimes(1);
  });

  it("renders fresh readback mismatches/diffs and handles verification errors", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    renderApplyFlow(mocks);
    await planAndConfirmApply(user);
    await user.click(
      screen.getByRole("button", { name: "Apply to simulator (ephemeral)" }),
    );
    await screen.findByRole("region", {
      name: /Applied to in-memory simulator/i,
    });
    const mismatch = clone(verifyStateGolden) as unknown as VerifyStateResponse;
    mismatch.matched = false;
    mismatch.matchedRecords = 369;
    mismatch.mismatchedRecords = 1;
    mismatch.verification = {
      ...mismatch.verification,
      readbackMatches: false,
    };
    mismatch.blocks = mismatch.blocks.map((block, index) =>
      index === 0 ? { ...block, matches: false } : block,
    );
    mismatch.diffs = [
      {
        block: 2,
        record: 17,
        kind: "peq",
        expectedHex: "e803510270000000",
        actualHex: "e803580270000000",
        byteDiffs: [
          {
            recordOffset: 2,
            blockOffset: 138,
            expected: 0x51,
            actual: 0x58,
          },
        ],
      },
    ];
    mocks.verifyState.mockResolvedValueOnce(mismatch);
    const verifyPanel = screen.getByRole("region", {
      name: /Fresh readback verification/i,
    });
    await user.click(
      within(verifyPanel).getByRole("button", {
        name: /Verify state \(read-only readback\)/i,
      }),
    );
    expect(
      await within(verifyPanel).findByText("Readback differs from target"),
    ).toBeInTheDocument();
    expect(verifyPanel).toHaveTextContent("e803510270000000");
    expect(verifyPanel).toHaveTextContent("e803580270000000");
    expect(verifyPanel).toHaveTextContent(
      /byte 2 \(block offset 138\): expected 0x51 → actual 0x58/,
    );
    expect(verifyPanel).toHaveTextContent(/matched 369 · mismatched 1/);
    expect(verifyPanel).toHaveTextContent(/Read-only verification — zero writes/);

    mocks.verifyState.mockRejectedValueOnce(
      structuredError("decode_failed", "Readback block decode failed."),
    );
    await user.click(
      within(verifyPanel).getByRole("button", {
        name: /Verify state \(read-only readback\)/i,
      }),
    );
    expect(
      await within(verifyPanel).findByText("Verification failed"),
    ).toBeInTheDocument();
    expect(within(verifyPanel).getByText("decode_failed")).toBeInTheDocument();
    expect(mocks.verifyState).toHaveBeenCalledTimes(2);
  });

  it("disables confirmation for a not-approved (no-op) plan and supports rejected plan errors", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    mocks.planApply.mockResolvedValueOnce(
      makePlanApply({ approvedToApply: false, writeCount: 0, writes: [] }),
    );
    renderApplyFlow(mocks);
    await user.click(await screen.findByRole("radio", { name: "H1" }));
    await user.click(
      screen.getByRole("button", { name: /Review plan \(dry run — no writes\)/i }),
    );
    await screen.findByRole("heading", { level: 3, name: "Plan apply_plan_1" });
    expect(screen.getByText(/Not approved — cannot execute/)).toBeInTheDocument();
    expect(
      screen.getByText(/Plan not approved — confirmation is disabled/),
    ).toBeInTheDocument();
    expect(
      screen.queryByLabelText(/Type plan id to confirm apply/i),
    ).toBeNull();
    expect(
      screen.queryByRole("button", { name: "Apply to simulator (ephemeral)" }),
    ).toBeNull();
    expect(mocks.executePlan).not.toHaveBeenCalled();

    // Re-plan rejection is structured and zero-write.
    await user.click(
      screen.getByRole("button", { name: /Re-plan \(discard this plan\)/i }),
    );
    mocks.planApply.mockRejectedValueOnce(
      structuredError(
        "policy_rejected",
        "Policy rejected change: unsupported record.",
        { reason: "unknown_record_read_only" },
      ),
    );
    await user.click(
      screen.getByRole("button", { name: /Review plan \(dry run — no writes\)/i }),
    );
    expect(await screen.findByText("Dry-run plan rejected")).toBeInTheDocument();
    expect(screen.getByText("policy_rejected")).toBeInTheDocument();
    expect(mocks.executePlan).not.toHaveBeenCalled();
  });
});

describe("Separate explicit restore flow", () => {
  it("prepares a dry-run restore, requires its own exact plan id, executes and verifies", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    const onBackupSnapshot = vi.fn();
    render(
      <RestoreHarness mocks={mocks} onBackupSnapshot={onBackupSnapshot} />,
    );

    const prepareButton = screen.getByRole("button", {
      name: /Prepare restore \(dry run — no writes\)/i,
    });
    expect(prepareButton).toBeEnabled();
    await user.click(prepareButton);
    expect(mocks.planRestore).toHaveBeenCalledWith({
      snapshotId: "snap_restore_1",
    });
    await screen.findByRole("heading", { level: 3, name: "Plan restore_plan_1" });

    // Plan review shows metadata warning, diffs and zero writes.
    expect(
      screen.getAllByText(/Device\/preset mode is unknown \(mode: null\)/).length,
    ).toBeGreaterThan(0);
    expect(screen.getByText(/Dry-run plan — zero writes/)).toBeInTheDocument();
    expect(screen.getByText(/Planned record diffs/)).toBeInTheDocument();
    expect(
      screen.queryByLabelText(/Type plan id to confirm apply/i),
    ).toBeNull();

    const executeButton = screen.getByRole("button", {
      name: "Execute restore on simulator (ephemeral)",
    });
    expect(executeButton).toBeDisabled();
    const confirmInput = screen.getByLabelText(
      /Type restore plan id to confirm restore/i,
    );
    expect(confirmInput).toHaveValue("");
    expect(mocks.executeRestore).not.toHaveBeenCalled();

    // An apply-style id (or wrong id) cannot enable restore.
    await user.type(confirmInput, "apply_plan_1");
    expect(executeButton).toBeDisabled();
    expect(
      screen.getByText(/Confirmation does not match the restore plan id/),
    ).toBeInTheDocument();

    await user.clear(confirmInput);
    await user.type(confirmInput, "restore_plan_1");
    expect(executeButton).toBeEnabled();
    mocks.executeRestore.mockResolvedValueOnce(
      makeExecuteRestore({
        planId: "restore_plan_1",
        backupSnapshotId: "snap_pre_restore",
      }),
    );
    await user.click(executeButton);

    expect(mocks.executeRestore).toHaveBeenCalledTimes(1);
    expect(mocks.executeRestore).toHaveBeenCalledWith({
      planId: "restore_plan_1",
      confirmPlanId: "restore_plan_1",
    });
    expect(mocks.executePlan).not.toHaveBeenCalled();
    expect(onBackupSnapshot).toHaveBeenCalledWith("snap_pre_restore");

    const resultPanel = await screen.findByRole("region", {
      name: /Restored in-memory simulator/i,
    });
    expect(resultPanel).toHaveAttribute("data-result", "restored");
    expect(resultPanel).toHaveAttribute("data-plan-kind", "restore");
    expect(resultPanel).toHaveTextContent(/snap_pre_restore/);
    expect(resultPanel).toHaveTextContent(/persistedVerified: false/);

    await user.click(
      within(resultPanel).getByRole("button", {
        name: /Verify state \(read-only readback\)/i,
      }),
    );
    expect(mocks.verifyState).toHaveBeenCalledWith({
      planId: "restore_plan_1",
    });
    expect(
      await within(resultPanel).findByText("Readback matches target"),
    ).toBeInTheDocument();
  });

  it("keeps apply and restore confirmations independent and never cross-executes", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    render(
      <StudioDraftProvider>
        <StageSeeder contribution={PEQ_STAGE} />
        <ApplyFlow
          client={mocks.client}
          onBackupSnapshot={vi.fn()}
          onUseRestoreSnapshot={vi.fn()}
        />
        <RestoreHarness mocks={mocks} />
      </StudioDraftProvider>,
    );

    // Prepare both plans.
    await user.click(await screen.findByRole("radio", { name: "H1" }));
    await user.click(
      screen.getByRole("button", { name: /Review plan \(dry run — no writes\)/i }),
    );
    await screen.findByRole("heading", { level: 3, name: "Plan apply_plan_1" });
    await user.click(
      screen.getByRole("button", {
        name: /Prepare restore \(dry run — no writes\)/i,
      }),
    );
    await screen.findByRole("heading", { level: 3, name: "Plan restore_plan_1" });

    const applyInput = screen.getByLabelText(/Type plan id to confirm apply/i);
    const restoreInput = screen.getByLabelText(
      /Type restore plan id to confirm restore/i,
    );
    const applyButton = screen.getByRole("button", {
      name: "Apply to simulator (ephemeral)",
    });
    const restoreButton = screen.getByRole("button", {
      name: "Execute restore on simulator (ephemeral)",
    });

    // Restore plan id cannot unlock apply, and apply id cannot unlock restore.
    await user.type(applyInput, "restore_plan_1");
    expect(applyButton).toBeDisabled();
    await user.type(restoreInput, "apply_plan_1");
    expect(restoreButton).toBeDisabled();

    await user.clear(applyInput);
    await user.type(applyInput, "apply_plan_1");
    expect(applyButton).toBeEnabled();
    expect(restoreButton).toBeDisabled();

    await user.clear(restoreInput);
    await user.type(restoreInput, "restore_plan_1");
    expect(restoreButton).toBeEnabled();
    // Inputs are distinct elements and never auto-filled.
    expect(applyInput).not.toBe(restoreInput);

    // Executing apply calls only executePlan, never restore commands.
    await user.click(applyButton);
    expect(mocks.executePlan).toHaveBeenCalledWith({
      planId: "apply_plan_1",
      confirmPlanId: "apply_plan_1",
    });
    expect(mocks.executeRestore).not.toHaveBeenCalled();
    expect(mocks.planRestore).toHaveBeenCalledTimes(1);
    expect(
      await screen.findByRole("region", {
        name: /Applied to in-memory simulator/i,
      }),
    ).toBeInTheDocument();
    // Restore plan remains unexecuted and independent.
    expect(restoreButton).toBeEnabled();
    await user.click(restoreButton);
    expect(mocks.executeRestore).toHaveBeenCalledWith({
      planId: "restore_plan_1",
      confirmPlanId: "restore_plan_1",
    });
  });

  it("disables restore confirmation when metadata mismatch makes the plan unapproved, and handles snapshot errors", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    mocks.planRestore.mockResolvedValueOnce(
      makePlanRestore({
        approvedToApply: false,
        metadataWarnings: [
          "Device/preset mode is unknown (mode: null) on both the snapshot and current simulator; mode mismatch cannot be evaluated.",
          "Snapshot device identity differs from the current simulator identity.",
          "Restore plan is not approved for execution because snapshot identity/firmware metadata differs from the current simulator session.",
        ],
      }),
    );
    render(<RestoreHarness mocks={mocks} />);
    await user.click(
      screen.getByRole("button", {
        name: /Prepare restore \(dry run — no writes\)/i,
      }),
    );
    await screen.findByRole("heading", { level: 3, name: "Plan restore_plan_1" });
    expect(
      screen.getByText(/Restore plan is not approved for execution/),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Restore plan not approved — confirmation is disabled/),
    ).toBeInTheDocument();
    expect(
      screen.queryByLabelText(/Type restore plan id to confirm restore/i),
    ).toBeNull();
    expect(
      screen.queryByRole("button", {
        name: "Execute restore on simulator (ephemeral)",
      }),
    ).toBeNull();
    expect(mocks.executeRestore).not.toHaveBeenCalled();

    // Re-plan rejection returns structured snapshot_not_found without writes.
    await user.click(
      screen.getByRole("button", { name: /Re-plan restore \(discard plan\)/i }),
    );
    mocks.planRestore.mockRejectedValueOnce(
      structuredError(
        "snapshot_not_found",
        "Snapshot snap_restore_1 is not present in this simulator session.",
      ),
    );
    const prepareButtons = screen.getAllByRole("button", {
      name: /Prepare restore/i,
    });
    await user.click(prepareButtons[0]!);
    expect(
      await screen.findByText("Restore dry-run plan rejected"),
    ).toBeInTheDocument();
    expect(screen.getAllByText("snapshot_not_found").length).toBeGreaterThan(0);
    expect(mocks.executeRestore).not.toHaveBeenCalled();
  });

  it("handles stale restore execution without retry and resets backup-based new restore", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    mocks.executeRestore.mockRejectedValueOnce(
      structuredError(
        "stale_plan",
        "Stale plan: plan expired.",
        { reason: "expired" },
      ),
    );
    render(<RestoreHarness mocks={mocks} />);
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
    await user.click(
      screen.getByRole("button", {
        name: "Execute restore on simulator (ephemeral)",
      }),
    );
    expect(mocks.executeRestore).toHaveBeenCalledTimes(1);
    expect(await screen.findByText("Restore execution rejected")).toBeInTheDocument();
    expect(screen.getByText("stale_plan")).toBeInTheDocument();
    expect(screen.getByText(/This plan expired before execution/)).toBeInTheDocument();
    await user.click(
      screen.getByRole("button", { name: /Re-plan restore \(discard plan\)/i }),
    );
    expect(
      screen.queryByRole("heading", { level: 3, name: "Plan restore_plan_1" }),
    ).toBeNull();
    expect(mocks.executeRestore).toHaveBeenCalledTimes(1);
    expect(mocks.executePlan).not.toHaveBeenCalled();
  });
});

describe("Cross-flow integration: apply backup, separate restore and state refresh", () => {
  it("selects an apply backup snapshot only by explicit action and plans restore separately", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    await openPresetsInAppWithStagedPeq(user, mocks, "100");
    await user.click(await screen.findByRole("radio", { name: "H1" }));
    await user.click(
      screen.getByRole("button", { name: /Review plan \(dry run — no writes\)/i }),
    );
    await screen.findByRole("heading", { level: 3, name: "Plan apply_plan_1" });
    await user.type(
      screen.getByLabelText(/Type plan id to confirm apply/i),
      "apply_plan_1",
    );
    mocks.executePlan.mockResolvedValueOnce(
      makeExecutePlan({
        planId: "apply_plan_1",
        backupSnapshotId: "snap_backup_from_apply",
      }),
    );
    await user.click(
      screen.getByRole("button", { name: "Apply to simulator (ephemeral)" }),
    );
    await screen.findByRole("region", {
      name: /Applied to in-memory simulator/i,
    });

    // Apply never auto-selects or auto-plans restore.
    const restoreSelect = screen.getByLabelText(
      /Restore target snapshot \(in-memory registry\)/i,
    );
    expect(restoreSelect).toHaveValue("");
    expect(mocks.planRestore).not.toHaveBeenCalled();
    expect(mocks.executeRestore).not.toHaveBeenCalled();

    await user.click(
      screen.getByRole("button", {
        name: /Use backup snapshot for restore \(separate flow\)/i,
      }),
    );
    expect(restoreSelect).toHaveValue("snap_backup_from_apply");
    expect(
      screen.getAllByText(/Execution backup snapshot/).length,
    ).toBeGreaterThan(0);
    expect(mocks.planRestore).not.toHaveBeenCalled();
    expect(mocks.executeRestore).not.toHaveBeenCalled();

    mocks.planRestore.mockResolvedValueOnce(makePlanRestore());
    await user.click(
      screen.getByRole("button", {
        name: /Prepare restore \(dry run — no writes\)/i,
      }),
    );
    expect(mocks.planRestore).toHaveBeenCalledWith({
      snapshotId: "snap_backup_from_apply",
    });
    expect(
      await screen.findByRole("heading", { level: 3, name: "Plan restore_plan_1" }),
    ).toBeInTheDocument();
    expect(mocks.executeRestore).not.toHaveBeenCalled();
  });

  it("clears all staged drafts after an explicit restore mutation and re-reads baseline state", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    await openPresetsInAppWithStagedPeq(user, mocks, "100");
    expect(await screen.findByRole("radio", { name: "H1" })).toBeEnabled();

    await user.click(
      await screen.findByRole("button", {
        name: /Load source snapshot for restore \(zero writes\)/i,
      }),
    );
    await screen.findByRole("heading", {
      level: 4,
      name: /Snapshot loaded for restore \(not applied\)/i,
    });
    const restoreSelect = screen.getByLabelText(
      /Restore target snapshot \(in-memory registry\)/i,
    );
    await user.selectOptions(
      restoreSelect,
      "snap_c7728ebe6b4ad5e26bb073bac29887f92e5084efe2633b85f13abba14dd0533b",
    );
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
    mocks.executeRestore.mockResolvedValueOnce(
      makeExecuteRestore({
        planId: "restore_plan_1",
        backupSnapshotId: "snap_pre_restore",
      }),
    );
    await user.click(
      screen.getByRole("button", {
        name: "Execute restore on simulator (ephemeral)",
      }),
    );
    await screen.findByRole("region", {
      name: /Restored in-memory simulator/i,
    });
    expect(mocks.executeRestore).toHaveBeenCalledTimes(1);
    expect(mocks.executePlan).not.toHaveBeenCalled();

    // Staged H1 draft was cleared by restore; navigating back re-reads base state.
    const nav = screen.getByRole("navigation", { name: /studio sections/i });
    await user.click(within(nav).getByRole("button", { name: /PEQ/ }));
    expect(
      await screen.findByLabelText("Frequency (Hz)"),
    ).toHaveValue(20);
  });
});

describe("Presets screen smoke", () => {
  it("renders key Presets/Apply/Restore controls with accessible names at a narrow viewport", async () => {
    const mocks = makeWriteClient();
    const originalWidth = window.innerWidth;
    Object.defineProperty(window, "innerWidth", {
      configurable: true,
      value: 390,
    });
    try {
      renderPresets(mocks);
      await screen.findByRole("heading", {
        level: 1,
        name: "Presets",
      });
      await waitForListedPreset();
      expect(
        screen.getByRole("heading", {
          level: 2,
          name: /Save current simulator snapshot as a local preset/i,
        }),
      ).toBeInTheDocument();
      expect(
        screen.getByRole("heading", {
          level: 2,
          name: /Compare presets and current state/i,
        }),
      ).toBeInTheDocument();
      expect(
        screen.getByRole("heading", {
          level: 2,
          name: /Staged changes & explicit apply to simulator/i,
        }),
      ).toBeInTheDocument();
      expect(
        screen.getByRole("heading", {
          level: 2,
          name: /Separate explicit restore flow/i,
        }),
      ).toBeInTheDocument();
      expect(
        screen.getByRole("button", { name: /Save simulator snapshot as local preset/i }),
      ).toBeInTheDocument();
      expect(
        screen.getByRole("button", { name: /Compare base vs target \(read-only\)/i }),
      ).toBeInTheDocument();
      expect(
        screen.getByLabelText(/Restore target snapshot \(in-memory registry\)/i),
      ).toBeInTheDocument();
      expect(
        screen.getByRole("button", {
          name: /Prepare restore \(dry run — no writes\)/i,
        }),
      ).toBeDisabled();
      expect(screen.queryByText(/\bLIVE\b/)).toBeNull();
    } finally {
      Object.defineProperty(window, "innerWidth", {
        configurable: true,
        value: originalWidth,
      });
    }
  });

  it("navigates the shell on a narrow viewport with Presets Ready and Diagnostics Ready", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    const originalWidth = window.innerWidth;
    Object.defineProperty(window, "innerWidth", {
      configurable: true,
      value: 390,
    });
    try {
      render(<App client={mocks.client} />);
      await screen.findByRole("region", { name: /device identity/i });
      const nav = screen.getByRole("navigation", { name: /studio sections/i });
      expect(within(nav).getAllByRole("button")).toHaveLength(8);
      expect(
        within(nav).getByRole("button", { name: /Presets/ }),
      ).toHaveTextContent("Ready");
      expect(
        within(nav).getByRole("button", { name: /Diagnostics/ }),
      ).toHaveTextContent("Ready");
      expect(within(nav).queryByText(/LIVE/i)).toBeNull();
      await user.click(within(nav).getByRole("button", { name: /Presets/ }));
      expect(
        await screen.findByRole("heading", { level: 1, name: "Presets" }),
      ).toBeInTheDocument();
      await waitForListedPreset();
    } finally {
      Object.defineProperty(window, "innerWidth", {
        configurable: true,
        value: originalWidth,
      });
    }
  });
});

async function openPresetsInAppWithStagedPeq(
  user: ReturnType<typeof userEvent.setup>,
  mocks: WriteClientMocks,
  freqValue: string,
) {
  render(<App client={mocks.client} />);
  await screen.findByRole("region", { name: /device identity/i });
  const nav = screen.getByRole("navigation", { name: /studio sections/i });
  await user.click(within(nav).getByRole("button", { name: /PEQ/ }));
  const freqInput = await screen.findByLabelText("Frequency (Hz)");
  await user.clear(freqInput);
  await user.type(freqInput, freqValue);
  await user.click(within(nav).getByRole("button", { name: /Presets/ }));
  await screen.findByRole("heading", { level: 1, name: "Presets" });
}

describe("Persisted preset load→restore across app sessions (M5)", () => {
  it("offers explicit zero-write load, registers the snapshot, then plans and confirms restore separately", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    const golden = makePresetLoadedSnapshot();
    const loaded = makePresetLoadedSnapshot({
      presetId: "preset-normalized",
      snapshotId:
        "snap_c7728ebe6b4ad5e26bb073bac29887f92e5084efe2633b85f13abba14dd0533b",
      metadata: {
        ...golden.metadata,
        name: "Listed Preset",
        presetId: "preset-normalized",
        seriesId: "series-normalized",
        version: 1,
      },
    });
    mocks.presetLoadSnapshot.mockResolvedValueOnce(loaded);

    renderPresets(mocks);
    await waitForListedPreset();

    // Simulated fresh app session: the persisted preset is listed, but its
    // source snapshot is not yet in the in-memory registry.
    const restoreSelect = screen.getByLabelText(
      /Restore target snapshot \(in-memory registry\)/i,
    );
    const unavailable = within(restoreSelect).getByRole("option", {
      name: /Preset "Listed Preset" v1 source snapshot \(not loaded this session\)/i,
    });
    expect(unavailable).toBeDisabled();
    expect(restoreSelect).toHaveValue("");
    expect(
      screen.getByRole("button", {
        name: /Prepare restore \(dry run — no writes\)/i,
      }),
    ).toBeDisabled();
    expect(mocks.planRestore).not.toHaveBeenCalled();
    expect(mocks.executeRestore).not.toHaveBeenCalled();
    expect(mocks.executePlan).not.toHaveBeenCalled();

    await user.click(
      screen.getByRole("button", {
        name: /Load source snapshot for restore \(zero writes\)/i,
      }),
    );
    expect(mocks.presetLoadSnapshot).toHaveBeenCalledWith({
      presetId: "preset-normalized",
    });

    const loadedPanel = await screen.findByRole("status", {
      name: /Loaded snapshot for preset Listed Preset/i,
    });
    expect(
      within(loadedPanel).getByRole("heading", {
        level: 4,
        name: /Snapshot loaded for restore \(not applied\)/i,
      }),
    ).toBeInTheDocument();
    expect(loadedPanel).toHaveTextContent(/Zero writes/i);
    expect(loadedPanel).toHaveTextContent(/not applied/i);
    expect(loadedPanel).toHaveTextContent(
      /Listed Preset · preset preset-normalized · series series-normalized · v1/,
    );
    expect(loadedPanel).toHaveTextContent(
      /Snapshot was loaded from a local preset file into this session's in-memory snapshot registry; zero A1 frames were sent/i,
    );
    expect(loadedPanel).toHaveTextContent(/persistedVerified: false/);
    expect(
      within(loadedPanel).getByText(
        /loadedFromPreset: true · deviceWrite: false|deviceWrite: false · loadedFromPreset: true/,
      ),
    ).toBeInTheDocument();
    // Loading alone never plans or restores.
    expect(mocks.planRestore).not.toHaveBeenCalled();
    expect(mocks.executeRestore).not.toHaveBeenCalled();
    expect(mocks.planApply).not.toHaveBeenCalled();

    // Now the loaded snapshot is available for explicit selection.
    const loadedOption = within(restoreSelect).getByRole("option", {
      name: /Loaded preset "Listed Preset" v1 source snapshot/,
    });
    expect(loadedOption).not.toBeDisabled();
    await user.click(
      screen.getByRole("button", {
        name: /Select loaded snapshot for restore flow/i,
      }),
    );
    expect(restoreSelect).toHaveValue(
      "snap_c7728ebe6b4ad5e26bb073bac29887f92e5084efe2633b85f13abba14dd0533b",
    );
    expect(mocks.planRestore).not.toHaveBeenCalled();

    await user.click(
      screen.getByRole("button", {
        name: /Prepare restore \(dry run — no writes\)/i,
      }),
    );
    expect(mocks.planRestore).toHaveBeenCalledWith({
      snapshotId:
        "snap_c7728ebe6b4ad5e26bb073bac29887f92e5084efe2633b85f13abba14dd0533b",
    });
    await screen.findByRole("heading", {
      level: 3,
      name: "Plan restore_plan_1",
    });
    expect(mocks.executeRestore).not.toHaveBeenCalled();

    await user.type(
      screen.getByLabelText(/Type restore plan id to confirm restore/i),
      "restore_plan_1",
    );
    await user.click(
      screen.getByRole("button", {
        name: "Execute restore on simulator (ephemeral)",
      }),
    );
    expect(mocks.executeRestore).toHaveBeenCalledWith({
      planId: "restore_plan_1",
      confirmPlanId: "restore_plan_1",
    });
    expectNoEmptyConfirmation(mocks.executeRestore);
    expect(mocks.executePlan).not.toHaveBeenCalled();
    expect(mocks.planApply).not.toHaveBeenCalled();
  });

  it("reports corrupt, missing and traversal preset load errors safely with zero writes", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    mocks.presetLoadSnapshot
      .mockRejectedValueOnce(
        structuredError(
          "preset_corrupted",
          "Preset file failed integrity validation or could not be parsed.",
        ),
      )
      .mockRejectedValueOnce(
        structuredError("preset_not_found", "Preset file does not exist."),
      )
      .mockRejectedValueOnce(
        structuredError(
          "invalid_preset_id",
          "Preset id must match [A-Za-z0-9_-]+; path separators and traversal are rejected.",
        ),
      );
    renderPresets(mocks);
    await waitForListedPreset();

    const loadButton = () =>
      screen.getByRole("button", {
        name: /Load source snapshot for restore \(zero writes\)/i,
      });

    await user.click(loadButton());
    expect(
      await screen.findByText("Preset snapshot load failed"),
    ).toBeInTheDocument();
    expect(screen.getByText("preset_corrupted")).toBeInTheDocument();
    expect(
      screen.getByText(
        /Preset file failed integrity validation or could not be parsed/,
      ),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Zero writes were performed and the preset was not applied/),
    ).toBeInTheDocument();

    await user.click(loadButton());
    expect(await screen.findByText("preset_not_found")).toBeInTheDocument();

    await user.click(loadButton());
    expect(
      await screen.findByText("invalid_preset_id"),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/path separators and traversal are rejected/),
    ).toBeInTheDocument();

    expect(mocks.planRestore).not.toHaveBeenCalled();
    expect(mocks.executeRestore).not.toHaveBeenCalled();
    expect(mocks.executePlan).not.toHaveBeenCalled();
    expect(mocks.planApply).not.toHaveBeenCalled();
  });
});

describe("Plan request race guards and disabled selectors (L3)", () => {
  it("disables apply channel selectors while planning and ignores stale plan responses", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    let resolvePlan: (plan: PlanResponse) => void = () => undefined;
    const pendingPlan = new Promise<PlanResponse>((resolve) => {
      resolvePlan = resolve;
    });
    mocks.planApply.mockReturnValueOnce(pendingPlan);

    function DraftSeeder({
      contribution,
    }: {
      contribution: StageContribution | null;
    }) {
      const { setContribution, clearChannel } = useStudioDrafts();
      useEffect(() => {
        if (contribution) {
          setContribution("H1", contribution.kind, contribution);
        } else {
          clearChannel("H1");
        }
      }, [contribution, setContribution, clearChannel]);
      return null;
    }

    const { rerender } = render(
      <StudioDraftProvider>
        <DraftSeeder contribution={PEQ_STAGE} />
        <ApplyFlow
          client={mocks.client}
          onBackupSnapshot={vi.fn()}
          onUseRestoreSnapshot={vi.fn()}
        />
      </StudioDraftProvider>,
    );

    await user.click(await screen.findByRole("radio", { name: "H1" }));
    await user.click(
      screen.getByRole("button", { name: /Review plan \(dry run — no writes\)/i }),
    );
    expect(
      screen.getByText(/Building dry-run plan for H1/),
    ).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "H1" })).toBeDisabled();
    expect(mocks.planApply).toHaveBeenCalledTimes(1);

    // Staged draft/channel disappears while the request is still pending.
    rerender(
      <StudioDraftProvider>
        <DraftSeeder contribution={null} />
        <ApplyFlow
          client={mocks.client}
          onBackupSnapshot={vi.fn()}
          onUseRestoreSnapshot={vi.fn()}
        />
      </StudioDraftProvider>,
    );
    await waitFor(() =>
      expect(screen.queryByText(/Building dry-run plan for H1/)).toBeNull(),
    );

    resolvePlan(makePlanApply({ channel: "H1" }));
    await waitFor(() => {
      expect(
        screen.queryByRole("heading", { level: 3, name: "Plan apply_plan_1" }),
      ).toBeNull();
    });
    expect(mocks.executePlan).not.toHaveBeenCalled();
  });

  it("disables restore snapshot selection while planning and ignores stale plan responses on snapshot change", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    let resolveFirst: (plan: PlanResponse) => void = () => undefined;
    const firstPlan = new Promise<PlanResponse>((resolve) => {
      resolveFirst = resolve;
    });
    mocks.planRestore
      .mockReturnValueOnce(firstPlan)
      .mockResolvedValueOnce(
        makePlanRestore({
          planId: "restore_plan_b",
          sourceSnapshotId: "snap_b",
        }),
      );

    function RaceHarness() {
      const [snapshotId, setSnapshotId] = useState("snap_a");
      return (
        <div>
          <button
            type="button"
            onClick={() => setSnapshotId("snap_b")}
          >
            Parent change to snap_b
          </button>
          <RestoreFlow
            client={mocks.client}
            snapshotOptions={[
              { id: "snap_a", label: "Snap A", origin: "test" },
              { id: "snap_b", label: "Snap B", origin: "test" },
            ]}
            snapshotId={snapshotId}
            onSnapshotChange={setSnapshotId}
            onBackupSnapshot={vi.fn()}
          />
        </div>
      );
    }

    render(
      <StudioDraftProvider>
        <RaceHarness />
      </StudioDraftProvider>,
    );

    const select = screen.getByLabelText(
      /Restore target snapshot \(in-memory registry\)/i,
    );
    await user.selectOptions(select, "snap_a");
    expect(select).not.toBeDisabled();
    await user.click(
      screen.getByRole("button", {
        name: /Prepare restore \(dry run — no writes\)/i,
      }),
    );
    expect(mocks.planRestore).toHaveBeenCalledWith({ snapshotId: "snap_a" });
    expect(select).toBeDisabled();

    // Parent-driven snapshot change while planning cancels the stale request.
    await user.click(
      screen.getByRole("button", { name: "Parent change to snap_b" }),
    );
    await waitFor(() => expect(select).not.toBeDisabled());
    expect(select).toHaveValue("snap_b");

    resolveFirst(
      makePlanRestore({
        planId: "restore_plan_stale_a",
        sourceSnapshotId: "snap_a",
      }),
    );
    await waitFor(() => {
      expect(
        screen.queryByRole("heading", {
          level: 3,
          name: "Plan restore_plan_stale_a",
        }),
      ).toBeNull();
    });

    await user.click(
      screen.getByRole("button", {
        name: /Prepare restore \(dry run — no writes\)/i,
      }),
    );
    expect(mocks.planRestore).toHaveBeenLastCalledWith({
      snapshotId: "snap_b",
    });
    expect(
      await screen.findByRole("heading", {
        level: 3,
        name: "Plan restore_plan_b",
      }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("heading", {
        level: 3,
        name: "Plan restore_plan_stale_a",
      }),
    ).toBeNull();
    expect(mocks.executeRestore).not.toHaveBeenCalled();
  });
});

describe("Failure UI: failed_before_write and unknown/partial reachability (M6)", () => {
  it("renders failed_before_write as danger, keeps the staged draft and never auto-retries or restores", async () => {
    const user = userEvent.setup();
    const mocks = makeWriteClient();
    mocks.executePlan.mockResolvedValueOnce(
      makeExecutePlan({
        ok: false,
        result: "failed_before_write",
        writesAttempted: 0,
        writesPerformed: false,
        a1Frames: 0,
        a2Frames: 0,
        stateMutated: false,
        stateMutatedObserved: false,
        backupSnapshotId: "snap_backup_failed",
        failure: {
          code: "policy_rejected",
          message: "Record mutation was rejected before any write frame was sent.",
          block: 0,
          record: 0,
          stage: "precondition",
          writeStateUnknown: false,
          ackReceived: false,
          readbackMatches: false,
        },
        verification: {
          ackReceived: false,
          readbackPerformed: false,
          readbackMatches: false,
          persistedVerified: false,
          dspAudioEffectVerified: false,
          hardwareValidated: false,
        },
      }),
    );
    renderApplyFlow(mocks);
    await planAndConfirmApply(user);
    await user.click(
      screen.getByRole("button", { name: "Apply to simulator (ephemeral)" }),
    );

    const resultPanel = await screen.findByRole("region", {
      name: /Failed before any write/i,
    });
    expect(resultPanel).toHaveAttribute("data-result", "failed_before_write");
    expect(resultPanel).toHaveClass("result-panel--danger");
    expect(resultPanel).not.toHaveClass("result-panel--ok");
    expect(resultPanel).toHaveTextContent(/policy_rejected/);
    expect(resultPanel).toHaveTextContent(/snap_backup_failed/);
    expect(resultPanel).toHaveTextContent(/persistedVerified: false/);
    // Failed before any write: the staged draft remains selectable for a fresh
    // explicit dry-run plan.
    expect(screen.getByRole("radio", { name: "H1" })).toBeEnabled();
    expect(mocks.executePlan).toHaveBeenCalledTimes(1);
    expect(mocks.planRestore).not.toHaveBeenCalled();
    expect(mocks.executeRestore).not.toHaveBeenCalled();
  });
});
