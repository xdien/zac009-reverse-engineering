/**
 * App-level in-memory draft + stage-contribution store.
 *
 * Drafts for PEQ, Mixer routing, Crossover and Time Alignment live only in
 * React memory for the app session. This provider lifts the existing
 * per-channel local drafts (`useChannelDrafts` undo/reset semantics are
 * preserved) so the Presets screen can stage them for an explicit dry-run plan.
 * Nothing here persists to localStorage/disk or invokes a backend command.
 */

import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import type { CrossoverDraft } from "./crossover";
import type { ChannelDraftControls } from "./draftHistory";
import { useChannelDrafts } from "./draftHistory";
import {
  DRAFT_CHANNELS,
  type PeqChannelDraft,
  type StageContribution,
  type StageContributions,
  type TimeRawDraft,
} from "./presetStaging";
import type { RoutingDraft } from "./routing";

export interface StudioDraftControls {
  peq: ChannelDraftControls<PeqChannelDraft>;
  routing: ChannelDraftControls<RoutingDraft>;
  crossover: ChannelDraftControls<CrossoverDraft>;
  time: ChannelDraftControls<TimeRawDraft>;
  contributions: StageContributions;
  setContribution: (
    channel: string,
    kind: StageContribution["kind"],
    contribution: StageContribution | null,
  ) => void;
  /** Reset all local drafts and staged contributions for one channel. */
  clearChannel: (channel: string) => void;
  /** Reset all local drafts and staged contributions for every channel. */
  clearAll: () => void;
}

const StudioDraftContext = createContext<StudioDraftControls | null>(null);

function contributionEquals(
  a: StageContribution | undefined,
  b: StageContribution,
): boolean {
  if (!a) {
    return false;
  }
  return (
    a.kind === b.kind &&
    a.dirty === b.dirty &&
    a.valid === b.valid &&
    a.errors.length === b.errors.length &&
    a.errors.every((value, index) => value === b.errors[index]) &&
    a.summaries.length === b.summaries.length &&
    a.summaries.every((value, index) => value === b.summaries[index]) &&
    JSON.stringify(a.changes) === JSON.stringify(b.changes)
  );
}

export function StudioDraftProvider({ children }: { children: ReactNode }) {
  const peq = useChannelDrafts<PeqChannelDraft>();
  const routing = useChannelDrafts<RoutingDraft>();
  const crossover = useChannelDrafts<CrossoverDraft>();
  const time = useChannelDrafts<TimeRawDraft>();
  const [contributions, setContributions] = useState<StageContributions>({});

  const setContribution = useCallback<StudioDraftControls["setContribution"]>(
    (channel, kind, contribution) => {
      setContributions((current) => {
        const perChannel = current[channel] ?? {};
        const existing = perChannel[kind];
        if (contribution === null) {
          if (!existing) {
            return current;
          }
          const nextPerChannel = { ...perChannel };
          delete nextPerChannel[kind];
          if (Object.keys(nextPerChannel).length === 0) {
            const next = { ...current };
            delete next[channel];
            return next;
          }
          return { ...current, [channel]: nextPerChannel };
        }
        if (contributionEquals(existing, contribution)) {
          return current;
        }
        return {
          ...current,
          [channel]: { ...perChannel, [kind]: contribution },
        };
      });
    },
    [],
  );

  const clearChannel = useCallback(
    (channel: string) => {
      peq.reset(channel);
      routing.reset(channel);
      crossover.reset(channel);
      time.reset(channel);
      setContributions((current) => {
        if (!(channel in current)) {
          return current;
        }
        const next = { ...current };
        delete next[channel];
        return next;
      });
    },
    [peq, routing, crossover, time],
  );

  const clearAll = useCallback(() => {
    for (const channel of DRAFT_CHANNELS) {
      peq.reset(channel);
      routing.reset(channel);
      crossover.reset(channel);
      time.reset(channel);
    }
    setContributions({});
  }, [peq, routing, crossover, time]);

  const value = useMemo<StudioDraftControls>(
    () => ({
      peq,
      routing,
      crossover,
      time,
      contributions,
      setContribution,
      clearChannel,
      clearAll,
    }),
    [
      peq,
      routing,
      crossover,
      time,
      contributions,
      setContribution,
      clearChannel,
      clearAll,
    ],
  );

  return (
    <StudioDraftContext.Provider value={value}>
      {children}
    </StudioDraftContext.Provider>
  );
}

/**
 * Access the shared draft store. Editor screens rendered standalone (unit
 * tests) fall back to screen-local in-memory drafts with no shared staging;
 * the real app is always wrapped in `StudioDraftProvider`.
 */
export function useStudioDrafts(): StudioDraftControls {
  const context = useContext(StudioDraftContext);
  const peq = useChannelDrafts<PeqChannelDraft>();
  const routing = useChannelDrafts<RoutingDraft>();
  const crossover = useChannelDrafts<CrossoverDraft>();
  const time = useChannelDrafts<TimeRawDraft>();
  const [contributions, setContributions] = useState<StageContributions>({});

  const setContribution = useCallback<StudioDraftControls["setContribution"]>(
    (channel, kind, contribution) => {
      setContributions((current) => {
        const perChannel = current[channel] ?? {};
        const existing = perChannel[kind];
        if (contribution === null) {
          if (!existing) {
            return current;
          }
          const nextPerChannel = { ...perChannel };
          delete nextPerChannel[kind];
          if (Object.keys(nextPerChannel).length === 0) {
            const next = { ...current };
            delete next[channel];
            return next;
          }
          return { ...current, [channel]: nextPerChannel };
        }
        if (contributionEquals(existing, contribution)) {
          return current;
        }
        return {
          ...current,
          [channel]: { ...perChannel, [kind]: contribution },
        };
      });
    },
    [],
  );

  const clearChannel = useCallback(
    (channel: string) => {
      peq.reset(channel);
      routing.reset(channel);
      crossover.reset(channel);
      time.reset(channel);
      setContributions((current) => {
        if (!(channel in current)) {
          return current;
        }
        const next = { ...current };
        delete next[channel];
        return next;
      });
    },
    [peq, routing, crossover, time],
  );

  const clearAll = useCallback(() => {
    for (const channel of DRAFT_CHANNELS) {
      peq.reset(channel);
      routing.reset(channel);
      crossover.reset(channel);
      time.reset(channel);
    }
    setContributions({});
  }, [peq, routing, crossover, time]);

  const fallback = useMemo<StudioDraftControls>(
    () => ({
      peq,
      routing,
      crossover,
      time,
      contributions,
      setContribution,
      clearChannel,
      clearAll,
    }),
    [
      peq,
      routing,
      crossover,
      time,
      contributions,
      setContribution,
      clearChannel,
      clearAll,
    ],
  );

  return context ?? fallback;
}
