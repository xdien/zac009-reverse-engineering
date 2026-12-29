/**
 * Lifecycle invalidation wiring (P5-02).
 *
 * Mobile shells can freeze/kill the webview while the app is backgrounded,
 * and a confirm dialog left open across a suspend must never execute
 * against changed session state. This module centralizes the fail-closed
 * behavior:
 *
 * - `hidden` / `pagehide` / window `blur` while hidden invalidate every
 *   pending dry-run plan: the Rust backend bumps its lifecycle generation
 *   (`studio_lifecycle_invalidate`) so stale executes return `stale_plan`
 *   with zero writes, and local confirmation state is cleared via the
 *   `onInvalidate` callback (ApplyFlow/RestoreFlow also bump their request
 *   token so in-flight plan responses are ignored).
 * - `visibilitychange` to visible / window `focus` after an invalidation
 *   reloads read-only state via `onResume`; nothing is ever replayed.
 *
 * Drafts stay in memory (local-only, zero-write) but never auto-stage or
 * auto-plan on resume.
 */

import { useEffect, useRef } from "react";
import type { LifecycleInvalidateReason } from "./api/types";

export interface LifecycleHandlers {
  /** Called once per invalidation with the trigger reason. */
  onInvalidate: (reason: LifecycleInvalidateReason) => void;
  /** Called when the app returns to foreground after an invalidation. */
  onResume?: () => void;
  /** Fire-and-forget backend invalidation; local clearing must not wait. */
  invalidateBackend?: (reason: LifecycleInvalidateReason) => void;
}

/**
 * Subscribe to visibility/page lifecycle events for the app lifetime.
 * Returns nothing; listeners are removed on unmount.
 */
export function useLifecycleInvalidation(handlers: LifecycleHandlers): void {
  const handlersRef = useRef(handlers);
  handlersRef.current = handlers;
  const invalidatedRef = useRef(false);

  useEffect(() => {
    const invalidate = (reason: LifecycleInvalidateReason) => {
      invalidatedRef.current = true;
      try {
        handlersRef.current.invalidateBackend?.(reason);
      } catch {
        // Backend unreachable (disconnect): local clearing still applies.
      }
      handlersRef.current.onInvalidate(reason);
    };

    const resume = () => {
      if (!invalidatedRef.current) {
        return;
      }
      invalidatedRef.current = false;
      handlersRef.current.onResume?.();
    };

    const onVisibilityChange = () => {
      if (document.visibilityState === "hidden") {
        invalidate("hidden");
      } else if (document.visibilityState === "visible") {
        resume();
      }
    };
    const onPageHide = () => invalidate("pagehide");
    const onBlur = () => {
      if (document.visibilityState === "hidden") {
        invalidate("blur");
      }
    };
    const onFocus = () => resume();

    document.addEventListener("visibilitychange", onVisibilityChange);
    window.addEventListener("pagehide", onPageHide);
    window.addEventListener("blur", onBlur);
    window.addEventListener("focus", onFocus);
    return () => {
      document.removeEventListener("visibilitychange", onVisibilityChange);
      window.removeEventListener("pagehide", onPageHide);
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("focus", onFocus);
    };
  }, []);
}
