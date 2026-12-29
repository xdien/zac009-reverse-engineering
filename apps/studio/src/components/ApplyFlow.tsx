import { useEffect, useMemo, useRef, useState } from "react";
import { normalizeStudioError, type StudioWriteClient } from "../api/client";
import type {
  ChangeSetRequest,
  ExecutePlanResponse,
  PlanResponse,
  StudioError,
} from "../api/types";
import {
  executionMutationObserved,
  isPlanConfirmable,
  stalePlanMessage,
} from "../presetExecution";
import { summarizeChannelStages } from "../presetStaging";
import { useStudioDrafts } from "../studioDraftStore";
import { ExecutionResult } from "./ExecutionResult";
import { PlanReview } from "./PlanReview";
import { StudioErrorPanel } from "./PresetShared";

type ApplyPlanState =
  | { status: "idle" }
  | { status: "planning" }
  | { status: "ready"; plan: PlanResponse }
  | { status: "error"; error: StudioError };

type ApplyExecuteState =
  | { status: "idle" }
  | { status: "executing" }
  | { status: "ready"; data: ExecutePlanResponse }
  | { status: "error"; error: StudioError };

function changeCount(changes: ChangeSetRequest): number {
  let count = 0;
  count += changes.peqBands?.length ?? 0;
  count += changes.routingLanes?.length ?? 0;
  if (changes.crossover) {
    if (changes.crossover.hpfFrequencyHz !== undefined) {
      count += 1;
    }
    if (changes.crossover.lpfFrequencyHz !== undefined) {
      count += 1;
    }
  }
  if (changes.timeAlignment) {
    count += 1;
  }
  return count;
}

