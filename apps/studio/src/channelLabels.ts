/**
 * Local-only channel label/role metadata.
 *
 * These labels live in the local browser profile (localStorage) and are UI
 * metadata only: they are never sent to the backend, never mapped to protocol
 * writes and never written to a device.
 */

export interface LocalChannelLabel {
  name: string;
  role: string;
}

export type ChannelLabelMap = Record<string, LocalChannelLabel>;

export const CHANNEL_LABELS_STORAGE_KEY = "zac-studio.channel-labels.v1";
export const CHANNEL_LABEL_MAX_LENGTH = 80;

const CHANNEL_KEY_PATTERN = /^H([1-9]|10)$/;

function defaultStorage(): Storage | null {
  try {
    if (typeof window === "undefined") {
      return null;
    }
    return window.localStorage;
  } catch {
    return null;
  }
}

function cleanLabel(value: unknown): LocalChannelLabel | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return null;
  }
  const entry = value as Record<string, unknown>;
  const name = typeof entry.name === "string" ? entry.name : "";
  const role = typeof entry.role === "string" ? entry.role : "";
  if (name.length === 0 && role.length === 0) {
    return null;
  }
  return {
    name: name.slice(0, CHANNEL_LABEL_MAX_LENGTH),
    role: role.slice(0, CHANNEL_LABEL_MAX_LENGTH),
  };
}

/** Load validated local channel labels; malformed storage is ignored safely. */
export function loadChannelLabels(
  storage: Storage | null = defaultStorage(),
): ChannelLabelMap {
  if (!storage) {
    return {};
  }
  try {
    const raw = storage.getItem(CHANNEL_LABELS_STORAGE_KEY);
    if (!raw) {
      return {};
    }
    const parsed: unknown = JSON.parse(raw);
    if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
      return {};
    }
    const labels: ChannelLabelMap = {};
    for (const [channel, value] of Object.entries(
      parsed as Record<string, unknown>,
    )) {
      if (!CHANNEL_KEY_PATTERN.test(channel)) {
        continue;
      }
      const cleaned = cleanLabel(value);
      if (cleaned) {
        labels[channel] = cleaned;
      }
    }
    return labels;
  } catch {
    return {};
  }
}

/** Persist local channel labels to the local browser profile only. */
export function saveChannelLabels(
  labels: ChannelLabelMap,
  storage: Storage | null = defaultStorage(),
): void {
  if (!storage) {
    return;
  }
  try {
    const cleaned: ChannelLabelMap = {};
    for (const [channel, label] of Object.entries(labels)) {
      if (!CHANNEL_KEY_PATTERN.test(channel)) {
        continue;
      }
      const entry = cleanLabel(label);
      if (entry) {
        cleaned[channel] = entry;
      }
    }
    storage.setItem(CHANNEL_LABELS_STORAGE_KEY, JSON.stringify(cleaned));
  } catch {
    // localStorage may be unavailable or full; labels stay in memory only.
  }
}
