import type { PlanResponse } from "../api/types";
import { hexByte } from "../byteHex";
import { formatTimestamp, HashValue } from "./PresetShared";

/**
 * Shared read-only rendering of a dry-run apply/restore plan: exact per-record
 * before/after bytes, evidence/risk, preserved unknown/padding note, zero-write
 * reminder and metadata warnings. Never executes anything.
 */
export function PlanReview({ plan }: { plan: PlanResponse }) {
  const approved = plan.approvedToApply;
  return (
    <div
      className="plan-review"
      data-plan-kind={plan.planKind}
      data-approved={String(approved)}
    >
      <div className="plan-headline">
        <div>
          <p className="card-kicker">
            Dry-run {plan.planKind} plan · {plan.writeCount} record write
            {plan.writeCount === 1 ? "" : "s"}
          </p>
          <h3>Plan {plan.planId}</h3>
        </div>
        <span
          className={approved ? "badge badge-readonly" : "badge badge-danger"}
        >
          {approved
            ? "Approved for explicit confirmation"
            : "Not approved — cannot execute"}
        </span>
      </div>

      <dl className="kv-list kv-list--compact">
        <dt>Plan id</dt>
        <dd>
          <HashValue value={plan.planId} />
        </dd>
        <dt>Plan kind</dt>
        <dd>{plan.planKind}</dd>
        {plan.planKind === "apply" ? (
          <>
            <dt>Target channel</dt>
            <dd>
              {plan.channel ?? "unknown"}
              {plan.channelNumber !== null ? ` (#${plan.channelNumber})` : ""}
              {plan.blockIndex !== null
                ? ` · block ${plan.blockIndex}`
                : ""}
            </dd>
          </>
        ) : (
          <>
            <dt>Source snapshot</dt>
            <dd>
              {plan.sourceSnapshotId ? (
                <HashValue value={plan.sourceSnapshotId} />
              ) : (
                "none"
              )}
            </dd>
          </>
        )}
        <dt>Expires</dt>
        <dd>{formatTimestamp(plan.expiresAt)}</dd>
        <dt>Confirmation</dt>
        <dd>
          required: {String(plan.confirmationRequired)} · value equals plan id
        </dd>
      </dl>

      {!approved && (
        <div className="alert-panel alert-panel--warn" role="note">
          <p>
            <strong>Plan not approved for execution.</strong> There are no
            effective changes or metadata mismatch blocks execution. Nothing can
            be applied from this plan; review drafts/warnings and re-plan.
          </p>
        </div>
      )}

      <div className="callout-note" role="note">
        <p>
          <strong>Dry-run plan — zero writes.</strong> Planning sent zero A1
          frames (a1Frames: {plan.a1Frames}), attempted {plan.writesAttempted}{" "}
          writes, writesPerformed: {String(plan.writesPerformed)}, performsWrites:{" "}
          {String(plan.performsWrites)}. No simulator or device state was
          modified.
        </p>
      </div>

      {plan.metadataWarnings.length > 0 && (
        <div className="alert-panel alert-panel--warn" role="note" aria-label="Plan metadata warnings">
          <p>
            <strong>Metadata warnings</strong>
          </p>
          <ul className="bullet-list">
            {plan.metadataWarnings.map((warning) => (
              <li key={warning}>{warning}</li>
            ))}
          </ul>
        </div>
      )}

      {plan.warnings.length > 0 && (
        <ul className="bullet-list" aria-label="Plan warnings">
          {plan.warnings.map((warning) => (
            <li key={warning}>{warning}</li>
          ))}
        </ul>
      )}

      <div className="plan-writes-block">
        <h4>
          Planned record diffs ({plan.writeCount}) — exact predecessor →
          proposed
        </h4>
        <p className="muted small">
          Only the listed records/bytes change. Unknown/padding bytes outside
          these diffs remain untouched byte-for-byte (for example PEQ pad bytes
          +6..+7 and r31 bytes 6..7).
        </p>
        {plan.writes.length === 0 ? (
          <p className="muted small">No record writes planned.</p>
        ) : (
          <ol className="plan-writes" aria-label="Planned record writes">
            {plan.writes.map((write) => (
              <li
                key={`${write.block}-${write.record}`}
                className="plan-write"
              >
                <div className="plan-write-head">
                  <strong>
                    r{String(write.record).padStart(2, "0")} · {write.kind} ·
                    block {write.block}
                  </strong>
                  <div className="tag-row">
                    <span className="tag">evidence: {write.evidenceClass}</span>
                    <span className="tag">risk: {write.risk}</span>
                  </div>
                </div>
                <dl className="kv-list kv-list--compact">
                  <dt>Predecessor hex</dt>
                  <dd>
                    <HashValue value={write.predecessorHex} />
                  </dd>
                  <dt>Proposed hex</dt>
                  <dd>
                    <HashValue value={write.proposedHex} />
                  </dd>
                  <dt>Byte diffs</dt>
                  <dd>
                    {write.byteDiffs.length === 0 ? (
                      "none"
                    ) : (
                      <ul className="byte-diff-list">
                        {write.byteDiffs.map((diff) => (
                          <li key={`${diff.recordOffset}-${diff.blockOffset}`}>
                            byte {diff.recordOffset} (block offset{" "}
                            {diff.blockOffset}):{" "}
                            {hexByte(diff.predecessor)} →{" "}
                            {hexByte(diff.proposed)}
                          </li>
                        ))}
                      </ul>
                    )}
                  </dd>
                  <dt>Evidence scope</dt>
                  <dd className="small">{write.evidenceScope}</dd>
                </dl>
              </li>
            ))}
          </ol>
        )}
      </div>

      <details className="disclosure">
        <summary>Plan binding digests &amp; security notes</summary>
        <dl className="kv-list kv-list--compact">
          <dt>Session digest</dt>
          <dd>
            <HashValue value={plan.digests.sessionDigest} />
          </dd>
          <dt>State digest</dt>
          <dd>
            <HashValue value={plan.digests.stateDigest} />
          </dd>
          <dt>Predecessor digest</dt>
          <dd>
            <HashValue value={plan.digests.predecessorDigest} />
          </dd>
          <dt>Target digest</dt>
          <dd>
            <HashValue value={plan.digests.targetDigest} />
          </dd>
          <dt>Target snapshot digest</dt>
          <dd>
            <HashValue value={plan.digests.targetSnapshotDigest} />
          </dd>
        </dl>
        <p className="muted small">
          The plan is bound to the current simulator session/state and expires.
          It is single-use after an execution attempt.
        </p>
      </details>

      <details className="disclosure">
        <summary>Plan limitations</summary>
        <ul className="bullet-list">
          {plan.limitations.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
      </details>
    </div>
  );
}
