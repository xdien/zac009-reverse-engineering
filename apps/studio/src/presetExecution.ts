/**
 * Pure confirmation-gating and execution-outcome helpers for the explicit
 * simulator apply/restore flows. Kept separate so gating invariants are unit
 * testable without rendering.
 */

import type { ExecutePlanResponse, PlanResponse } from "./api/types";

export type PlanKind = "apply" | "restore";

/**
 * Whether the explicit execution button may be enabled. Requires the exact
 * plan id typed by the operator, matching plan kind, approved plan, matching
 * confirmation value, and no prior execution attempt for this plan. Never
 * treats a default/empty value as confirmation.
 */
export function isPlanConfirmable(
  plan: PlanResponse,
  kind: PlanKind,
  confirmText: string,
  attempted: boolean,
): boolean {
  const trimmed = confirmText.trim();
  return (
    !attempted &&
    plan.planKind === kind &&
    plan.approvedToApply === true &&
    plan.confirmationRequired === true &&
    plan.confirmationValue === plan.planId &&
    trimmed.length > 0 &&
    trimmed === plan.planId
  );
}

/** Successful result values for apply/restore execution. */
export function executionSucceeded(result: string): boolean {
  return result === "applied" || result === "restored";
}

/**
 * Whether the execution may have changed live simulator state. Used to clear
 * now-stale local drafts and to drive truthful result styling.
 */
export function executionMutationObserved(
  response: ExecutePlanResponse,
): boolean {
  return (
    executionSucceeded(response.result) ||
    response.result === "partial" ||
    response.result === "unknown_after_write" ||
    response.writesPerformed ||
    response.stateMutated
  );
}

/** Operator-facing status heading; never labels partial/unknown as success. */
export function executionStatusLabel(result: string): string {
  switch (result) {
    case "applied":
      return "Applied to in-memory simulator";
    case "restored":
      return "Restored in-memory simulator";
    case "partial":
      return "Partial execution — simulator state may be incomplete";
    case "unknown_after_write":
      return "Write outcome UNKNOWN after write attempt";
    case "failed_before_write":
      return "Failed before any write";
    default:
      return `Execution result: ${result}`;
  }
}

/** Short honest explanation for stale-plan structured errors. */
export function stalePlanMessage(errorCode: string, details?: Record<string, unknown>): string | null {
  if (errorCode !== "stale_plan") {
    return null;
  }
  const reason =
    typeof details?.reason === "string" ? details.reason : "unknown";
  switch (reason) {
    case "state_changed":
      return "Simulator state changed after this plan was prepared. The plan cannot be reused; prepare a new dry-run plan.";
    case "predecessor_changed":
      return "The record predecessor changed after planning. The plan cannot be reused; prepare a new dry-run plan.";
    case "expired":
      return "This plan expired before execution. Prepare a new dry-run plan.";
    case "session_mismatch":
      return "This plan belongs to a different simulator session. Prepare a new dry-run plan.";
    default:
      return "This plan is stale and cannot be reused; prepare a new dry-run plan.";
  }
}
