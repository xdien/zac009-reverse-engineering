import { useCallback, useEffect, useState } from "react";
import {
  normalizeStudioError,
  tauriStudioClient,
  type LoadState,
  type StudioClient,
} from "./api/client";
import type { ConnectionResponse } from "./api/types";
import { BrandMark } from "./components/BrandMark";
import { ConnectionScreen } from "./components/ConnectionScreen";
import { CrossoverScreen } from "./components/CrossoverScreen";
import { DiagnosticsScreen } from "./components/DiagnosticsScreen";
import { MixerScreen } from "./components/MixerScreen";
import { OverviewScreen } from "./components/OverviewScreen";
import { PEQScreen } from "./components/PEQScreen";
import { PlaceholderScreen } from "./components/PlaceholderScreen";
import { TimeAlignmentScreen } from "./components/TimeAlignmentScreen";
import {
  NAV_ITEMS,
  NAV_TAG_LABELS,
  PLACEHOLDER_COPY,
  type ViewId,
} from "./navigation";

export interface AppProps {
  client?: StudioClient;
}

export function App({ client = tauriStudioClient }: AppProps) {
  const [activeView, setActiveView] = useState<ViewId>("connection");
  const [connection, setConnection] = useState<LoadState<ConnectionResponse>>({
    status: "loading",
  });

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
  } else {
    const item = NAV_ITEMS.find((navItem) => navItem.id === activeView);
    content = item ? (
      <PlaceholderScreen
        item={item}
        copy={PLACEHOLDER_COPY.presets}
        onBack={() => setActiveView("connection")}
      />
    ) : (
      <PlaceholderScreen
        item={{
          id: activeView,
          code: "--",
          label: activeView,
          kind: "planned",
        }}
        copy={PLACEHOLDER_COPY.presets}
        onBack={() => setActiveView("connection")}
      />
    );
  }

  return (
    <div className="app-shell">
      <a className="skip-link" href="#main-content">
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
              <span className="badge badge-readonly">Read-only</span>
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
          <p className="nav-group-title">Phase 3 · read-only simulator</p>
          <p>
            Simulator-only · read-only · local drafts only · no hardware access ·
            H1/H2 unauthorized.
          </p>
        </div>
      </nav>

      <main id="main-content" className="main" tabIndex={-1}>
        {content}
      </main>
    </div>
  );
}
