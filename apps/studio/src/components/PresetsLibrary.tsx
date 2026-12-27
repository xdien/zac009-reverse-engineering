import { useState, type FormEvent } from "react";
import {
  normalizeStudioError,
  type LoadState,
  type StudioBackendClient,
} from "../api/client";
import type {
  PresetListResponse,
  PresetLoadSnapshotResponse,
  PresetResponse,
  PresetSaveRequest,
  PresetSummaryDto,
  SafetyFlagsDto,
  SnapshotDto,
  StudioError,
} from "../api/types";
import {
  formatTimestamp,
  HashValue,
  LoadingNotice,
  SafetyFlagsList,
  StudioErrorPanel,
} from "./PresetShared";

export type PresetDetailState =
  | { status: "idle" }
  | { status: "loading"; presetId: string }
  | { status: "ready"; data: PresetResponse }
  | { status: "error"; presetId: string; error: StudioError };

export type CaptureState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "ready"; data: SnapshotDto }
  | { status: "error"; error: StudioError };

interface PresetsLibraryProps {
  client: StudioBackendClient;
  listState: LoadState<PresetListResponse>;
  onRefresh: () => void;
  captured: SnapshotDto | null;
  captureState: CaptureState;
  onCapture: () => void;
  onSaved: (response: PresetResponse) => void;
  onDeleted: (presetId: string) => void;
  onInspect: (presetId: string) => void;
  onSnapshotLoaded: (response: PresetLoadSnapshotResponse) => void;
  selectedPreset: PresetDetailState;
  onSelectRestoreSnapshot: (snapshotId: string) => void;
  deleteNotice: string | null;
}

