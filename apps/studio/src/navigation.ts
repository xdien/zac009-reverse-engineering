export type ViewId =
  | "connection"
  | "overview"
  | "mixer"
  | "peq"
  | "crossover"
  | "time-alignment"
  | "presets"
  | "diagnostics";

export type PlaceholderViewId = Extract<ViewId, "presets">;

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
  { id: "presets", code: "07", label: "Presets", kind: "planned" },
  { id: "diagnostics", code: "08", label: "Diagnostics", kind: "scaffold" },
];

export const NAV_TAG_LABELS: Record<NavItemKind, string> = {
  active: "Active",
  ready: "Ready",
  scaffold: "Scaffold",
  planned: "Planned",
};

export interface PlaceholderCopy {
  title: string;
  phase: string;
  description: string;
  bullets: string[];
}

export const PLACEHOLDER_COPY: Record<PlaceholderViewId, PlaceholderCopy> = {
  presets: {
    title: "Presets",
    phase: "Roadmap Phase 3 · feature slice 7",
    description:
      "Planned local versioned preset save/load/compare with explicit apply and verified restore later.",
    bullets: [
      "Versioned portable preset format carrying raw snapshot, typed fields and device firmware/mode identity.",
      "Atomic local file writes, no secrets; opening a preset is preview only.",
      "Apply and restore are separate explicit operations and are not implemented in this read-only scaffold.",
    ],
  },
};
