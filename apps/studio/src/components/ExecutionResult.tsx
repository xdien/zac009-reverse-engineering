import { useState } from "react";
import { normalizeStudioError, type StudioWriteClient } from "../api/client";
import type {
  ExecutePlanResponse,
  StudioError,
  VerifyStateRequest,
  VerifyStateResponse,
} from "../api/types";
import { hexByte } from "../byteHex";
import {
  executionMutationObserved,
  executionStatusLabel,
} from "../presetExecution";
import { HashValue, StudioErrorPanel } from "./PresetShared";

type VerifyState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "ready"; data: VerifyStateResponse }
  | { status: "error"; error: StudioError };

/** Fresh zero-write readback verification against a plan or snapshot. */
export function VerifyPanel({
  client,
  target,
  idPrefix,
  description,
}: {
  client: StudioWriteClient;
  target: VerifyStateRequest;
  idPrefix: string;
  description: string;
}) {
  const [state, setState] = useState<VerifyState>({ status: "idle" });

  const runVerify = () => {
    setState({ status: "loading" });
    void client.verifyState(target).then(
      (data) => setState({ status: "ready", data }),
      (error: unknown) =>
        setState({ status: "error", error: normalizeStudioError(error) }),
    );
  };

  return (
    <section
      className="verify-panel"
      aria-labelledby={`${idPrefix}-heading`}
    >
      <div className="section-head">
        <div>
          <p className="card-kicker">studio_verify_state · read-only readback</p>
          <h4 id={`${idPrefix}-heading`}>Fresh readback verification</h4>
        </div>
        <span className="badge badge-neutral">Zero writes</span>
      </div>
      <p className="muted small">{description}</p>
      <div className="actions">
        <button
          type="button"
          className="button"
          onClick={runVerify}
          disabled={state.status === "loading"}
        >
          {state.status === "loading"
            ? "Verifying readback…"
            : "Verify state (read-only readback)"}
        </button>
      </div>

      {state.status === "loading" && (
        <p className="muted small" role="status">
          Reading fresh Bank04 blocks read-only and comparing to the target…
        </p>
      )}

      {state.status === "error" && (
        <StudioErrorPanel
          title="Verification failed"
          error={state.error}
          note="Verification is read-only and performed zero writes; you may retry safely."
        />
      )}

      {state.status === "ready" && (
        <VerifyResult data={state.data} />
      )}
    </section>
  );
}

