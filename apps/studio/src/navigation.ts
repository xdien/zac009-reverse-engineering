export type ViewId =
  | "connection"
  | "overview"
  | "mixer"
  | "peq"
  | "crossover"
  | "time-alignment"
  | "presets"
  | "diagnostics";

export type PlaceholderViewId = Exclude<ViewId, "connection" | "diagnostics">;

export interface NavItem {
  id: ViewId;
  code: string;
  label: string;
  kind: "live" | "scaffold" | "planned";
}

export const NAV_ITEMS: NavItem[] = [
  { id: "connection", code: "01", label: "Connection", kind: "live" },
  { id: "overview", code: "02", label: "Overview", kind: "planned" },
  { id: "mixer", code: "03", label: "Mixer", kind: "planned" },
  { id: "peq", code: "04", label: "PEQ", kind: "planned" },
  { id: "crossover", code: "05", label: "Crossover", kind: "planned" },
  { id: "time-alignment", code: "06", label: "Time Alignment", kind: "planned" },
  { id: "presets", code: "07", label: "Presets", kind: "planned" },
  { id: "diagnostics", code: "08", label: "Diagnostics", kind: "scaffold" },
];

export interface PlaceholderCopy {
  title: string;
  phase: string;
  description: string;
  bullets: string[];
}

export const PLACEHOLDER_COPY: Record<PlaceholderViewId, PlaceholderCopy> = {
  overview: {
    title: "Overview",
    phase: "Roadmap Phase 3 · feature slice 2",
    description:
      "Planned read-only overview of outputs H1–H10 using typed backend reads with explicit evidence classes.",
    bullets: [
      "Per-output gain, mute/enable evidence, polarity and delay values from typed reads.",
      "User-defined names/roles as local metadata only, never written to the device implicitly.",
      "Unknown and unsupported fields shown as raw/read-only rather than guessed controls.",
    ],
  },
  mixer: {
    title: "Mixer",
    phase: "Roadmap Phase 3 · feature slice 3",
    description:
      "Planned routing matrix view with current and proposed states once draft/apply policy exists.",
    bullets: [
      "Eight-lane routing matrix with verified lane modes and unverified lane-side hypotheses labeled.",
      "No implicit changes to other channels; drafts remain explicit and local.",
    ],
  },
  peq: {
    title: "PEQ",
    phase: "Roadmap Phase 3 · feature slice 4",
    description:
      "Planned per-output 31-slot parametric EQ editor with a nominal modeled response view.",
    bullets: [
      "Log-frequency axis, per-band numeric controls and modeled response labeled nominal, not measured.",
      "Unknown/padding bytes preserved; evidence and runtime-tested scope visible per band.",
      "Draft edits and undo are local only until an explicit, separately reviewed apply flow exists.",
    ],
  },
  crossover: {
    title: "Crossover",
    phase: "Roadmap Phase 3 · feature slice 5",
    description:
      "Planned HPF/LPF view limited to supported frequency fields; type and slope controls stay disabled.",
    bullets: [
      "Type/slope/filter-code bytes are UNKNOWN or INFERRED for ZAC-009 and are not exposed as writable controls.",
      "Predicted response is shown only where a documented model exists; no guessed curves.",
    ],
  },
  "time-alignment": {
    title: "Time Alignment",
    phase: "Roadmap Phase 3 · feature slice 6",
    description:
      "Planned distance/delay calculator with transparent speed-of-sound assumptions and explicit refusal of out-of-policy values.",
    bullets: [
      "Proposed delay = (max distance − speaker distance) / speed of sound with configurable temperature/reference.",
      "DCP680 formatter hypothesis and provisional 48 kHz encoding remain visibly separate.",
      "Out-of-policy values are shown and refused, never silently clamped.",
    ],
  },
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
