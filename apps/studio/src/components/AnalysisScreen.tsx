import { useCallback, useEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import {
  normalizeStudioError,
  type LoadState,
  type StudioBackendClient,
} from "../api/client";
import type { MeasurementListResponse } from "../api/types";
import { ProposalPolicyBadges } from "./analysis/AnalysisShared";
import { AutoEqPanel } from "./analysis/AutoEqPanel";
import { AutoTaPanel } from "./analysis/AutoTaPanel";
import { MeasurementsPanel } from "./analysis/MeasurementsPanel";
import { SectionJump } from "./SectionJump";

type AnalysisTab = "measurements" | "auto-eq" | "auto-ta";

const TABS: Array<{ id: AnalysisTab; label: string }> = [
  { id: "measurements", label: "Measurements" },
  { id: "auto-eq", label: "Auto EQ" },
  { id: "auto-ta", label: "Auto TA" },
];

export function AnalysisScreen({ client }: { client: StudioBackendClient }) {
  const [activeTab, setActiveTab] = useState<AnalysisTab>("measurements");
  const [mountedTabs, setMountedTabs] = useState<Record<AnalysisTab, boolean>>({
    measurements: true,
    "auto-eq": false,
    "auto-ta": false,
  });
  const activateTab = (tab: AnalysisTab) => {
    setActiveTab(tab);
    setMountedTabs((current) =>
      current[tab] ? current : { ...current, [tab]: true },
    );
  };
  const [listState, setListState] = useState<
    LoadState<MeasurementListResponse>
  >({ status: "loading" });
  const listSeqRef = useRef(0);
  const tabRefs = useRef<Array<HTMLButtonElement | null>>([]);

  const loadMeasurements = useCallback(() => {
    const seq = ++listSeqRef.current;
    setListState({ status: "loading" });
    void client.measurementList().then(
      (data) => {
        if (seq !== listSeqRef.current) {
          return;
        }
        setListState({ status: "ready", data });
      },
      (error: unknown) => {
        if (seq !== listSeqRef.current) {
          return;
        }
        setListState({
          status: "error",
          error: normalizeStudioError(error),
        });
      },
    );
  }, [client]);

  useEffect(() => {
    loadMeasurements();
  }, [loadMeasurements]);

  useEffect(
    () => () => {
      listSeqRef.current += 1;
    },
    [],
  );

  const measurements =
    listState.status === "ready" ? listState.data.measurements : [];

  const onTabKeyDown = (
    event: KeyboardEvent<HTMLButtonElement>,
    index: number,
  ) => {
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) {
      return;
    }
    event.preventDefault();
    const nextIndex =
      event.key === "Home"
        ? 0
        : event.key === "End"
          ? TABS.length - 1
          : event.key === "ArrowRight"
            ? (index + 1) % TABS.length
            : (index - 1 + TABS.length) % TABS.length;
    activateTab(TABS[nextIndex].id);
    tabRefs.current[nextIndex]?.focus();
  };

  return (
    <section className="page analysis-page" aria-labelledby="analysis-heading">
      <div className="page-header">
        <p className="eyebrow">
          Offline Analysis · imported/synthetic measurements · zero
          device/simulator reads or writes by analysis commands
        </p>
        <h1 id="analysis-heading">Analysis</h1>
        <p className="lede">
          Import measurement CSV/WAV files into session memory, preview bounded
          frequency-response/waveform charts, and compute nominal Auto EQ or
          Auto Time Alignment proposals for explicit review and export.
          Analysis commands perform zero device/simulator reads or writes, zero
          A1/A2 frames, and no backend filesystem, network, audio
          playback/capture or hardware access. Imported CSV/WAV files are read
          locally in the browser renderer (FileReader/file picker) and exports
          use browser Copy/Download only (the browser may save a downloaded
          file where you choose). Analysis runs in memory/session-only; no
          proposal is ever applied, staged or saved to a preset.
        </p>
      </div>

      <SectionJump
        links={TABS.map((tab) => ({
          href: `#analysis-panel-${tab.id}`,
          label: tab.label,
        }))}
        label="Jump to analysis section"
      />

      <section className="card analysis-scope-card" aria-label="Analysis scope">
        <div className="tag-row">
          <span className="badge badge-readonly">Analysis commands offline</span>
          <span className="badge badge-neutral">
            Zero device/simulator reads or writes
          </span>
          <span className="badge badge-neutral">
            Session-only measurements (not persisted)
          </span>
        </div>
        <ProposalPolicyBadges />
        <p className="muted small">
          <strong>SPL calibration validation is not implemented in this
          offline build;</strong> imported measurements and proposals are
          treated as uncalibrated relative dB (<code>calibratedSpl: false</code>,{" "}
          <code>calibrationValidated: false</code>). Proposal models are nominal
          or INFERRED; hardware gate approval is required before any separate
          device write path could ever exist.
        </p>
      </section>

      <div className="analysis-tabs" role="tablist" aria-label="Analysis sections">
        {TABS.map((tab, index) => (
          <button
            key={tab.id}
            ref={(element) => {
              tabRefs.current[index] = element;
            }}
            id={`analysis-tab-${tab.id}`}
            type="button"
            role="tab"
            className="analysis-tab"
            aria-selected={activeTab === tab.id}
            aria-controls={`analysis-panel-${tab.id}`}
            tabIndex={activeTab === tab.id ? 0 : -1}
            onClick={() => activateTab(tab.id)}
            onKeyDown={(event) => onTabKeyDown(event, index)}
          >
            {tab.label}
          </button>
        ))}
      </div>

      {TABS.map((tab) => (
        <div
          key={tab.id}
          id={`analysis-panel-${tab.id}`}
          role="tabpanel"
          aria-labelledby={`analysis-tab-${tab.id}`}
          tabIndex={0}
          hidden={activeTab !== tab.id}
          className="analysis-tabpanel"
        >
          {tab.id === "measurements" && mountedTabs.measurements && (
            <MeasurementsPanel
              client={client}
              listState={listState}
              onRefresh={loadMeasurements}
            />
          )}
          {tab.id === "auto-eq" && mountedTabs["auto-eq"] && (
            <AutoEqPanel client={client} measurements={measurements} />
          )}
          {tab.id === "auto-ta" && mountedTabs["auto-ta"] && (
            <AutoTaPanel client={client} measurements={measurements} />
          )}
        </div>
      ))}
    </section>
  );
}