function VerifyResult({ data }: { data: VerifyStateResponse }) {
  return (
    <div
      className={
        data.matched
          ? "result-panel result-panel--ok"
          : "result-panel result-panel--danger"
      }
      data-verify-matched={String(data.matched)}
    >
      <div className="result-head">
        <h5>{data.matched ? "Readback matches target" : "Readback differs from target"}</h5>
        <span
          className={
            data.matched ? "badge badge-readonly" : "badge badge-danger"
          }
        >
          matched: {String(data.matched)}
        </span>
      </div>
      <div className="callout-note" role="note">
        <p>
          <strong>Read-only verification — zero writes.</strong> writesAttempted:{" "}
          {data.writesAttempted}, writesPerformed: {String(data.writesPerformed)},
          a1Frames: {data.a1Frames}, a2Frames: {data.a2Frames}, stateMutated:{" "}
          {String(data.stateMutated)}. Fresh simulator readback is not EEPROM
          persistence, DSP audio effect or hardware validation.
        </p>
      </div>
      <dl className="kv-list kv-list--compact">
        <dt>Target</dt>
        <dd>
          {data.target.kind}: <HashValue value={data.target.id} />
        </dd>
        <dt>Target Bank04 SHA-256</dt>
        <dd>
          <HashValue value={data.target.bank04Sha256} />
        </dd>
        <dt>Readback Bank04 SHA-256</dt>
        <dd>
          <HashValue value={data.readbackBank04Sha256} />
        </dd>
        <dt>Record counts</dt>
        <dd>
          matched {data.matchedRecords} · mismatched {data.mismatchedRecords}
        </dd>
      </dl>
      <dl className="kv-list kv-list--compact" aria-label="Verification result classes">
        <dt>ACK received</dt>
        <dd>
          {String(data.verification.ackReceived)} — ACK is distinct from
          readback
        </dd>
        <dt>Readback performed</dt>
        <dd>{String(data.verification.readbackPerformed)}</dd>
        <dt>Readback matches intended target</dt>
        <dd>{String(data.verification.readbackMatches)}</dd>
        <dt>EEPROM persistence</dt>
        <dd>
          persistedVerified: {String(data.verification.persistedVerified)} · not
          proven
        </dd>
        <dt>DSP audio effect</dt>
        <dd>
          dspAudioEffectVerified:{" "}
          {String(data.verification.dspAudioEffectVerified)} · not proven
        </dd>
        <dt>Hardware validation</dt>
        <dd>
          hardwareValidated: {String(data.verification.hardwareValidated)} · not
          proven
        </dd>
      </dl>

      <details className="disclosure" open={!data.matched}>
        <summary>
          Per-block readback digests ({data.blocks.length} blocks)
        </summary>
        <div className="table-scroll" role="region" aria-label="Per-block verification digests" tabIndex={0}>
          <table className="data-table">
            <caption>Per-block readback digest match against target</caption>
            <thead>
              <tr>
                <th scope="col">Block</th>
                <th scope="col">Matches</th>
                <th scope="col">Readback SHA-256</th>
              </tr>
            </thead>
            <tbody>
              {data.blocks.map((block) => (
                <tr key={block.block}>
                  <th scope="row">{block.block}</th>
                  <td>{block.matches ? "yes" : "no"}</td>
                  <td>
                    <HashValue value={block.sha256} />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </details>

      {data.diffs.length > 0 ? (
        <div className="verify-diffs" role="region" aria-label="Verification record mismatches">
          <h5>Record mismatches ({data.diffs.length})</h5>
          <ul className="compare-record-list">
            {data.diffs.map((diff) => (
              <li key={`${diff.block}-${diff.record}`} className="compare-record">
                <strong>
                  block {diff.block} · r{String(diff.record).padStart(2, "0")} ·{" "}
                  {diff.kind}
                </strong>
                <p className="small">
                  expected <HashValue value={diff.expectedHex} /> · actual{" "}
                  <HashValue value={diff.actualHex} />
                </p>
                <ul className="byte-diff-list">
                  {diff.byteDiffs.map((byteDiff) => (
                    <li key={`${byteDiff.recordOffset}-${byteDiff.blockOffset}`}>
                      byte {byteDiff.recordOffset} (block offset{" "}
                      {byteDiff.blockOffset}): expected{" "}
                      {hexByte(byteDiff.expected)} → actual{" "}
                      {hexByte(byteDiff.actual)}
                    </li>
                  ))}
                </ul>
              </li>
            ))}
          </ul>
        </div>
      ) : (
        <p className="muted small">No record mismatches.</p>
      )}

      {data.warnings.length > 0 && (
        <ul className="bullet-list" aria-label="Verification warnings">
          {data.warnings.map((warning) => (
            <li key={warning}>{warning}</li>
          ))}
        </ul>
      )}
      <details className="disclosure">
        <summary>Verification limitations</summary>
        <ul className="bullet-list">
          {data.limitations.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
      </details>
    </div>
  );
}

/**
 * Truthful execution accounting panel used for both apply and restore. ACK,
 * readback, persistence and DSP audio-effect claims are shown separately; no
 * success styling is applied to partial/unknown/failed results.
 */
export function ExecutionResult({
  response,
  client,
  idPrefix,
  onUseBackupSnapshot,
  backupButtonLabel,
}: {
  response: ExecutePlanResponse;
  client: StudioWriteClient;
  idPrefix: string;
  onUseBackupSnapshot?: (snapshotId: string) => void;
  backupButtonLabel?: string;
}) {
  const succeeded = response.ok;
  const unknown =
    response.result === "unknown_after_write" ||
    response.failure?.writeStateUnknown === true;
  const mutated = executionMutationObserved(response);
  const outcomeClass = succeeded
    ? "result-panel--ok"
    : "result-panel--danger";

  return (
    <section
      className={`result-panel ${outcomeClass}`}
      aria-labelledby={`${idPrefix}-heading`}
      data-result={response.result}
      data-plan-kind={response.planKind}
    >
      <div className="result-head">
        <div>
          <p className="card-kicker">
            {response.planKind === "restore"
              ? "Explicit restore execution result"
              : "Explicit apply execution result"}{" "}
            · plan {response.planId}
          </p>
          <h3 id={`${idPrefix}-heading`}>
            {executionStatusLabel(response.result)}
          </h3>
        </div>
        <span
          className={
            succeeded ? "badge badge-readonly" : "badge badge-danger"
          }
        >
          result: {response.result}
        </span>
      </div>

      {!succeeded && (
        <div className="alert-panel" role="alert">
          <p>
            <strong>
              {response.result === "partial"
                ? "Partial completion — simulator state may be incomplete."
                : unknown
                  ? "Write state UNKNOWN after a write attempt."
                  : "Execution did not complete."}
            </strong>{" "}
            No blind retry or automatic rollback was performed. Use the backup
            snapshot below with the separate explicit restore flow if recovery
            is required.
          </p>
        </div>
      )}

      {response.failure && (
        <div className="alert-panel" role="alert">
          <p>
            <strong>Failure detail</strong> ({response.failure.code})
          </p>
          <p>{response.failure.message}</p>
          <dl className="kv-list kv-list--compact">
            <dt>Location</dt>
            <dd>
              block {response.failure.block} · r
              {String(response.failure.record).padStart(2, "0")}
            </dd>
            <dt>Stage</dt>
            <dd>{response.failure.stage ?? "unknown"}</dd>
            <dt>Write state unknown</dt>
            <dd>{String(response.failure.writeStateUnknown)}</dd>
            <dt>ACK received</dt>
            <dd>{String(response.failure.ackReceived)}</dd>
            <dt>Readback matches</dt>
            <dd>{String(response.failure.readbackMatches)}</dd>
          </dl>
        </div>
      )}

      <div className="callout-note" role="note">
        <p>
          <strong>
            Simulator only — in-memory ephemeral mutation. Not EEPROM-persisted;
            no DSP audio-effect or hardware validation is proven.
          </strong>{" "}
          persistedVerified: {String(response.verification.persistedVerified)},
          dspAudioEffectVerified:{" "}
          {String(response.verification.dspAudioEffectVerified)},
          hardwareValidated: {String(response.verification.hardwareValidated)}.
        </p>
      </div>

      <dl className="kv-list kv-list--compact">
        <dt>ok</dt>
        <dd>{String(response.ok)}</dd>
        <dt>writesAttempted</dt>
        <dd>{response.writesAttempted}</dd>
        <dt>writesPerformed</dt>
        <dd>{String(response.writesPerformed)}</dd>
        <dt>A1 / A2 frames</dt>
        <dd>
          a1Frames: {response.a1Frames} · a2Frames: {response.a2Frames}
        </dd>
        <dt>stateMutated</dt>
        <dd>
          {String(response.stateMutated)} · observed:{" "}
          {String(response.stateMutatedObserved)}
        </dd>
        <dt>Backup snapshot</dt>
        <dd>
          <HashValue value={response.backupSnapshotId} />
        </dd>
        <dt>Backup Bank04 SHA-256</dt>
        <dd>
          <HashValue value={response.backupBank04Sha256} />
        </dd>
        <dt>Target Bank04 SHA-256</dt>
        <dd>
          <HashValue value={response.targetBank04Sha256} />
        </dd>
        <dt>Verification classes</dt>
        <dd>
          ackReceived: {String(response.verification.ackReceived)} · readback
          performed: {String(response.verification.readbackPerformed)} ·
          readback matches: {String(response.verification.readbackMatches)} ·
          persistedVerified:{" "}
          {String(response.verification.persistedVerified)} ·
          dspAudioEffectVerified:{" "}
          {String(response.verification.dspAudioEffectVerified)} ·
          hardwareValidated: {String(response.verification.hardwareValidated)}
        </dd>
        <dt>Observed mutation</dt>
        <dd>
          {mutated
            ? "Post-execution state observation indicates at least one write frame and/or mutated state."
            : "No write frames observed; state mutation not observed."}
        </dd>
      </dl>

      <div className="backup-path" role="note" aria-label="Backup snapshot restore path">
        <p>
          <strong>Backup available:</strong>{" "}
          <HashValue value={response.backupSnapshotId} /> was captured before the
          first write attempt. Restoring it is a separate explicit operation
          (dry-run restore plan + its own confirmation); apply never
          auto-restores.
        </p>
        {onUseBackupSnapshot && (
          <div className="actions">
            <button
              type="button"
              className="button"
              onClick={() => onUseBackupSnapshot(response.backupSnapshotId)}
            >
              {backupButtonLabel ?? "Select backup snapshot for restore (separate flow)"}
            </button>
          </div>
        )}
      </div>

      <details className="disclosure" open={!succeeded}>
        <summary>
          Per-record execution results ({response.records.length})
        </summary>
        <div
          className="table-scroll"
          role="region"
          aria-label="Per-record execution results"
          tabIndex={0}
        >
          <table className="data-table execute-records-table">
            <caption>
              Per-record status with ACK and readback shown separately
            </caption>
            <thead>
              <tr>
                <th scope="col">Record</th>
                <th scope="col">Status</th>
                <th scope="col">ACK received</th>
                <th scope="col">Readback performed</th>
                <th scope="col">Readback matches</th>
                <th scope="col">Error</th>
              </tr>
            </thead>
            <tbody>
              {response.records.map((record) => (
                <tr key={`${record.block}-${record.record}`}>
                  <th scope="row">
                    block {record.block} · r
                    {String(record.record).padStart(2, "0")} · {record.kind}
                  </th>
                  <td>{record.status}</td>
                  <td>{String(record.ackReceived)}</td>
                  <td>{String(record.readbackPerformed)}</td>
                  <td>{String(record.readbackMatches)}</td>
                  <td>
                    {record.errorCode
                      ? `${record.errorCode}: ${record.message ?? ""}`
                      : "none"}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </details>

      <div className="readback-verification" aria-label="Post-execution readback verification">
        <h4>Post-execution readback verification</h4>
        <dl className="kv-list kv-list--compact">
          <dt>performed</dt>
          <dd>{String(response.readbackVerification.performed)}</dd>
          <dt>matches intended target</dt>
          <dd>{String(response.readbackVerification.matches)}</dd>
          <dt>Expected Bank04 SHA-256</dt>
          <dd>
            <HashValue
              value={response.readbackVerification.expectedBank04Sha256}
            />
          </dd>
          <dt>Actual Bank04 SHA-256</dt>
          <dd>
            <HashValue
              value={response.readbackVerification.actualBank04Sha256 || "n/a"}
            />
          </dd>
        </dl>
        {response.readbackVerification.mismatches.length > 0 && (
          <ul className="compare-record-list" aria-label="Readback verification mismatches">
            {response.readbackVerification.mismatches.map((mismatch) => (
              <li
                key={`${mismatch.block}-${mismatch.record}`}
                className="compare-record"
              >
                <strong>
                  block {mismatch.block} · r
                  {String(mismatch.record).padStart(2, "0")} · {mismatch.kind}
                </strong>
                <p className="small">
                  expected <HashValue value={mismatch.expectedHex} /> · actual{" "}
                  <HashValue value={mismatch.actualHex} />
                </p>
                <ul className="byte-diff-list">
                  {mismatch.byteDiffs.map((diff) => (
                    <li key={`${diff.recordOffset}-${diff.blockOffset}`}>
                      byte {diff.recordOffset} (block offset {diff.blockOffset}):
                      expected {hexByte(diff.expected)} → actual{" "}
                      {hexByte(diff.actual)}
                    </li>
                  ))}
                </ul>
              </li>
            ))}
          </ul>
        )}
        <details className="disclosure">
          <summary>
            Post-execution per-block digests (
            {response.readbackVerification.blocks.length} blocks)
          </summary>
          <div className="table-scroll" role="region" aria-label="Post-execution block digests" tabIndex={0}>
            <table className="data-table">
              <caption>Post-execution block readback digests vs target</caption>
              <thead>
                <tr>
                  <th scope="col">Block</th>
                  <th scope="col">Matches</th>
                  <th scope="col">Readback SHA-256</th>
                </tr>
              </thead>
              <tbody>
                {response.readbackVerification.blocks.map((block) => (
                  <tr key={block.block}>
                    <th scope="row">{block.block}</th>
                    <td>{block.matches ? "yes" : "no"}</td>
                    <td>
                      <HashValue value={block.sha256} />
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </details>
      </div>

      {response.warnings.length > 0 && (
        <ul className="bullet-list" aria-label="Execution warnings">
          {response.warnings.map((warning) => (
            <li key={warning}>{warning}</li>
          ))}
        </ul>
      )}
      <details className="disclosure">
        <summary>Execution limitations</summary>
        <ul className="bullet-list">
          {response.limitations.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
      </details>

      <VerifyPanel
        key={response.planId}
        client={client}
        target={{ planId: response.planId }}
        idPrefix={`${idPrefix}-verify`}
        description={`Read-only studio_verify_state readback against ${response.planKind} plan ${response.planId} target; sends zero A1 frames and mutates nothing.`}
      />
    </section>
  );
}