export function PresetsLibrary({
  client,
  listState,
  onRefresh,
  captured,
  captureState,
  onCapture,
  onSaved,
  onDeleted,
  onInspect,
  onSnapshotLoaded,
  selectedPreset,
  onSelectRestoreSnapshot,
  deleteNotice,
}: PresetsLibraryProps) {
  const presets = listState.status === "ready" ? listState.data.presets : [];
  const fileErrors = listState.status === "ready" ? listState.data.errors : [];

  return (
    <div className="stack" id="preset-library">
      <section className="card" aria-labelledby="preset-save-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              studio_snapshot_capture · studio_preset_save · local library only
            </p>
            <h2 id="preset-save-heading">Save current simulator snapshot as a local preset</h2>
          </div>
          <span className="badge badge-neutral">Local JSON · no overwrite</span>
        </div>
        <p className="muted small">
          Saves a new immutable local preset version under the app-data{" "}
          <code>presets/</code> directory (not EEPROM, not a device preset write,
          not cloud-synced). Reusing a name creates the next version in the same
          series and never overwrites an older record.
        </p>

        <div className="snapshot-capture-block">
          <button
            type="button"
            className="button"
            onClick={onCapture}
            disabled={captureState.status === "loading"}
          >
            {captureState.status === "loading"
              ? "Capturing snapshot…"
              : "Capture current simulator snapshot (read-only)"}
          </button>
          <p className="muted small">
            Optional: capture a read-only snapshot first, then save that
            snapshot instead of capturing again on save. Capture sends zero A1
            frames.
          </p>
          {captureState.status === "error" && (
            <StudioErrorPanel
              title="Snapshot capture failed"
              error={captureState.error}
              note="No snapshot was registered and no state was modified."
            />
          )}
          {captured && captureState.status === "ready" && (
            <div className="snapshot-summary" aria-label="Captured snapshot summary">
              <dl className="kv-list kv-list--compact">
                <dt>Snapshot id</dt>
                <dd>
                  <HashValue value={captured.snapshotId} />
                </dd>
                <dt>Captured at</dt>
                <dd>{formatTimestamp(captured.capturedAt)}</dd>
                <dt>Identity / firmware</dt>
                <dd>
                  {captured.identity.identity} · {captured.identity.firmware} ·{" "}
                  {captured.identity.serial} · mode:{" "}
                  {captured.identity.mode === null
                    ? "unknown (null)"
                    : String(captured.identity.mode)}{" "}
                  ({captured.identity.modeStatus})
                </dd>
                <dt>Bank03</dt>
                <dd>
                  {captured.bank03.size} bytes ·{" "}
                  {captured.bank03.blocks.length} blocks ·{" "}
                  <HashValue value={captured.bank03.sha256} />
                </dd>
                <dt>Bank04</dt>
                <dd>
                  {captured.bank04.size} bytes ·{" "}
                  {captured.bank04.blocks.length} blocks ·{" "}
                  <HashValue value={captured.bank04.sha256} />
                </dd>
                <dt>Globals</dt>
                <dd>
                  {captured.globals.size} bytes ·{" "}
                  {captured.globals.source} · notDeviceCapture:{" "}
                  {String(captured.globals.notDeviceCapture)} ·{" "}
                  <HashValue value={captured.globals.sha256} />
                </dd>
              </dl>
              <SafetyFlagsList flags={captured.verification} />
            </div>
          )}
        </div>

        <SavePresetForm
          client={client}
          captured={captured}
          onSaved={onSaved}
        />
      </section>

      <section className="card" aria-labelledby="preset-list-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              studio_presets_list · studio_preset_get · studio_preset_delete
            </p>
            <h2 id="preset-list-heading">Local preset library</h2>
          </div>
          <div className="tag-row">
            <span className="badge badge-readonly">Local only</span>
            <button
              type="button"
              className="button"
              onClick={onRefresh}
              disabled={listState.status === "loading"}
            >
              Refresh preset library
            </button>
          </div>
        </div>
        <p className="muted small">
          Local JSON files only — not device data and not persisted to EEPROM.
          List summaries include source snapshot ids and bank digests; byte sizes
          are shown in the read-only preset detail. Device/preset mode is
          unknown (mode: null).
        </p>
        {deleteNotice && (
          <p className="muted small" role="status">
            {deleteNotice}
          </p>
        )}

        {listState.status === "loading" && (
          <LoadingNotice label="Loading local preset library…" />
        )}

        {listState.status === "error" && (
          <StudioErrorPanel
            title="Preset library unavailable"
            error={listState.error}
            note="The local preset store could not be read; no device or hardware fallback exists and nothing was modified."
          >
            <div className="actions">
              <button
                type="button"
                className="button button--primary"
                onClick={onRefresh}
              >
                Retry preset library list
              </button>
            </div>
          </StudioErrorPanel>
        )}

        {listState.status === "ready" && (
          <>
            {fileErrors.length > 0 && (
              <div
                className="alert-panel alert-panel--warn"
                role="note"
                aria-label="Corrupt preset file diagnostics"
              >
                <p>
                  <strong>
                    Skipped corrupt or unreadable preset files (
                    {fileErrors.length})
                  </strong>{" "}
                  — reported safely without host paths; other records were
                  listed normally.
                </p>
                <ul className="bullet-list">
                  {fileErrors.map((fileError) => (
                    <li key={`${fileError.file}-${fileError.reason}`}>
                      <code>{fileError.file}</code> · reason:{" "}
                      <code>{fileError.reason}</code> · {fileError.message}
                    </li>
                  ))}
                </ul>
              </div>
            )}

            {presets.length === 0 && fileErrors.length === 0 && (
              <p className="muted" role="status">
                No local presets saved yet. Save a snapshot above to create the
                first immutable local version.
              </p>
            )}

            {presets.length > 0 && (
              <>
                <p className="muted small" role="status">
                  {presets.length} local preset record
                  {presets.length === 1 ? "" : "s"} listed.
                </p>
                <ul className="preset-list" aria-label="Saved local presets">
                  {presets.map((preset) => (
                    <li key={preset.presetId}>
                      <PresetRow
                        preset={preset}
                        client={client}
                        onDeleted={onDeleted}
                        onInspect={onInspect}
                        onSnapshotLoaded={onSnapshotLoaded}
                        onSelectRestoreSnapshot={onSelectRestoreSnapshot}
                      />
                    </li>
                  ))}
                </ul>
              </>
            )}

            <details className="disclosure">
              <summary>Local library warnings &amp; limitations</summary>
              <ul className="bullet-list">
                {listState.data.warnings.map((warning) => (
                  <li key={warning}>{warning}</li>
                ))}
                {listState.data.limitations.map((item) => (
                  <li key={item}>{item}</li>
                ))}
              </ul>
            </details>
          </>
        )}
      </section>

      {selectedPreset.status !== "idle" && (
        <PresetDetailPanel state={selectedPreset} />
      )}
    </div>
  );
}

