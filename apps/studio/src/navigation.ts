export type ViewId =
  | "connection"
  | "overview"
  | "mixer"
  | "peq"
  | "crossover"
  | "time-alignment"
  | "presets"
  | "diagnostics"
  | "analysis";

export type NavItemKind = "active" | "ready" | "scaffold" | "planned";

export interface NavItem {
  id: ViewId;
  code: string;
  label: string;
  kind: NavItemKind;
}

export const NAV_ITEMS: NavItem[] = [
  { id: "connection", code: "01", label: "Connection", kind: "active" },
  { id: "overview", code: "02", label: "Overview", kind: "ready" },
  { id: "mixer", code: "03", label: "Mixer", kind: "ready" },
  { id: "peq", code: "04", label: "PEQ", kind: "ready" },
  { id: "crossover", code: "05", label: "Crossover", kind: "ready" },
  { id: "time-alignment", code: "06", label: "Time Alignment", kind: "ready" },
  { id: "presets", code: "07", label: "Presets", kind: "ready" },
  { id: "diagnostics", code: "08", label: "Diagnostics", kind: "ready" },
  { id: "analysis", code: "09", label: "Analysis", kind: "ready" },
];

export const NAV_TAG_LABELS: Record<NavItemKind, string> = {
  active: "Active",
  ready: "Ready",
  scaffold: "Scaffold",
  planned: "Planned",
};