export function ApplyFlow({
  client,
  onBackupSnapshot,
  onUseRestoreSnapshot,
}: {
  client: StudioWriteClient;
  onBackupSnapshot: (snapshotId: string) => void;
  onUseRestoreSnapshot: (snapshotId: string) => void;
}) {
  const { contributions, clearChannel } = useStudioDrafts();
  const summaries = useMemo(
    () => summarizeChannelStages(contributions),
    [contributions],
  );
  const [selectedChannel, setSelectedChannel] = useState("");
  const [planState, setPlanState] = useState<ApplyPlanState>({ status: "idle" });
  const [executeState, setExecuteState] = useState<ApplyExecuteState>({
    status: "idle",
  });
  const [confirmText, setConfirmText] = useState("");
  const [attempted, setAttempted] = useState(false);
  const planRequestRef = useRef(0);
  const executeRequestRef = useRef(0);

  const selectedSummary = summaries.find(
    (summary) => summary.channel === selectedChannel && summary.canPlan,
  );

  const resetPlanState = () => {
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
  // pending confirmation and token-guards in-flight plan/execute responses
  // so a stale plan can never execute after suspend/resume.
  useEffect(() => {
    const invalidate = () => {
      resetPlanState();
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
    if (
      planState.status === "planning" &&
      !summaries.some(
        (summary) => summary.channel === selectedChannel && summary.canPlan,
      )
    ) {
      resetPlanState();
    }
  }, [planState.status, selectedChannel, summaries]);

  const selectChannel = (channel: string) => {
    planRequestRef.current += 1;
    setSelectedChannel(channel);
    resetPlanState();
  };

  const requestPlan = () => {
    if (!selectedSummary) {
      return;
    }
    const { channel, changes } = selectedSummary;
    const requestId = planRequestRef.current + 1;
    planRequestRef.current = requestId;
    setPlanState({ status: "planning" });
    setExecuteState({ status: "idle" });
    setConfirmText("");
    setAttempted(false);
    void client.planApply({ channel, changes }).then(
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

  const executeApply = () => {
    if (planState.status !== "ready") {
      return;
    }
    const plan = planState.plan;
    if (!isPlanConfirmable(plan, "apply", confirmText, attempted)) {
      return;
    }
    const submittedConfirmation = confirmText.trim();
    setAttempted(true);
    setExecuteState({ status: "executing" });
    const executeRequestId = executeRequestRef.current + 1;
    executeRequestRef.current = executeRequestId;
    void client
      .executePlan({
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
            if (plan.channel) {
              clearChannel(plan.channel);
            }
            setSelectedChannel("");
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

  return (
    <section className="card" aria-labelledby="apply-heading" id="staged-apply">
      <div className="card-header">
        <div>
          <p className="card-kicker">
            Local staged drafts → studio_plan_apply (dry-run, zero writes) →
            explicit studio_execute_plan → studio_verify_state
          </p>
          <h2 id="apply-heading">Staged changes &amp; explicit apply to simulator</h2>
        </div>
        <span className="badge badge-neutral">Simulator only · ephemeral</span>
      </div>
      <p className="muted small">
        Editor drafts from PEQ, Mixer, Crossover and Time Alignment are staged
        here only as narrow typed changes for one explicitly selected channel.
        Planning is a dry run (zero A1 frames, zero writes); applying mutates
        only the in-memory simulator after typing the exact plan id. Nothing is
        auto-applied or auto-retried, and apply never auto-restores. No EEPROM
        persistence, DSP audio-effect or hardware validation is claimed.
      </p>

      <h3>Staged pending changes</h3>
      {summaries.length === 0 ? (
        <p className="muted" role="status">
          No staged local drafts. Edit a channel on the PEQ, Mixer, Crossover or
          Time Alignment screen; valid typed changes appear here for explicit
          planning. Drafts remain in memory for this app session only.
        </p>
      ) : (
        <>
          <p className="muted small" id="staged-channel-help">
            Select exactly one channel with valid staged changes. A channel with
            any invalid/out-of-policy draft stays visibly invalid and cannot be
            planned; unsupported or out-of-policy values are never clamped or
            silently dropped.
          </p>
          <ul
            className="stage-channel-list"
            aria-label="Staged draft changes by channel"
          >
            {summaries.map((summary) => {
              const count = changeCount(summary.changes);
              const radioId = `stage-channel-${summary.channel}`;
              return (
                <li
                  key={summary.channel}
                  className={
                    summary.invalid
                      ? "stage-channel-card stage-channel-card--invalid"
                      : "stage-channel-card stage-channel-card--ready"
                  }
                >
                  <div className="stage-channel-head">
                    <label className="stage-channel-label" htmlFor={radioId}>
                      <input
                        id={radioId}
                        type="radio"
                        name="staged-apply-channel"
                        value={summary.channel}
                        checked={selectedChannel === summary.channel}
                        disabled={
                          !summary.canPlan || planState.status === "planning"
                        }
                        aria-describedby={
                          summary.invalid
                            ? `${radioId}-errors`
                            : `${radioId}-summary`
                        }
                        onChange={() => selectChannel(summary.channel)}
                      />
                      <strong>{summary.channel}</strong>
                    </label>
                    <span
                      className={
                        summary.invalid
                          ? "badge badge-danger"
                          : "badge badge-readonly"
                      }
                    >
                      {summary.invalid
                        ? "Not valid for apply — cannot be planned"
                        : `${count} staged typed change${count === 1 ? "" : "s"}`}
                    </span>
                  </div>
                  {summary.summaries.length > 0 && (
                    <ul
                      className="bullet-list stage-summary-list"
                      id={`${radioId}-summary`}
                      aria-label={`${summary.channel} staged change summaries`}
                    >
                      {summary.summaries.map((summaryLine) => (
                        <li key={summaryLine}>{summaryLine}</li>
                      ))}
                    </ul>
                  )}
                  {summary.invalid && (
                    <div
                      className="alert-panel"
                      role="note"
                      id={`${radioId}-errors`}
                      aria-label={`${summary.channel} invalid draft errors`}
                    >
                      <p>
                        <strong>
                          {summary.channel} draft is invalid — this channel
                          cannot be staged or planned.
                        </strong>{" "}
                        Fix the exact field errors below on the editor screen;
                        values are never clamped or dropped.
                      </p>
                      <ul className="bullet-list">
                        {summary.errors.map((error) => (
                          <li key={error}>{error}</li>
                        ))}
                      </ul>
                    </div>
                  )}
                </li>
              );
            })}
          </ul>
          <div className="actions">
            <button
              type="button"
              className="button button--primary"
              onClick={requestPlan}
              disabled={
                !selectedSummary || planState.status === "planning"
              }
            >
              {planState.status === "planning"
                ? "Building dry-run plan (zero writes)…"
                : "Review plan (dry run — no writes)"}
            </button>
          </div>
        </>
      )}

      <div className="apply-plan-area" aria-live="polite">
        {planState.status === "planning" && (
          <div className="status-card" role="status">
            <span className="spinner" aria-hidden="true" />
            <div>
              <p>
                <strong>Building dry-run plan for {selectedChannel}…</strong>
              </p>
              <p className="muted small">
                Zero writes: no A1 write frames are sent while planning.
              </p>
            </div>
          </div>
        )}

        {planState.status === "error" && (
          <StudioErrorPanel
            title="Dry-run plan rejected"
            error={planState.error}
            note="No plan was created and zero writes were performed. Fix the draft/selection and review a new dry-run plan."
          >
            <div className="actions">
              <button
                type="button"
                className="button button--primary"
                onClick={requestPlan}
              >
                Try review plan again (dry run)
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
              <div className="confirm-box" aria-labelledby="apply-confirm-heading">
                <h3 id="apply-confirm-heading">
                  Explicit confirmation — apply to simulator
                </h3>
                <p className="muted small">
                  Type the exact plan id to enable the ephemeral simulator
                  apply. Confirmation is bound to this plan id and is never
                  pre-filled, reused across plans/kinds, or sent with a default
                  value. A failed/stale attempt is not retried automatically.
                </p>
                <label className="field-label" htmlFor="apply-confirm-input">
                  Type plan id to confirm apply
                  <input
                    id="apply-confirm-input"
                    className="text-input"
                    type="text"
                    autoComplete="off"
                    spellCheck={false}
                    placeholder="Type plan id exactly"
                    value={confirmText}
                    disabled={attempted || executeState.status === "executing"}
                    aria-describedby="apply-confirm-help"
                    onChange={(event) => setConfirmText(event.target.value)}
                  />
                </label>
                <p id="apply-confirm-help" className="muted small">
                  Required confirmation value equals plan id:{" "}
                  <span className="value-mono">{planState.plan.planId}</span>.
                  Nothing executes until the typed value matches exactly.
                </p>
                {confirmText.trim().length > 0 &&
                  confirmText.trim() !== planState.plan.planId && (
                    <p className="field-error" role="status">
                      Confirmation does not match the plan id; apply remains
                      disabled.
                    </p>
                  )}
                <div className="actions">
                  <button
                    type="button"
                    className="button button--primary"
                    onClick={executeApply}
                    disabled={
                      !isPlanConfirmable(
                        planState.plan,
                        "apply",
                        confirmText,
                        attempted,
                      ) || executeState.status === "executing"
                    }
                  >
                    {executeState.status === "executing"
                      ? "Applying to in-memory simulator…"
                      : "Apply to simulator (ephemeral)"}
                  </button>
                  <button
                    type="button"
                    className="button"
                    onClick={resetPlanState}
                  >
                    Re-plan (discard this plan)
                  </button>
                </div>
              </div>
              )
            ) : (
              <div className="alert-panel alert-panel--warn" role="note">
                <p>
                  <strong>Plan not approved — confirmation is disabled.</strong>{" "}
                  No effective changes are pending for this plan; re-plan after
                  editing the draft.
                </p>
                <div className="actions">
                  <button
                    type="button"
                    className="button"
                    onClick={resetPlanState}
                  >
                    Re-plan (discard this plan)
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
                <strong>Executing confirmed plan on in-memory simulator…</strong>
              </p>
              <p className="muted small">
                Single attempt — no automatic retry or rollback is performed.
              </p>
            </div>
          </div>
        )}

        {executeState.status === "error" && (
          <StudioErrorPanel
            title="Apply execution rejected"
            error={executeState.error}
            note={
              stalePlanMessage(
                executeState.error.code,
                executeState.error.details,
              ) ??
              "The execution request was rejected; no automatic retry was performed and the old confirmation cannot be reused. Prepare a new dry-run plan."
            }
          >
            <div className="actions">
              <button
                type="button"
                className="button button--primary"
                onClick={resetPlanState}
              >
                Re-plan (discard this plan)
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
                idPrefix="apply-result"
                onUseBackupSnapshot={onUseRestoreSnapshot}
                backupButtonLabel="Use backup snapshot for restore (separate flow)"
              />
              <div className="actions">
                <button
                  type="button"
                  className="button"
                  onClick={resetPlanState}
                >
                  Re-plan (discard this plan)
                </button>
              </div>
            </>
          )}
      </div>
    </section>
  );
}