function SavePresetForm({
  client,
  captured,
  onSaved,
}: {
  client: StudioBackendClient;
  captured: SnapshotDto | null;
  onSaved: (response: PresetResponse) => void;
}) {
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [useCaptured, setUseCaptured] = useState(false);
  const [fieldError, setFieldError] = useState<string | null>(null);
  const [saveState, setSaveState] = useState<
    | { status: "idle" }
    | { status: "saving" }
    | { status: "saved"; data: PresetResponse }
    | { status: "error"; error: StudioError }
  >({ status: "idle" });

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const trimmedName = name.trim();
    if (trimmedName.length === 0) {
      setFieldError("Preset name is required (non-empty after trimming).");
      return;
    }
    setFieldError(null);
    const request: PresetSaveRequest = { name: trimmedName };
    const trimmedDescription = description.trim();
    if (trimmedDescription.length > 0) {
      request.description = trimmedDescription;
    }
    if (useCaptured && captured) {
      request.snapshotId = captured.snapshotId;
    }
    setSaveState({ status: "saving" });
    void client.presetSave(request).then(
      (response) => {
        setSaveState({ status: "saved", data: response });
        setName("");
        setDescription("");
        setUseCaptured(false);
        onSaved(response);
      },
      (error: unknown) =>
        setSaveState({
          status: "error",
          error: normalizeStudioError(error),
        }),
    );
  };

  return (
    <div className="preset-save-form">
      <h3>New preset version</h3>
      <form onSubmit={submit} noValidate>
        <div className="preset-form-grid">
          <label className="field-label" htmlFor="preset-name-input">
            Preset name (required)
            <input
              id="preset-name-input"
              className="text-input"
              type="text"
              value={name}
              autoComplete="off"
              maxLength={120}
              aria-invalid={fieldError ? "true" : undefined}
              aria-describedby={
                fieldError ? "preset-name-error" : "preset-name-help"
              }
              onChange={(event) => {
                setName(event.target.value);
                if (fieldError) {
                  setFieldError(null);
                }
              }}
            />
          </label>
          <label className="field-label" htmlFor="preset-description-input">
            Description (optional)
            <textarea
              id="preset-description-input"
              className="text-input text-area"
              rows={2}
              value={description}
              maxLength={2000}
              onChange={(event) => setDescription(event.target.value)}
            />
          </label>
        </div>
        <p id="preset-name-help" className="muted small">
          Name is trimmed; empty names are rejected. Description is optional and
          bounded by the backend.
        </p>
        {fieldError && (
          <p id="preset-name-error" className="field-error" role="alert">
            {fieldError}
          </p>
        )}
        {captured && (
          <label className="checkbox-label" htmlFor="preset-use-captured">
            <input
              id="preset-use-captured"
              type="checkbox"
              checked={useCaptured}
              onChange={(event) => setUseCaptured(event.target.checked)}
            />
            <span>
              Save captured snapshot <code>{captured.snapshotId}</code> instead
              of capturing current simulator state on save
            </span>
          </label>
        )}
        <div className="actions">
          <button
            type="submit"
            className="button button--primary"
            disabled={saveState.status === "saving"}
          >
            {saveState.status === "saving"
              ? "Saving local preset…"
              : "Save simulator snapshot as local preset"}
          </button>
        </div>
      </form>

      {saveState.status === "saved" && (
        <div className="result-panel result-panel--ok" role="status" aria-label="Preset saved">
          <h4>
            Saved local preset “{saveState.data.preset.name}” version{" "}
            {saveState.data.preset.version}
          </h4>
          <dl className="kv-list kv-list--compact">
            <dt>Preset id</dt>
            <dd>
              <HashValue value={saveState.data.preset.presetId} />
            </dd>
            <dt>Series id</dt>
            <dd>
              <HashValue value={saveState.data.preset.seriesId} />
            </dd>
            <dt>Version</dt>
            <dd>{saveState.data.preset.version}</dd>
            <dt>Source snapshot</dt>
            <dd>
              <HashValue value={saveState.data.preset.sourceSnapshotId} />
            </dd>
            <dt>Created at</dt>
            <dd>{formatTimestamp(saveState.data.preset.createdAt)}</dd>
          </dl>
          <p className="muted small">
            Local library only — not written to the simulator, device or EEPROM.
            Saving again with the same name creates a new version; no existing
            record is overwritten.
          </p>
        </div>
      )}

      {saveState.status === "error" && (
        <StudioErrorPanel
          title="Preset save failed"
          error={saveState.error}
          note="Structured backend error; no device write occurred and no existing preset file was overwritten."
        />
      )}
    </div>
  );
}

