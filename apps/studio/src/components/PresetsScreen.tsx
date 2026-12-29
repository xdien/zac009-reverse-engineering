import { useCallback, useEffect, useMemo, useState } from "react";
import {
  normalizeStudioError,
  type LoadState,
  type StudioBackendClient,
} from "../api/client";
import type {
  PresetListResponse,
  PresetLoadSnapshotResponse,
  PresetResponse,
  SnapshotDto,
} from "../api/types";
import { ApplyFlow } from "./ApplyFlow";
import { CompareSection } from "./CompareSection";
import { ProofFlags } from "./EditorShared";
import {
  PresetsLibrary,
  type CaptureState,
  type PresetDetailState,
} from "./PresetsLibrary";
import { type KnownSnapshot } from "./PresetShared";
import { SectionJump } from "./SectionJump";
import { RestoreFlow } from "./RestoreFlow";

export function PresetsScreen({ client }: { client: StudioBackendClient }) {
  const [listState, setListState] = useState<LoadState<PresetListResponse>>({
    status: "loading",
  });
  const [selectedPreset, setSelectedPreset] = useState<PresetDetailState>({
    status: "idle",
  });
  const [captured, setCaptured] = useState<SnapshotDto | null>(null);
  const [captureState, setCaptureState] = useState<CaptureState>({
    status: "idle",
  });
  const [knownSnapshots, setKnownSnapshots] = useState<KnownSnapshot[]>([]);
  const [restoreSnapshotId, setRestoreSnapshotId] = useState("");
  const [deleteNotice, setDeleteNotice] = useState<string | null>(null);

  const loadList = useCallback(() => {
    setListState({ status: "loading" });
    void client.presetsList().then(
      (data) => setListState({ status: "ready", data }),
      (error: unknown) =>
        setListState({ status: "error", error: normalizeStudioError(error) }),
    );
  }, [client]);

  useEffect(() => {
    loadList();
  }, [loadList]);

  const addKnownSnapshot = useCallback(
    (id: string, label: string, origin: string) => {
      if (!id) {
        return;
      }
      setKnownSnapshots((current) => {
        const existing = current.find((item) => item.id === id);
        if (existing) {
          if (existing.label === label && existing.origin === origin) {
            return current;
          }
          return current.map((item) =>
            item.id === id
              ? { ...item, label: item.label || label, origin: item.origin || origin }
              : item,
          );
        }
        return [...current, { id, label, origin }];
      });
    },
    [],
  );

  const captureSnapshot = useCallback(() => {
    setCaptured(null);
    setCaptureState({ status: "loading" });
    void client.snapshotCapture().then(
      (snapshot) => {
        setCaptured(snapshot);
        setCaptureState({ status: "ready", data: snapshot });
        addKnownSnapshot(
          snapshot.snapshotId,
          "Captured current simulator state",
          "snapshot capture",
        );
      },
      (error: unknown) =>
        setCaptureState({
          status: "error",
          error: normalizeStudioError(error),
        }),
    );
  }, [addKnownSnapshot, client]);

  const inspectPreset = useCallback(
    (presetId: string) => {
      setSelectedPreset({ status: "loading", presetId });
      void client.presetGet({ presetId }).then(
        (data) => setSelectedPreset({ status: "ready", data }),
        (error: unknown) =>
          setSelectedPreset({
            status: "error",
            presetId,
            error: normalizeStudioError(error),
          }),
      );
    },
    [client],
  );

  const handleSaved = useCallback(
    (response: PresetResponse) => {
      addKnownSnapshot(
        response.preset.sourceSnapshotId,
        `Saved preset "${response.preset.name}" v${response.preset.version}`,
        "preset save",
      );
      loadList();
    },
    [addKnownSnapshot, loadList],
  );

  const handleDeleted = useCallback(
    (presetId: string) => {
      setDeleteNotice(`Deleted local preset ${presetId}.`);
      setSelectedPreset((current) => {
        const currentId =
          current.status === "ready"
            ? current.data.preset.presetId
            : current.status === "loading" || current.status === "error"
              ? current.presetId
              : null;
        return currentId === presetId ? { status: "idle" } : current;
      });
      loadList();
    },
    [loadList],
  );

  const handleBackupSnapshot = useCallback(
    (snapshotId: string) => {
      addKnownSnapshot(
        snapshotId,
        "Execution backup snapshot",
        "backup captured before execute",
      );
    },
    [addKnownSnapshot],
  );

  const handleSnapshotLoaded = useCallback(
    (response: PresetLoadSnapshotResponse) => {
      addKnownSnapshot(
        response.snapshotId,
        `Loaded preset "${response.metadata.name}" v${response.metadata.version} source snapshot`,
        "loaded from local preset (zero writes)",
      );
    },
    [addKnownSnapshot],
  );

  const handleUseRestoreSnapshot = useCallback(
    (snapshotId: string) => {
      addKnownSnapshot(
        snapshotId,
        "Execution backup snapshot",
        "backup captured before execute",
      );
      setRestoreSnapshotId(snapshotId);
    },
    [addKnownSnapshot],
  );

  const presets = listState.status === "ready" ? listState.data.presets : [];
  const restoreOptions = useMemo<KnownSnapshot[]>(() => {
    const map = new Map<string, KnownSnapshot>();
    for (const known of knownSnapshots) {
      map.set(known.id, known);
    }
    for (const preset of presets) {
      if (!map.has(preset.sourceSnapshotId)) {
        map.set(preset.sourceSnapshotId, {
          id: preset.sourceSnapshotId,
          label: `Preset "${preset.name}" v${preset.version} source snapshot (not loaded this session)`,
          origin:
            "local preset — use 'Load source snapshot for restore (zero writes)' first",
          available: false,
        });
      }
    }
    return Array.from(map.values());
  }, [knownSnapshots, presets]);

  return (
    <section className="page" aria-labelledby="presets-heading">
      <div className="page-header">
        <p className="eyebrow">
          Local preset library · read-only compare · staged drafts · explicit
          apply/verify · separate restore
        </p>
        <h1 id="presets-heading">Presets</h1>
        <p className="lede">
          Immutable local preset versions, read-only compare, dry-run plans and
          explicit simulator-only apply/verify/restore. Presets live in local
          app-data JSON files; staged drafts live only in app memory; apply and
          restore mutate only the in-memory simulator after exact typed
          confirmation. No hardware, HID, USB, UART, network, EEPROM flush or
          persistence path exists.
        </p>
      </div>

      <SectionJump
        links={[
          { href: "#preset-library", label: "Library" },
          { href: "#staged-apply", label: "Apply" },
          { href: "#restore-flow", label: "Restore" },
          { href: "#compare", label: "Compare" },
        ]}
      />

      <section className="sim-banner" aria-label="Simulator-only apply scope">
        <div className="tag-row">
          <span className="badge badge-sim">Simulated device</span>
          <span className="badge badge-neutral">Simulator-only writes</span>
          <span className="badge badge-neutral">Local preset library</span>
          <span className="badge badge-readonly">Explicit confirmation</span>
          <span className="badge badge-neutral">No hardware access</span>
        </div>
        <p>
          <strong>Simulator-only scope.</strong> Presets are local library
          files, not device data. Dry-run plans send zero A1 frames and mutate
          nothing. Explicit apply/restore mutate only in-memory simulator RAM
          (ephemeral) and are not EEPROM-persisted, not DSP audio-effect verified
          and not hardware validated. Unknown records r34..r36 and padding bytes
          remain read-only/opaque.
        </p>
        <ProofFlags
          verification={{
            persistedVerified: false,
            dspEffectVerified: false,
            hardwareValidated: false,
          }}
        />
      </section>

      <nav className="section-jump" aria-label="Presets sections">
        <span className="section-jump-label">Jump to</span>
        <a className="jump-link" href="#preset-library">
          Preset library
        </a>
        <a className="jump-link" href="#staged-apply">
          Staged changes &amp; apply
        </a>
        <a className="jump-link" href="#restore-flow">
          Restore
        </a>
        <a className="jump-link" href="#compare">
          Compare
        </a>
      </nav>

      <PresetsLibrary
        client={client}
        listState={listState}
        onRefresh={() => {
          setDeleteNotice(null);
          loadList();
        }}
        captured={captured}
        captureState={captureState}
        onCapture={captureSnapshot}
        onSaved={handleSaved}
        onDeleted={handleDeleted}
        onInspect={inspectPreset}
        onSnapshotLoaded={handleSnapshotLoaded}
        selectedPreset={selectedPreset}
        onSelectRestoreSnapshot={(snapshotId) => {
          addKnownSnapshot(
            snapshotId,
            "Loaded preset source snapshot",
            "selected from preset library",
          );
          setRestoreSnapshotId(snapshotId);
        }}
        deleteNotice={deleteNotice}
      />

      <CompareSection client={client} presets={presets} />

      <ApplyFlow
        client={client}
        onBackupSnapshot={handleBackupSnapshot}
        onUseRestoreSnapshot={handleUseRestoreSnapshot}
      />

      <RestoreFlow
        client={client}
        snapshotOptions={restoreOptions}
        snapshotId={restoreSnapshotId}
        onSnapshotChange={setRestoreSnapshotId}
        onBackupSnapshot={handleBackupSnapshot}
      />
    </section>
  );
}
