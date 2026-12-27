/**
 * Minimal local-draft history keyed by channel.
 *
 * Drafts live only in component memory: no backend command is invoked, no
 * localStorage/disk persistence is used and nothing is written to a device.
 */

import { useCallback, useRef, useState } from "react";

export interface DraftEntry<T> {
  current: T;
  history: T[];
}

export type DraftEntryMap<T> = Record<string, DraftEntry<T>>;

const MAX_HISTORY = 50;

export interface DraftEditHint {
  /** Field/session key; consecutive updates with the same key coalesce. */
  key: string;
  /** Force a new undo step (for example when a numeric input is cleared). */
  newSession?: boolean;
}

export interface ChannelDraftControls<T> {
  entries: DraftEntryMap<T>;
  setDraft: (
    channel: string,
    next: T,
    base?: T,
    edit?: DraftEditHint,
  ) => void;
  undo: (channel: string) => void;
  reset: (channel: string) => void;
}

/** React hook returning per-channel draft entries with local undo/reset. */
export function useChannelDrafts<T>(): ChannelDraftControls<T> {
  const [entries, setEntries] = useState<DraftEntryMap<T>>({});
  const lastKeyRef = useRef<Record<string, string | undefined>>({});

  const setDraft = useCallback(
    (channel: string, next: T, base?: T, edit?: DraftEditHint) => {
      setEntries((current) => {
        const existing = current[channel];
        const coalesce =
          existing !== undefined &&
          edit !== undefined &&
          !edit.newSession &&
          lastKeyRef.current[channel] === edit.key;
        if (coalesce && existing) {
          return {
            ...current,
            [channel]: { current: next, history: existing.history },
          };
        }
        const history = existing
          ? [...existing.history, existing.current].slice(-MAX_HISTORY)
          : base !== undefined
            ? [base]
            : [];
        lastKeyRef.current[channel] = edit?.key;
        return {
          ...current,
          [channel]: { current: next, history },
        };
      });
    },
    [],
  );

  const undo = useCallback((channel: string) => {
    setEntries((current) => {
      const existing = current[channel];
      if (!existing || existing.history.length === 0) {
        return current;
      }
      const history = existing.history.slice(0, -1);
      const previous = existing.history[existing.history.length - 1];
      if (previous === undefined) {
        return current;
      }
      lastKeyRef.current[channel] = undefined;
      return {
        ...current,
        [channel]: { current: previous, history },
      };
    });
  }, []);

  const reset = useCallback((channel: string) => {
    setEntries((current) => {
      if (!(channel in current)) {
        return current;
      }
      const next = { ...current };
      delete next[channel];
      lastKeyRef.current[channel] = undefined;
      return next;
    });
  }, []);

  return { entries, setDraft, undo, reset };
}