function PresetRow({
  preset,
  client,
  onDeleted,
  onInspect,
  onSnapshotLoaded,
  onSelectRestoreSnapshot,
}: {
  preset: PresetSummaryDto;
  client: StudioBackendClient;
  onDeleted: (presetId: string) => void;
  onInspect: (presetId: string) => void;
  onSnapshotLoaded: (response: PresetLoadSnapshotResponse) => void;
  onSelectRestoreSnapshot: (snapshotId: string) => void;
}) {
  const [confirmingDelete, setConfirmingDelete] = useState(false);
  const [deleteState, setDeleteState] = useState<
    { status: "idle" } | { status: "deleting" } | { status: "error"; error: StudioError }
  >({ status: "idle" });
  const [loadState, setLoadState] = useState<
    | { status: "idle" }
    | { status: "loading" }
    | { status: "ready"; data: PresetLoadSnapshotResponse }
    | { status: "error"; error: StudioError }
  >({ status: "idle" });

  const confirmDelete = () => {
    setConfirmingDelete(false);
    setDeleteState({ status: "deleting" });
    void client.presetDelete({ presetId: preset.presetId }).then(
      (response) => {
        setDeleteState({ status: "idle" });
        onDeleted(response.deletedPresetId);
      },
      (error: unknown) =>
        setDeleteState({
          status: "error",
          error: normalizeStudioError(error),
        }),
    );
  };

  const loadSnapshotForRestore = () => {
    setLoadState({ status: "loading" });
    void client.presetLoadSnapshot({ presetId: preset.presetId }).then(
      (response) => {
        setLoadState({ status: "ready", data: response });
        onSnapshotLoaded(response);
      },
      (error: unknown) =>
        setLoadState({
          status: "error",
          error: normalizeStudioError(error),
        }),
    );
  };

  return (
    <article
      className="preset-card"
      aria-label={`Preset ${preset.name} version ${preset.version}`}
    >
      <div className="preset-card-head">
        <div>
          <p className="card-kicker">
            v{preset.version} · series {preset.seriesId}
          </p>
          <h3>{preset.name}</h3>
          {preset.description ? (
            <p className="preset-description">{preset.description}</p>
          ) : (
            <p className="muted small">No description.</p>
          )}
        </div>
        <span className="badge badge-neutral">v{preset.version}</span>
      </div>
      <details className="disclosure">
        <summary>Preset provenance, identity &amp; digests</summary>
        <dl className="kv-list kv-list--compact">
          <dt>Preset id</dt>
          <dd>
            <HashValue value={preset.presetId} />
          </dd>
          <dt>Created at</dt>
          <dd>{formatTimestamp(preset.createdAt)}</dd>
          <dt>Source snapshot</dt>
          <dd>
            <HashValue value={preset.sourceSnapshotId} />
          </dd>
          <dt>Identity / firmware / mode</dt>
          <dd>
            {preset.deviceIdentity} · {preset.firmware} · mode{" "}
            {preset.mode === null ? "unknown (null)" : String(preset.mode)} (
            {preset.modeStatus})
          </dd>
          <dt>Bank03 digest</dt>
          <dd>
            <HashValue value={preset.bank03Sha256} />
          </dd>
          <dt>Bank04 digest</dt>
          <dd>
            <HashValue value={preset.bank04Sha256} />
          </dd>
          <dt>Globals digest</dt>
          <dd>
            <HashValue value={preset.globalsSha256} />
          </dd>
        </dl>
      </details>
      <p className="muted small">
        Local library only — no EEPROM/device persistence or DSP effect claim.
      </p>

      <div className="actions preset-actions">
        <button
          type="button"
          className="button"
          onClick={() => onInspect(preset.presetId)}
        >
          Inspect preset (read-only)
        </button>
        <button
          type="button"
          className="button"
          onClick={loadSnapshotForRestore}
          disabled={loadState.status === "loading"}
        >
          {loadState.status === "loading"
            ? "Loading source snapshot (zero writes)…"
            : "Load source snapshot for restore (zero writes)"}
        </button>
        {loadState.status === "ready" && (
          <button
            type="button"
            className="button button--primary"
            onClick={() =>
              onSelectRestoreSnapshot(loadState.data.snapshotId)
            }
          >
            Select loaded snapshot for restore flow
          </button>
        )}
        <button
          type="button"
          className="button"
          onClick={() => setConfirmingDelete(true)}
          disabled={confirmingDelete || deleteState.status === "deleting"}
        >
          Delete preset
        </button>
      </div>

      {loadState.status === "ready" && (
        <div
          className="result-panel result-panel--ok"
          role="status"
          aria-label={`Loaded snapshot for preset ${preset.name}`}
        >
          <h4>Snapshot loaded for restore (not applied)</h4>
          <p className="muted small">
            <strong>Zero writes.</strong> The local preset was re-validated by
            SHA-256 and its source snapshot registered in this session&apos;s
            in-memory registry. The preset is <strong>not applied</strong>, no
            simulator state was modified, and nothing is planned or restored
            until you explicitly prepare a separate dry-run restore plan and
            type its exact plan id.
          </p>
          <dl className="kv-list kv-list--compact">
            <dt>Snapshot id</dt>
            <dd>
              <HashValue value={loadState.data.snapshotId} />
            </dd>
            <dt>Source preset</dt>
            <dd>
              {loadState.data.metadata.name} · preset{" "}
              <HashValue value={loadState.data.metadata.presetId} /> · series{" "}
              <HashValue value={loadState.data.metadata.seriesId} /> · v
              {loadState.data.metadata.version}
            </dd>
            <dt>Created / source</dt>
            <dd>
              {formatTimestamp(loadState.data.metadata.createdAt)} ·{" "}
              {loadState.data.metadata.source} · fixture{" "}
              {loadState.data.metadata.fixtureSource}
            </dd>
            <dt>Source snapshot</dt>
            <dd>
              <HashValue value={loadState.data.metadata.sourceSnapshotId} /> ·
              captured{" "}
              {formatTimestamp(loadState.data.metadata.sourceCapturedAt)}
            </dd>
            <dt>Identity / firmware / mode</dt>
            <dd>
              {loadState.data.metadata.identity.identity} ·{" "}
              {loadState.data.metadata.identity.firmware} ·{" "}
              {loadState.data.metadata.identity.serial} · mode{" "}
              {loadState.data.metadata.identity.mode === null
                ? "unknown (null)"
                : String(loadState.data.metadata.identity.mode)}{" "}
              ({loadState.data.metadata.identity.modeStatus})
            </dd>
            <dt>Schema / protocol</dt>
            <dd>
              schemaVersion {loadState.data.metadata.schemaVersion} ·
              protocolVersion {loadState.data.metadata.protocolVersion}
            </dd>
            <dt>Integrity digests</dt>
            <dd>
              Bank03 <HashValue value={loadState.data.metadata.bank03Sha256} /> ·
              Bank04 <HashValue value={loadState.data.metadata.bank04Sha256} /> ·
              Globals{" "}
              <HashValue value={loadState.data.metadata.globalsSha256} /> ·
              snapshot digest{" "}
              <HashValue value={loadState.data.metadata.snapshotDigest} />
            </dd>
            <dt>Local library operation</dt>
            <dd>
              localLibraryOperation:{" "}
              {String(loadState.data.localLibraryOperation)} · deviceWrite:{" "}
              {String(loadState.data.deviceWrite)} · loadedFromPreset:{" "}
              {String(loadState.data.loadedFromPreset)}
            </dd>
          </dl>
          {loadState.data.warnings.length > 0 && (
            <ul className="bullet-list" aria-label="Snapshot load warnings">
              {loadState.data.warnings.map((warning) => (
                <li key={warning}>{warning}</li>
              ))}
            </ul>
          )}
          <SafetyFlagsList flags={loadState.data.verification} />
          <details className="disclosure">
            <summary>Snapshot load limitations</summary>
            <ul className="bullet-list">
              {loadState.data.limitations.map((item) => (
                <li key={item}>{item}</li>
              ))}
            </ul>
          </details>
        </div>
      )}

      {loadState.status === "error" && (
        <StudioErrorPanel
          title="Preset snapshot load failed"
          error={loadState.error}
          note="Zero writes were performed and the preset was not applied. Missing, corrupt or invalid local preset files are reported safely without host paths."
        />
      )}

      {confirmingDelete && (
        <div
          className="inline-confirm"
          role="group"
          aria-label={`Confirm delete local preset ${preset.name}`}
        >
          <p>
            <strong>
              Delete local preset “{preset.name}” v{preset.version}?
            </strong>{" "}
            This removes only this local JSON record and cannot be undone.
          </p>
          <div className="actions">
            <button
              type="button"
              className="button button--danger"
              onClick={confirmDelete}
            >
              Confirm delete
            </button>
            <button
              type="button"
              className="button"
              onClick={() => setConfirmingDelete(false)}
            >
              Cancel
            </button>
          </div>
        </div>
      )}

      {deleteState.status === "deleting" && (
        <p className="muted small" role="status">
          Deleting local preset file…
        </p>
      )}
      {deleteState.status === "error" && (
        <StudioErrorPanel
          title="Preset delete failed"
          error={deleteState.error}
          note="The local library file was not removed; nothing was written to the device."
        />
      )}
    </article>
  );
}

