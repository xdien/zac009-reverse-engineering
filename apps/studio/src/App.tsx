import { useCallback, useEffect, useRef, useState } from "react";
import {
  normalizeStudioError,
  tauriStudioClient,
  type LoadState,
  type StudioBackendClient,
} from "./api/client";
import type { ConnectionResponse } from "./api/types";
import { AnalysisScreen } from "./components/AnalysisScreen";
import { BrandMark } from "./components/BrandMark";
import { ConnectionScreen } from "./components/ConnectionScreen";
import { CrossoverScreen } from "./components/CrossoverScreen";
import { DiagnosticsScreen } from "./components/DiagnosticsScreen";
import { MixerScreen } from "./components/MixerScreen";
import { OverviewScreen } from "./components/OverviewScreen";
import { PEQScreen } from "./components/PEQScreen";
import { PresetsScreen } from "./components/PresetsScreen";
import { TimeAlignmentScreen } from "./components/TimeAlignmentScreen";
import {
  NAV_ITEMS,
  NAV_TAG_LABELS,
  type ViewId,
} from "./navigation";
import { useLifecycleInvalidation } from "./lifecycle";
import { StudioDraftProvider } from "./studioDraftStore";

export interface AppProps {
  client?: StudioBackendClient;
}

export function App({ client = tauriStudioClient }: AppProps) {
  const [activeView, setActiveView] = useState<ViewId>("connection");
  const [connection, setConnection] = useState<LoadState<ConnectionResponse>>({
    status: "loading",
  });
  const [announcement, setAnnouncement] = useState("");
  const [lifecycleNotice, setLifecycleNotice] = useState("");
  const mainRef = useRef<HTMLElement | null>(null);
  const firstViewRef = useRef(true);

  const loadConnection = useCallback(() => {
    setConnection({ status: "loading" });
    void client.connection().then(
      (data) => setConnection({ status: "ready", data }),
      (error: unknown) =>
        setConnection({ status: "error", error: normalizeStudioError(error) }),
    );
  }, [client]);

  useEffect(() => {
    loadConnection();
  }, [loadConnection]);

  // P5-02 lifecycle safety: on hidden/pagehide the backend invalidates
  // every pending plan and ApplyFlow/RestoreFlow clear their confirmations;
  // on resume only read-only state reloads — nothing is replayed.
  useLifecycleInvalidation({
    onInvalidate: (reason) => {
      setLifecycleNotice(
        `App ${reason === "pagehide" ? "was hidden" : "hidden"}: pending plans invalidated. Review a new dry-run plan before executing.`,
      );
    },
    onResume: () => {
      loadConnection();
    },
    invalidateBackend: (reason) => {
      void client.lifecycleInvalidate?.({ reason }).catch(() => undefined);
    },
  });

  useEffect(() => {
    if (firstViewRef.current) {
      firstViewRef.current = false;
      return;
    }
    const item = NAV_ITEMS.find((navItem) => navItem.id === activeView);
    const label = item?.label ?? activeView;
    setAnnouncement(
      activeView === "presets"
        ? `Navigated to ${label}. Device reads stay read-only; simulator writes require explicit confirmation.`
        : activeView === "analysis"
          ? `Navigated to ${label}. Offline analysis commands perform zero device/simulator reads or writes; proposal-only outputs.`
          : `Navigated to ${label}. Device reads remain read-only; no write command runs on this screen.`,
    );
    mainRef.current?.focus();
  }, [activeView]);

  let content;
  if (activeView === "connection") {
    content = (
      <ConnectionScreen
        state={connection}
        onRetry={loadConnection}
        onOpenDiagnostics={() => setActiveView("diagnostics")}
      />
    );
  } else if (activeView === "overview") {
    content = <OverviewScreen client={client} />;
  } else if (activeView === "mixer") {
    content = <MixerScreen client={client} />;
  } else if (activeView === "peq") {
    content = <PEQScreen client={client} />;
  } else if (activeView === "crossover") {
    content = <CrossoverScreen client={client} />;
  } else if (activeView === "time-alignment") {
    content = <TimeAlignmentScreen client={client} />;
  } else if (activeView === "diagnostics") {
    content = <DiagnosticsScreen client={client} />;
  } else if (activeView === "presets") {
    content = <PresetsScreen client={client} />;
  } else if (activeView === "analysis") {
    content = <AnalysisScreen client={client} />;
  } else {
    content = <OverviewScreen client={client} />;
  }

  return (
    <StudioDraftProvider>
      <div className="app-shell">
        <a
          className="skip-link"
          href="#main-content"
          onClick={(event) => {
            event.preventDefault();
            mainRef.current?.focus();
          }}
        >
          Skip to main content
        </a>
        <header className="app-header">
          <div className="brand">
            <BrandMark />
            <div className="brand-text">
              <p className="brand-name">ZAC Studio</p>
              <p className="brand-sub">ZAC-009 · MLPH-EV1.03 · local-first tuning</p>
            </div>
          </div>
          <div className="header-status" aria-label="Session status">
            {connection.status === "ready" && (
              <>
                <span className="badge badge-sim">Offline Demo · Simulator</span>
                {activeView === "analysis" ? (
                  <>
                    <span className="badge badge-readonly">
                      Analysis commands: zero device/simulator I/O
                    </span>
                    <span className="badge badge-neutral">
                      Other screens: device reads read-only
                    </span>
                  </>
                ) : (
                  <>
                    <span className="badge badge-readonly">
                      Device reads: read-only
                    </span>
                    {activeView === "presets" && (
                      <span className="badge badge-neutral">
                        Simulator writes: explicit confirm
                      </span>
                    )}
                  </>
                )}
              </>
            )}
            {connection.status === "loading" && (
              <span className="badge badge-sim">Opening Simulator</span>
            )}
            {connection.status === "error" && (
              <span className="badge badge-danger">Simulator Unavailable</span>
            )}
          </div>
        </header>

        <nav className="sidebar" aria-label="Studio sections">
          <p className="nav-group-title">Workspace</p>
          <ul className="nav-list">
            {NAV_ITEMS.map((item) => (
              <li key={item.id}>
                <button
                  type="button"
                  className="nav-button"
                  aria-current={activeView === item.id ? "page" : undefined}
                  onClick={() => setActiveView(item.id)}
                >
                  <span className="nav-code">{item.code}</span>
                  <span className="nav-label">{item.label}</span>
                  <span className={`nav-tag nav-tag--${item.kind}`}>
                    {NAV_TAG_LABELS[item.kind]}
                  </span>
                </button>
              </li>
            ))}
          </ul>
          <div className="sidebar-note">
            <p className="nav-group-title">Phase 3–4 · offline &amp; simulator</p>
            <p>
              Local drafts &amp; presets · explicit confirmed simulator plans ·
              offline Analysis proposals only · no hardware access · H1/H2
              unauthorized.
            </p>
          </div>
        </nav>

        <p
          id="view-announcement"
          className="visually-hidden"
          aria-live="polite"
          aria-atomic="true"
        >
          {announcement}
        </p>

        <main id="main-content" className="main" tabIndex={-1} ref={mainRef}>
          {lifecycleNotice && (
            <p className="lifecycle-notice" role="status">
              {lifecycleNotice}
            </p>
          )}
          {content}
        </main>
      </div>
    </StudioDraftProvider>
  );
}
