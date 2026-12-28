import { useState, type ReactNode } from "react";
import type { StudioError } from "../../api/types";
import { StudioErrorPanel } from "../PresetShared";
import {
  copyTextToClipboard,
  downloadTextExport,
  sanitizeExportFilename,
  textByteLength,
} from "./analysisUtils";

/**
 * Mandatory proposal-only safety badges shown wherever a proposal/refusal can
 * appear. Kept literal so tests and reviewers can assert the exact wording.
 */
export function ProposalPolicyBadges() {
  return (
    <ul className="analysis-policy-list" aria-label="Proposal safety policy">
      <li className="badge badge-readonly">Proposal only</li>
      <li className="badge badge-readonly">No device writes</li>
      <li className="badge badge-neutral">Hardware gate required</li>
      <li className="badge badge-neutral">Not measured before/after</li>
      <li className="badge badge-neutral">Not DSP-verified</li>
    </ul>
  );
}

export interface ExportItem {
  key: string;
  label: string;
  filename: string;
  mimeType: string;
  content: string | null;
}

interface CopyStatus {
  ok: boolean;
  message: string;
}

/**
 * Copy/download controls over strings returned by a backend command. No
 * filesystem plugin, path command or extra backend call is involved.
 */
export function AnalysisExports({
  title,
  items,
  note,
}: {
  title: string;
  items: ExportItem[];
  note?: string;
}) {
  const [copyStatus, setCopyStatus] = useState<Record<string, CopyStatus>>({});
  const [downloadStatus, setDownloadStatus] = useState<Record<string, string>>(
    {},
  );

  const available = items.filter(
    (item): item is ExportItem & { content: string } =>
      typeof item.content === "string" && item.content.length > 0,
  );

  if (available.length === 0) {
    return (
      <p className="muted small" role="status">
        No export text was returned for this outcome.
      </p>
    );
  }

  const copyItem = async (item: ExportItem & { content: string }) => {
    const copied = await copyTextToClipboard(item.content);
    setCopyStatus((current) => ({
      ...current,
      [item.key]: {
        ok: copied,
        message: copied
          ? `Copied ${textByteLength(item.content)} bytes (${item.label}) to the clipboard.`
          : "Clipboard unavailable — select the export preview/text and copy it manually.",
      },
    }));
  };

  const downloadItem = (item: ExportItem & { content: string }) => {
    const message = downloadTextExport(
      item.filename,
      item.content,
      item.mimeType,
    );
    setDownloadStatus((current) => ({ ...current, [item.key]: message }));
  };

  return (
    <div className="analysis-export-panel">
      <h3>{title}</h3>
      {note && <p className="muted small">{note}</p>}
      <ul className="analysis-export-list">
        {available.map((item) => {
          const status = copyStatus[item.key];
          const downloadMessage = downloadStatus[item.key];
          return (
            <li key={item.key} className="analysis-export-item">
              <div className="analysis-export-head">
                <strong>{item.label}</strong>
                <span className="muted small">
                  {sanitizeExportFilename(item.filename)} ·{" "}
                  {textByteLength(item.content)} bytes
                </span>
              </div>
              <div className="actions analysis-export-actions">
                <button
                  type="button"
                  className="button"
                  onClick={() => void copyItem(item)}
                >
                  Copy {item.label}
                </button>
                <button
                  type="button"
                  className="button"
                  onClick={() => downloadItem(item)}
                >
                  Download {item.label} (
                  {sanitizeExportFilename(item.filename)})
                </button>
              </div>
              {status && (
                <p
                  className={status.ok ? "muted small" : "field-error"}
                  role="status"
                  aria-live="polite"
                >
                  {status.message}
                </p>
              )}
              {downloadMessage && (
                <p className="muted small" role="status" aria-live="polite">
                  {downloadMessage}
                </p>
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

/**
 * Refusal outcome display: clearly states no proposal was created and never
 * renders bands/delay rows as if they were a proposal.
 */
export function RefusalPanel({
  title,
  reasons,
  policyNote,
  proposalCreated,
  hardwareWriteAttempted,
  autoApply,
  extra,
}: {
  title: string;
  reasons: string[];
  policyNote?: string;
  proposalCreated?: boolean;
  hardwareWriteAttempted?: boolean;
  autoApply?: boolean;
  extra?: ReactNode;
}) {
  return (
    <section
      className="result-panel result-panel--danger analysis-refusal"
      aria-labelledby="analysis-refusal-heading"
    >
      <div className="result-head">
        <h2 id="analysis-refusal-heading">{title}</h2>
        <span className="badge badge-danger">Refused — no proposal created</span>
      </div>
      <p className="alert-panel alert-panel--warn">
        No fit/proposal was fabricated, no values were clamped and nothing was
        written or scheduled. Review the refusal reasons and input gates.
      </p>
      <dl className="kv-list kv-list--compact">
        <dt>Proposal created</dt>
        <dd>{String(proposalCreated ?? false)}</dd>
        <dt>Hardware write attempted</dt>
        <dd>{String(hardwareWriteAttempted ?? false)}</dd>
        <dt>Auto-apply</dt>
        <dd>{String(autoApply ?? false)}</dd>
      </dl>
      <h3>Refusal reasons</h3>
      {reasons.length > 0 ? (
        <ul className="bullet-list" aria-label="Refusal reasons">
          {reasons.map((reason, index) => (
            <li key={`${index}-${reason}`}>{reason}</li>
          ))}
        </ul>
      ) : (
        <p className="muted small">No refusal reason was returned.</p>
      )}
      {policyNote && <p className="callout-note">{policyNote}</p>}
      {extra}
    </section>
  );
}

export function AnalysisErrorPanel({
  title,
  error,
  onRetry,
  retryLabel,
  note,
}: {
  title: string;
  error: StudioError;
  onRetry?: () => void;
  retryLabel?: string;
  note?: string;
}) {
  return (
    <StudioErrorPanel title={title} error={error} note={note}>
      {onRetry && (
        <div className="actions">
          <button type="button" className="button" onClick={onRetry}>
            {retryLabel ?? "Retry"}
          </button>
        </div>
      )}
    </StudioErrorPanel>
  );
}