function PresetDetailPanel({ state }: { state: PresetDetailState }) {
  if (state.status === "loading") {
    return <LoadingNotice label="Loading read-only preset detail…" />;
  }
  if (state.status === "error") {
    return (
      <section className="card" aria-labelledby="preset-detail-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">studio_preset_get · read-only local file</p>
            <h2 id="preset-detail-heading">Preset detail unavailable</h2>
          </div>
          <span className="badge badge-danger">Not loaded</span>
        </div>
        <StudioErrorPanel
          title="Preset get failed"
          error={state.error}
          note="Corrupted or missing local preset files are reported without host paths; nothing was modified."
        />
      </section>
    );
  }
  if (state.status !== "ready") {
    return null;
  }
  const preset = state.data.preset;
  const bank03 = preset.snapshot.bank03;
  const bank04 = preset.snapshot.bank04;
  const globals = preset.snapshot.globals;
  const flags: SafetyFlagsDto = state.data.verification;

  return (
    <section className="card preset-detail" aria-labelledby="preset-detail-heading">
      <div className="card-header">
        <div>
          <p className="card-kicker">
            studio_preset_get · preset {preset.presetId} · read-only local record
          </p>
          <h2 id="preset-detail-heading">
            Preset detail: {preset.name} (v{preset.version})
          </h2>
        </div>
        <span className="badge badge-readonly">Read-only local</span>
      </div>
      <p className="muted small">
        Inspecting a local preset never writes to the simulator, device or
        EEPROM. Device/preset mode is unknown (mode: {preset.identity.mode === null ? "null" : String(preset.identity.mode)}).
      </p>

      <dl className="kv-list kv-list--compact">
        <dt>Name / description</dt>
        <dd>
          {preset.name} · {preset.description ?? "no description"}
        </dd>
        <dt>Preset id / series / version</dt>
        <dd>
          <HashValue value={preset.presetId} /> ·{" "}
          <HashValue value={preset.seriesId} /> · v{preset.version}
        </dd>
        <dt>Created at</dt>
        <dd>{formatTimestamp(preset.createdAt)}</dd>
        <dt>Schema / record / protocol</dt>
        <dd>
          schemaVersion {preset.schemaVersion} · {preset.recordKind} ·
          protocolVersion {preset.protocolVersion}
        </dd>
        <dt>Source / snapshot</dt>
        <dd>
          {preset.source} · <HashValue value={preset.sourceSnapshotId} /> ·
          captured {formatTimestamp(preset.sourceCapturedAt)}
        </dd>
        <dt>Identity / firmware / serial</dt>
        <dd>
          {preset.identity.identity} · {preset.identity.firmware} ·{" "}
          {preset.identity.serial} · vendor/product{" "}
          {preset.identity.vendorId ?? "null"}/
          {preset.identity.productId ?? "null"} · mode{" "}
          {preset.identity.mode === null ? "null" : String(preset.identity.mode)}{" "}
          ({preset.identity.modeStatus})
        </dd>
        <dt>Fixture provenance</dt>
        <dd>
          {preset.provenance.fixtureSource} ·{" "}
          {preset.provenance.fixtures
            .map(
              (fixture) =>
                `${fixture.name} (${fixture.size} bytes, export mode ${fixture.mode}, ${fixture.evidenceClass})`,
            )
            .join(" · ")}
        </dd>
        <dt>Bank03 snapshot</dt>
        <dd>
          {bank03.size} bytes · {bank03.blocks.length} blocks · group{" "}
          {bank03.group} · <HashValue value={bank03.sha256} />
        </dd>
        <dt>Bank04 snapshot</dt>
        <dd>
          {bank04.size} bytes · {bank04.blocks.length} blocks · group{" "}
          {bank04.group} · <HashValue value={bank04.sha256} />
        </dd>
        <dt>Globals snapshot</dt>
        <dd>
          {globals.size} bytes · {globals.source} · notDeviceCapture{" "}
          {String(globals.notDeviceCapture)} ·{" "}
          <HashValue value={globals.sha256} />
        </dd>
      </dl>

      <p className="muted small">{preset.typedFields.note}</p>
      <SafetyFlagsList flags={flags} />

      <details className="disclosure">
        <summary>
          Typed channel summaries ({preset.typedFields.channels.length})
        </summary>
        <ul className="typed-channel-list">
          {preset.typedFields.channels.map((channel) => (
            <li key={channel.channel} className="typed-channel-item">
              <strong>
                {channel.channel} · block {channel.blockIndex}
              </strong>
              <p className="small">
                PEQ: {channel.peq.decodedBandCount} decoded ·{" "}
                {channel.peq.nonFlatGainBandCount} non-flat · gain range{" "}
                {channel.peq.minGainDb}..{channel.peq.maxGainDb} dB (
                {channel.peq.encodingEvidenceClass}) · runtime scope bands{" "}
                {channel.peq.runtimeVerifiedScopeBandCount}
              </p>
              <p className="small">
                Crossover r{channel.crossover.record}: HPF{" "}
                {channel.crossover.hpf.freqHz} Hz / LPF{" "}
                {channel.crossover.lpf.freqHz} Hz · togglesSupported:{" "}
                {String(channel.crossover.togglesSupported)}
              </p>
              <p className="small">
                Routing r{channel.routing.record}: active lanes [
                {channel.routing.activeLanes.join(", ")}] · off lanes [
                {channel.routing.offLanes.join(", ")}] · hypothesis preserved
              </p>
              <p className="small">
                Unknown records:{" "}
                {channel.unknown.records
                  .map((record) => `r${record.record} (UNKNOWN, read-only)`)
                  .join(", ")}{" "}
                · limiterSupported: {String(channel.unknown.limiterSupported)}
              </p>
            </li>
          ))}
        </ul>
      </details>

      <details className="disclosure">
        <summary>Raw snapshot block sizes, digests &amp; hex</summary>
        <div className="raw-snapshot-list">
          <h4>Bank03 blocks</h4>
          <ul className="bullet-list">
            {bank03.blocks.map((block) => (
              <li key={`b03-${block.block}`}>
                block {block.block} · {block.size} bytes ·{" "}
                <HashValue value={block.sha256} />
                <details className="disclosure">
                  <summary>Raw hex (block {block.block})</summary>
                  <pre className="hex-block">{block.rawHex}</pre>
                </details>
              </li>
            ))}
          </ul>
          <h4>Bank04 blocks</h4>
          <ul className="bullet-list">
            {bank04.blocks.map((block) => (
              <li key={`b04-${block.block}`}>
                block {block.block} · {block.size} bytes ·{" "}
                <HashValue value={block.sha256} />
                <details className="disclosure">
                  <summary>Raw hex (block {block.block})</summary>
                  <pre className="hex-block">{block.rawHex}</pre>
                </details>
              </li>
            ))}
          </ul>
          <h4>Globals</h4>
          <pre className="hex-block">{globals.rawHex}</pre>
        </div>
      </details>

      <details className="disclosure">
        <summary>Preset warnings &amp; limitations</summary>
        <ul className="bullet-list">
          {preset.warnings.map((warning) => (
            <li key={warning}>{warning}</li>
          ))}
          {state.data.warnings.map((warning) => (
            <li key={`resp-${warning}`}>{warning}</li>
          ))}
          {preset.limitations.map((item) => (
            <li key={item}>{item}</li>
          ))}
          {state.data.limitations.map((item) => (
            <li key={`resp-${item}`}>{item}</li>
          ))}
        </ul>
      </details>
    </section>
  );
}
