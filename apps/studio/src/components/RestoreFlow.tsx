import { useEffect, useRef, useState } from "react";
import { normalizeStudioError, type StudioWriteClient } from "../api/client";
import type {
  ExecutePlanResponse,
  PlanResponse,
  StudioError,
} from "../api/types";
import {
  executionMutationObserved,
  isPlanConfirmable,
  stalePlanMessage,
} from "../presetExecution";
import { useStudioDrafts } from "../studioDraftStore";
import { ExecutionResult } from "./ExecutionResult";
import { PlanReview } from "./PlanReview";
import { HashValue, StudioErrorPanel, type KnownSnapshot } from "./PresetShared";

type RestorePlanState =
  | { status: "idle" }
  | { status: "planning" }
  | { status: "ready"; plan: PlanResponse }
  | { status: "error"; error: StudioError };

type RestoreExecuteState =
  | { status: "idle" }
  | { status: "executing" }
  | { status: "ready"; data: ExecutePlanResponse }
  | { status: "error"; error: StudioError };

export function RestoreFlow({
  client,
  snapshotOptions,
  snapshotId,
  onSnapshotChange,
  onBackupSnapshot,
}: {
  client: StudioWriteClient;
  snapshotOptions: readonly KnownSnapshot[];
  snapshotId: string;
  onSnapshotChange: (snapshotId: string) => void;
  onBackupSnapshot: (snapshotId: string) => void;
}) {
  const { clearAll } = useStudioDrafts();
  const [planState, setPlanState] = useState<RestorePlanState>({
    status: "idle",
  });
  const [executeState, setExecuteState] = useState<RestoreExecuteState>({
    status: "idle",
  });
  const [confirmText, setConfirmText] = useState("");
  const [attempted, setAttempted] = useState(false);
  const planRequestRef = useRef(0);
  const executeRequestRef = useRef(0);
  const snapshotIdRef = useRef(snapshotId);

  const resetRestorePlan = () => {
    planRequestRef.current += 1;
    executeRequestRef.current += 1;
    setPlanState({ status: "idle" });
    setExecuteState({ status: "idle" });
    setConfirmText("");
    setAttempted(false);
  };

  useEffect(
    () => () => {
      planRequestRef.current += 1;
      executeRequestRef.current += 1;
    },
    [],
  );

  // P5-02 lifecycle safety: hidden/pagehide/focus-with-hidden clears the
  // pending restore confirmation and token-guards in-flight responses so a
  // stale restore plan can never execute after suspend/resume.
  useEffect(() => {
    const invalidate = () => {
      resetRestorePlan();
      client.lifecycleInvalidate?.({ reason: "hidden" }).catch(() => undefined);
    };
    const onVisibilityChange = () => {
      if (document.visibilityState === "hidden") {
        invalidate();
      }
    };
    const onPageHide = () => invalidate();
    const onBlur = () => {
      if (document.visibilityState === "hidden") {
        invalidate();
      }
    };
    document.addEventListener("visibilitychange", onVisibilityChange);
    window.addEventListener("pagehide", onPageHide);
    window.addEventListener("blur", onBlur);
    return () => {
      document.removeEventListener("visibilitychange", onVisibilityChange);
      window.removeEventListener("pagehide", onPageHide);
      window.removeEventListener("blur", onBlur);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [client]);

  useEffect(() => {
    if (snapshotIdRef.current !== snapshotId) {
      snapshotIdRef.current = snapshotId;
      resetRestorePlan();
    }
  }, [snapshotId]);

  const changeSnapshot = (nextId: string) => {
    planRequestRef.current += 1;
    onSnapshotChange(nextId);
    resetRestorePlan();
  };

  const requestRestorePlan = () => {
    if (snapshotId.length === 0) {
      return;
    }
    const requestId = planRequestRef.current + 1;
    planRequestRef.current = requestId;
    const requestedSnapshotId = snapshotId;
    setPlanState({ status: "planning" });
    setExecuteState({ status: "idle" });
    setConfirmText("");
    setAttempted(false);
    void client.planRestore({ snapshotId: requestedSnapshotId }).then(
      (plan) => {
        if (requestId !== planRequestRef.current) {
          return;
        }
        setPlanState({ status: "ready", plan });
      },
      (error: unknown) => {
        if (requestId !== planRequestRef.current) {
          return;
        }
        setPlanState({ status: "error", error: normalizeStudioError(error) });
      },
    );
  };

  const executeRestore = () => {
    if (planState.status !== "ready") {
      return;
    }
    const plan = planState.plan;
    if (!isPlanConfirmable(plan, "restore", confirmText, attempted)) {
      return;
    }
    const submittedConfirmation = confirmText.trim();
    setAttempted(true);
    setExecuteState({ status: "executing" });
    const executeRequestId = executeRequestRef.current + 1;
    executeRequestRef.current = executeRequestId;
    void client
      .executeRestore({
        planId: plan.planId,
        confirmPlanId: submittedConfirmation,
      })
      .then(
        (response) => {
          if (executeRequestId !== executeRequestRef.current) {
            return;
          }
          setExecuteState({ status: "ready", data: response });
          if (response.backupSnapshotId) {
            onBackupSnapshot(response.backupSnapshotId);
          }
          if (executionMutationObserved(response)) {
            clearAll();
          }
        },
        (error: unknown) => {
          if (executeRequestId !== executeRequestRef.current) {
            return;
          }
          setExecuteState({
            status: "error",
            error: normalizeStudioError(error),
          });
        },
      );
  };

  const useBackupForNewRestore = (backupId: string) => {
    onBackupSnapshot(backupId);
    onSnapshotChange(backupId);
    resetRestorePlan();
  };

  const selectedOption = snapshotOptions.find(
    (option) => option.id === snapshotId,
  );
  const optionsWithSelection =
    snapshotId.length > 0 && !selectedOption
      ? [
          ...snapshotOptions,
          {
            id: snapshotId,
            label: "Selected snapshot",
            origin: "custom selection",
          },
        ]
      : snapshotOptions;

  return (
    <section className="card" aria-labelledby="restore-heading" id="restore-flow">
      <div className="card-header">
        <div>
          <p className="card-kicker">
            Separate flow · studio_plan_restore (dry run, zero writes) →
            explicit studio_execute_restore → fresh verification
          </p>
          <h2 id="restore-heading">Separate explicit restore flow</h2>
        </div>
        <span className="badge badge-neutral">Independent confirmation</span>
      </div>
      <p className="muted small">
        Restore is intentionally separate from apply: apply never triggers
        restore, and this flow uses its own dry-run plan id, its own confirmation
        input, and the separate{" "}
        <code>studio_execute_restore</code> command. Restore targets must exist
        in this simulator session&apos;s in-memory snapshot registry (captured
        snapshots, execution backup snapshots, or snapshots loaded from local
        presets via the zero-write &ldquo;Load source snapshot for restore&rdquo;
        action). Loading a preset snapshot registers it only; it never plans,
        applies or restores automatically. Bank03/globals differences are
        rejected by the backend (<code>restore_not_supported</code>). All
        mutations remain ephemeral simulator RAM only.
      </p>

      <label className="field-label" htmlFor="restore-snapshot-select">
        Restore target snapshot (in-memory registry)
        <select
          id="restore-snapshot-select"
          className="select restore-snapshot-select"
          value={snapshotId}
          disabled={planState.status === "planning"}
          aria-describedby="restore-snapshot-help"
          onChange={(event) => changeSnapshot(event.target.value)}
        >
          <option value="">Select snapshot…</option>
          {optionsWithSelection.map((option) => (
            <option
              key={option.id}
              value={option.id}
              disabled={option.available === false}
            >
              {option.label} · {option.id} · {option.origin}
              {option.available === false ? " — unavailable until loaded" : ""}
            </option>
          ))}
        </select>
      </label>
      {snapshotId.length > 0 && (
        <p className="muted small">
          Selected target:{" "}
          <HashValue value={snapshotId} />
          {selectedOption ? ` — ${selectedOption.label} (${selectedOption.origin})` : ""}
        </p>
      )}
      <p id="restore-snapshot-help" className="muted small">
        Preset source snapshots saved in an earlier app session are not in this
        session&apos;s in-memory registry and appear disabled here until loaded
        with &ldquo;Load source snapshot for restore (zero writes)&rdquo; on the
        Presets screen. Selecting an unavailable snapshot is prevented before
        planning; the backend still rejects unknown snapshot ids with a
        structured <code>snapshot_not_found</code> error without writing.
      </p>

      <div className="actions">
        <button
          type="button"
          className="button button--primary"
          onClick={requestRestorePlan}
          disabled={snapshotId.length === 0 || planState.status === "planning"}
        >
          {planState.status === "planning"
            ? "Preparing restore dry-run plan (zero writes)…"
            : "Prepare restore (dry run — no writes)"}
        </button>
        {planState.status === "planning" && (
          <span className="muted small" role="status">
            Zero A1 frames sent while planning.
          </span>
        )}
      </div>

      <div className="restore-plan-area" aria-live="polite">
        {planState.status === "error" && (
          <StudioErrorPanel
            title="Restore dry-run plan rejected"
            error={planState.error}
            note="No restore plan was created and zero writes were performed (for example snapshot_not_found or restore_not_supported). Choose an available snapshot or prepare a new plan after remediation."
          >
            <div className="actions">
              <button
                type="button"
                className="button button--primary"
                onClick={requestRestorePlan}
                disabled={snapshotId.length === 0}
              >
                Prepare restore again (dry run)
              </button>
            </div>
          </StudioErrorPanel>
        )}

        {planState.status === "ready" && (
          <>
            <PlanReview plan={planState.plan} />

            {planState.plan.approvedToApply ? (
              executeState.status !== "error" &&
              executeState.status !== "ready" && (
              <div
                className="confirm-box confirm-box--restore"
                aria-labelledby="restore-confirm-heading"
              >
                <h3 id="restore-confirm-heading">
                  Separate explicit confirmation — restore to simulator
                </h3>
                <p className="muted small">
                  This restore confirmation is independent from apply. Type the
                  exact restore plan id to enable execution; the value is never
                  pre-filled, shared with apply, or reused across plans. A
                  failed/stale restore attempt is not retried automatically.
                </p>
                <label className="field-label" htmlFor="restore-confirm-input">
                  Type restore plan id to confirm restore
                  <input
                    id="restore-confirm-input"
                    className="text-input"
                    type="text"
                    autoComplete="off"
                    spellCheck={false}
                    placeholder="Type restore plan id exactly"
                    value={confirmText}
                    disabled={attempted || executeState.status === "executing"}
                    aria-describedby="restore-confirm-help"
                    onChange={(event) => setConfirmText(event.target.value)}
                  />
                </label>
                <p id="restore-confirm-help" className="muted small">
                  Required confirmation value equals restore plan id:{" "}
                  <span className="value-mono">{planState.plan.planId}</span>.
                </p>
                {confirmText.trim().length > 0 &&
                  confirmText.trim() !== planState.plan.planId && (
                    <p className="field-error" role="status">
                      Confirmation does not match the restore plan id; restore
                      execution remains disabled.
                    </p>
                  )}
                <div className="actions">
                  <button
                    type="button"
                    className="button button--primary"
                    onClick={executeRestore}
                    disabled={
                      !isPlanConfirmable(
                        planState.plan,
                        "restore",
                        confirmText,
                        attempted,
                      ) || executeState.status === "executing"
                    }
                  >
                    {executeState.status === "executing"
                      ? "Restoring in-memory simulator…"
                      : "Execute restore on simulator (ephemeral)"}
                  </button>
                  <button
                    type="button"
                    className="button"
                    onClick={resetRestorePlan}
                  >
                    Re-plan restore (discard plan)
                  </button>
                </div>
              </div>
              )
            ) : (
              <div className="alert-panel alert-panel--warn" role="note">
                <p>
                  <strong>
                    Restore plan not approved — confirmation is disabled.
                  </strong>{" "}
                  This can mean metadata mismatch (identity/firmware/session) or
                  that the current simulator state already matches the snapshot.
                  Review the plan warnings above.
                </p>
                <div className="actions">
                  <button
                    type="button"
                    className="button"
                    onClick={resetRestorePlan}
                  >
                    Re-plan restore (discard plan)
                  </button>
                </div>
              </div>
            )}
          </>
        )}

        {executeState.status === "executing" && (
          <div className="status-card" role="status">
            <span className="spinner" aria-hidden="true" />
            <div>
              <p>
                <strong>Executing confirmed restore on in-memory simulator…</strong>
              </p>
              <p className="muted small">
                Single attempt — no automatic retry or rollback.
              </p>
            </div>
          </div>
        )}

        {executeState.status === "error" && (
          <StudioErrorPanel
            title="Restore execution rejected"
            error={executeState.error}
            note={
              stalePlanMessage(
                executeState.error.code,
                executeState.error.details,
              ) ??
              "The restore execution request was rejected; no automatic retry was performed and the old restore confirmation cannot be reused. Prepare a new restore dry-run plan."
            }
          >
            <div className="actions">
              <button
                type="button"
                className="button button--primary"
                onClick={resetRestorePlan}
              >
                Re-plan restore (discard plan)
              </button>
            </div>
          </StudioErrorPanel>
        )}

        {executeState.status === "ready" &&
          planState.status === "ready" && (
            <>
              <ExecutionResult
                response={executeState.data}
                client={client}
                idPrefix="restore-result"
                onUseBackupSnapshot={useBackupForNewRestore}
                backupButtonLabel="Use pre-restore backup snapshot for a new restore (separate plan)"
              />
              <div className="actions">
                <button
                  type="button"
                  className="button"
                  onClick={resetRestorePlan}
                >
                  Re-plan restore (discard this plan)
                </button>
              </div>
            </>
          )}
      </div>
    </section>
  );
}
