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

type AnalysisTab = "measurements" | "auto-eq" | "auto-ta";

const TABS: Array<{ id: AnalysisTab; label: string }> = [
  { id: "measurements", label: "Measurements" },
  { id: "auto-eq", label: "Auto EQ" },
  { id: "auto-ta", label: "Auto TA" },
];

export function AnalysisScreen({ client }: { client: StudioBackendClient }) {
  const [activeTab, setActiveTab] = useState<AnalysisTab>("measurements");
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
    setActiveTab(TABS[nextIndex].id);
    tabRefs.current[nextIndex]?.focus();
  };

  return (
    <section className="page analysis-page" aria-labelledby="analysis-heading">
      <div className="page-header">
        <p className="eyebrow">
          Offline Analysis · imported/synthetic measurements · zero device
          writes
        </p>
        <h1 id="analysis-heading">Analysis</h1>
        <p className="lede">
          Import measurement CSV/WAV files into session memory, preview bounded
          frequency-response/waveform charts, and compute nominal Auto EQ or
          Auto Time Alignment proposals for explicit review and export. This
          area is completely offline: zero device/simulator reads or writes,
          zero A1/A2 frames, no filesystem, network, audio playback/capture or
          hardware access. No proposal is ever applied, staged or saved to a
          preset.
        </p>
      </div>

      <section className="card analysis-scope-card" aria-label="Analysis scope">
        <div className="tag-row">
          <span className="badge badge-readonly">Offline analysis</span>
          <span className="badge badge-neutral">Zero device writes</span>
          <span className="badge badge-neutral">
            Session-only measurements (not persisted)
          </span>
        </div>
        <ProposalPolicyBadges />
        <p className="muted small">
          Imported measurements and synthetic demo inputs are uncalibrated /
          relative unless explicitly declared, and calibration is never
          auto-marked. Proposal models are nominal or INFERRED; hardware gate
          approval is required before any separate device write path could ever
          exist.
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
            onClick={() => setActiveTab(tab.id)}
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
          {activeTab === "measurements" && tab.id === "measurements" && (
            <MeasurementsPanel
              client={client}
              listState={listState}
              onRefresh={loadMeasurements}
            />
          )}
          {activeTab === "auto-eq" && tab.id === "auto-eq" && (
            <AutoEqPanel client={client} measurements={measurements} />
          )}
          {activeTab === "auto-ta" && tab.id === "auto-ta" && (
            <AutoTaPanel client={client} measurements={measurements} />
          )}
        </div>
      ))}
    </section>
  );
}
