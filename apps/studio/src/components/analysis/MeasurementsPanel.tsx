import { useEffect, useRef, useState } from "react";
import type { ChangeEvent, FormEvent } from "react";
import {
  normalizeStudioError,
  type LoadState,
  type StudioBackendClient,
} from "../../api/client";
import type {
  CsvPreviewPointDto,
  MeasurementImportResponse,
  MeasurementListResponse,
  MeasurementPreviewResponse,
  MeasurementRecordingKind,
  MeasurementSummaryDto,
  StudioError,
  WavPreviewPointDto,
} from "../../api/types";
import {
  AnalysisErrorPanel,
  AnalysisExports,
} from "./AnalysisShared";
import {
  ANALYTICS_STORAGE_NOTE,
  MAX_CSV_CONTENT_BYTES,
  MAX_WAV_BASE64_BYTES,
  SYNTHETIC_DEMO_CSV,
  SYNTHETIC_DEMO_CSV_SOURCE,
  SYNTHETIC_DEMO_REFERENCE_IMPULSE_INDEX,
  SYNTHETIC_DEMO_SPEAKER_IMPULSE_INDEX,
  arrayBufferToBase64,
  base64EncodedLength,
  formatNumber,
  readFileAsArrayBuffer,
  readFileAsText,
  syntheticImpulseWavBase64,
  textByteLength,
} from "./analysisUtils";

type PreviewState =
  | { status: "idle" }
  | { status: "loading"; measurementId: string }
  | { status: "ready"; data: MeasurementPreviewResponse }
  | { status: "error"; measurementId: string; error: StudioError };

function measurementHeading(measurement: MeasurementSummaryDto): string {
  const role = measurement.recordingKind
    ? ` · ${measurement.recordingKind}`
    : "";
  return `${measurement.measurementId} · ${measurement.kind}${role} · ${measurement.sourceName}`;
}

export function MeasurementsPanel({
  client,
  listState,
  onRefresh,
}: {
  client: StudioBackendClient;
  listState: LoadState<MeasurementListResponse>;
  onRefresh: () => void;
}) {
  const [csvContent, setCsvContent] = useState("");
  const [csvSourceName, setCsvSourceName] = useState("");
  const [csvChannelLabel, setCsvChannelLabel] = useState("");
  const [csvBusy, setCsvBusy] = useState(false);
  const [csvFieldError, setCsvFieldError] = useState<string | null>(null);
  const [csvNotice, setCsvNotice] = useState<string | null>(null);
  const [csvError, setCsvError] = useState<StudioError | null>(null);

  const [wavRecordingKind, setWavRecordingKind] =
    useState<MeasurementRecordingKind>("impulse_response");
  const [wavSourceName, setWavSourceName] = useState("");
  const [wavChannelLabel, setWavChannelLabel] = useState("");
  const [wavBusy, setWavBusy] = useState(false);
  const [wavFieldError, setWavFieldError] = useState<string | null>(null);
  const [wavNotice, setWavNotice] = useState<string | null>(null);
  const [wavError, setWavError] = useState<StudioError | null>(null);

  const [preview, setPreview] = useState<PreviewState>({ status: "idle" });
  const [confirmingId, setConfirmingId] = useState<string | null>(null);
  const [deletingId, setDeletingId] = useState<string | null>(null);
  const [deleteError, setDeleteError] = useState<StudioError | null>(null);
  const [deleteNotice, setDeleteNotice] = useState<string | null>(null);

  const csvSeqRef = useRef(0);
  const wavSeqRef = useRef(0);
  const previewSeqRef = useRef(0);
  const deleteSeqRef = useRef(0);

  useEffect(
    () => () => {
      csvSeqRef.current += 1;
      wavSeqRef.current += 1;
      previewSeqRef.current += 1;
      deleteSeqRef.current += 1;
    },
    [],
  );

  const loadCsvFile = async (event: ChangeEvent<HTMLInputElement>) => {
    const input = event.currentTarget;
    const file = input.files?.[0];
    input.value = "";
    if (!file) {
      return;
    }
    setCsvFieldError(null);
    setCsvNotice(null);
    setCsvError(null);
    if (file.size > MAX_CSV_CONTENT_BYTES) {
      setCsvFieldError(
        `CSV file is ${file.size} bytes, exceeding the ${MAX_CSV_CONTENT_BYTES} byte (2 MiB) import cap; it was not read or sent.`,
      );
      return;
    }
    try {
      const text = await readFileAsText(file);
      if (textByteLength(text) > MAX_CSV_CONTENT_BYTES) {
        setCsvFieldError(
          `CSV file text exceeds the ${MAX_CSV_CONTENT_BYTES} byte (2 MiB) import cap; it was not sent.`,
        );
        return;
      }
      setCsvContent(text);
      setCsvSourceName((current) => current.trim() || file.name);
      setCsvNotice(
        `Loaded "${file.name}" locally via FileReader into the text box — click Import CSV to send it. No file path was sent.`,
      );
    } catch {
      setCsvFieldError("Could not read the selected CSV file locally.");
    }
  };

  const submitCsv = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setCsvFieldError(null);
    setCsvNotice(null);
    setCsvError(null);
    const content = csvContent;
    if (content.trim().length === 0) {
      setCsvFieldError("Paste CSV response text or choose a .csv file first.");
      return;
    }
    if (textByteLength(content) > MAX_CSV_CONTENT_BYTES) {
      setCsvFieldError(
        `CSV text exceeds the ${MAX_CSV_CONTENT_BYTES} byte (2 MiB) import cap (${textByteLength(content)} bytes); not sent.`,
      );
      return;
    }
    const seq = ++csvSeqRef.current;
    setCsvBusy(true);
    void client
      .measurementImportCsv({
        content,
        sourceName: csvSourceName.trim() || null,
        channelLabel: csvChannelLabel.trim() || null,
      })
      .then(
        (data: MeasurementImportResponse) => {
          if (seq !== csvSeqRef.current) {
            return;
          }
          setCsvBusy(false);
          setCsvSuccess(data);
          onRefresh();
        },
        (error: unknown) => {
          if (seq !== csvSeqRef.current) {
            return;
          }
          setCsvBusy(false);
          setCsvError(normalizeStudioError(error));
        },
      );
  };

  const setCsvSuccess = (data: MeasurementImportResponse) => {
    setCsvNotice(
      `Imported ${data.measurement.measurementId} (${data.measurement.kind}, ${data.measurement.sourceName}). Levels are uncalibrated/relative (not SPL). Session-only, not persisted.`,
    );
    setCsvContent("");
  };

  const importWavPayload = async (
    file: File | null,
    synthetic?: {
      reference: string;
      speaker: string;
    },
  ) => {
    setWavFieldError(null);
    setWavNotice(null);
    setWavError(null);
    const seq = ++wavSeqRef.current;
    setWavBusy(true);
    try {
      if (synthetic) {
        const first = await client.measurementImportWav({
          contentBase64: synthetic.reference,
          recordingKind: "impulse_response",
          sourceName: "SYNTHETIC-demo-ref-impulse.wav",
          channelLabel: "REF",
        });
        if (seq !== wavSeqRef.current) {
          return;
        }
        const second = await client.measurementImportWav({
          contentBase64: synthetic.speaker,
          recordingKind: "impulse_response",
          sourceName: "SYNTHETIC-demo-spk-impulse.wav",
          channelLabel: "SPK",
        });
        if (seq !== wavSeqRef.current) {
          return;
        }
        setWavBusy(false);
        setWavNotice(
          `Imported SYNTHETIC demo impulse pair: REF=${first.measurement.measurementId}, SPK=${second.measurement.measurementId}. Synthetic nominal 48 kHz mono 16-bit PCM impulses at frames ${SYNTHETIC_DEMO_REFERENCE_IMPULSE_INDEX}/${SYNTHETIC_DEMO_SPEAKER_IMPULSE_INDEX} — not hardware captures. Session-only, not persisted.`,
        );
        onRefresh();
        return;
      }
      if (!file) {
        setWavBusy(false);
        setWavFieldError("Choose a .wav file first.");
        return;
      }
      if (base64EncodedLength(file.size) > MAX_WAV_BASE64_BYTES) {
        setWavBusy(false);
        setWavFieldError(
          `WAV file is ${file.size} bytes (~${base64EncodedLength(file.size)} bytes base64), exceeding the ${MAX_WAV_BASE64_BYTES} byte (4 MiB) encoded cap; not read or sent.`,
        );
        return;
      }
      const buffer = await readFileAsArrayBuffer(file);
      if (seq !== wavSeqRef.current) {
        return;
      }
      const base64 = arrayBufferToBase64(buffer);
      if (base64.length > MAX_WAV_BASE64_BYTES) {
        setWavBusy(false);
        setWavFieldError(
          `WAV base64 payload is ${base64.length} bytes, exceeding the ${MAX_WAV_BASE64_BYTES} byte (4 MiB) encoded cap; not sent.`,
        );
        return;
      }
      const data = await client.measurementImportWav({
        contentBase64: base64,
        recordingKind: wavRecordingKind,
        sourceName: wavSourceName.trim() || file.name,
        channelLabel: wavChannelLabel.trim() || null,
      });
      if (seq !== wavSeqRef.current) {
        return;
      }
      setWavBusy(false);
      setWavNotice(
        `Imported ${data.measurement.measurementId} (${data.measurement.recordingKind ?? data.measurement.kind}, ${data.measurement.sourceName}). Uncalibrated/relative; session-only, not persisted.`,
      );
      onRefresh();
    } catch (error: unknown) {
      if (seq !== wavSeqRef.current) {
        return;
      }
      setWavBusy(false);
      if (error instanceof Error && error.message.startsWith("Could not read")) {
        setWavFieldError(error.message);
      } else {
        setWavError(normalizeStudioError(error));
      }
    }
  };

  const handleWavFileChange = (event: ChangeEvent<HTMLInputElement>) => {
    const input = event.currentTarget;
    const file = input.files?.[0] ?? null;
    input.value = "";
    void importWavPayload(file);
  };

  const importSyntheticPair = () => {
    void importWavPayload(null, {
      reference: syntheticImpulseWavBase64(
        128,
        SYNTHETIC_DEMO_REFERENCE_IMPULSE_INDEX,
        1,
      ),
      speaker: syntheticImpulseWavBase64(
        128,
        SYNTHETIC_DEMO_SPEAKER_IMPULSE_INDEX,
        0.8,
      ),
    });
  };

  const requestPreview = (measurementId: string) => {
    const seq = ++previewSeqRef.current;
    setPreview({ status: "loading", measurementId });
    void client.measurementPreview({ measurementId }).then(
      (data: MeasurementPreviewResponse) => {
        if (seq !== previewSeqRef.current) {
          return;
        }
        setPreview({ status: "ready", data });
      },
      (error: unknown) => {
        if (seq !== previewSeqRef.current) {
          return;
        }
        setPreview({
          status: "error",
          measurementId,
          error: normalizeStudioError(error),
        });
      },
    );
  };

  const confirmDelete = (measurementId: string) => {
    setDeleteError(null);
    setDeleteNotice(null);
    const seq = ++deleteSeqRef.current;
    setDeletingId(measurementId);
    void client.measurementDelete({ measurementId }).then(
      (data) => {
        if (seq !== deleteSeqRef.current) {
          return;
        }
        setDeletingId(null);
        setConfirmingId(null);
        setDeleteNotice(
          `Deleted ${data.deletedMeasurementId} from the in-memory session store (${data.remainingCount} remaining). No device or disk write occurred.`,
        );
        if (
          preview.status !== "idle" &&
          ((preview.status === "ready" &&
            preview.data.measurement.measurementId === measurementId) ||
            (preview.status === "loading" &&
              preview.measurementId === measurementId) ||
            (preview.status === "error" &&
              preview.measurementId === measurementId))
        ) {
          previewSeqRef.current += 1;
          setPreview({ status: "idle" });
        }
        onRefresh();
      },
      (error: unknown) => {
        if (seq !== deleteSeqRef.current) {
          return;
        }
        setDeletingId(null);
        setDeleteError(normalizeStudioError(error));
      },
    );
  };

  return (
    <div className="analysis-stack">
      <section className="card" aria-labelledby="measurements-import-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              Offline import · zero device/simulator reads or writes by analysis
              commands · no playback/capture
            </p>
            <h2 id="measurements-import-heading">Import measurements</h2>
          </div>
          <span className="badge badge-readonly">Uncalibrated / relative</span>
        </div>
        <p className="muted small">
          Import CSV frequency responses or WAV impulses/blocks from local
          files read in the renderer via FileReader, or paste CSV text. No
          file path is sent to the backend. {ANALYTICS_STORAGE_NOTE}
        </p>
        <p className="callout-note">
          <strong>Synthetic demo inputs</strong> are clearly labeled
          SYNTHETIC/nominal and are not hardware captures, measured data or
          calibrated SPL.
        </p>

        <div className="analysis-grid-2">
          <form
            className="analysis-subcard"
            aria-labelledby="measurements-csv-heading"
            onSubmit={submitCsv}
          >
            <h3 id="measurements-csv-heading">CSV response import</h3>
            <p className="muted small">
              Required header columns: <code>frequency_hz</code> and{" "}
              <code>magnitude_db</code> (or <code>magnitude_linear</code>),
              optional front-matter <code>#</code> metadata. Max{" "}
              {MAX_CSV_CONTENT_BYTES} bytes (2 MiB). Levels stay uncalibrated.
            </p>
            <div className="analysis-field-grid">
              <label className="field-label" htmlFor="csv-source-name">
                CSV source name (optional)
                <input
                  id="csv-source-name"
                  className="text-input"
                  type="text"
                  value={csvSourceName}
                  onChange={(event) => setCsvSourceName(event.target.value)}
                  placeholder="e.g. SYNTHETIC-demo-response.csv"
                  disabled={csvBusy}
                />
              </label>
              <label className="field-label" htmlFor="csv-channel-label">
                CSV channel label (optional)
                <input
                  id="csv-channel-label"
                  className="text-input"
                  type="text"
                  value={csvChannelLabel}
                  onChange={(event) => setCsvChannelLabel(event.target.value)}
                  placeholder="e.g. H1"
                  disabled={csvBusy}
                />
              </label>
            </div>
            <label className="field-label" htmlFor="csv-content">
              CSV response text
              <textarea
                id="csv-content"
                className="text-input text-area analysis-csv-textarea"
                value={csvContent}
                onChange={(event) => setCsvContent(event.target.value)}
                placeholder={
                  "# source: my-response\n# sample_rate_hz: 48000\nfrequency_hz,magnitude_db\n100,0\n1000,-1.5"
                }
                disabled={csvBusy}
                rows={7}
              />
            </label>
            {csvFieldError && (
              <p className="field-error" role="alert">
                {csvFieldError}
              </p>
            )}
            <div className="analysis-inline-controls">
              <label className="field-label" htmlFor="csv-file-input">
                Choose CSV file (.csv)
                <input
                  id="csv-file-input"
                  className="text-input"
                  type="file"
                  accept=".csv,text/csv"
                  onChange={(event) => void loadCsvFile(event)}
                  disabled={csvBusy}
                />
              </label>
              <button
                type="button"
                className="button"
                onClick={() => {
                  setCsvContent(SYNTHETIC_DEMO_CSV);
                  setCsvSourceName(SYNTHETIC_DEMO_CSV_SOURCE);
                  setCsvChannelLabel("H1");
                  setCsvFieldError(null);
                  setCsvError(null);
                  setCsvNotice(
                    "Loaded SYNTHETIC nominal demo CSV (not a hardware capture) into the text area — click Import CSV to send it.",
                  );
                }}
                disabled={csvBusy}
              >
                Load SYNTHETIC demo CSV (not hardware capture)
              </button>
            </div>
            <div className="actions">
              <button
                type="submit"
                className="button button--primary"
                disabled={csvBusy}
              >
                {csvBusy ? "Importing CSV…" : "Import CSV response"}
              </button>
            </div>
            {csvNotice && (
              <p className="muted small" role="status" aria-live="polite">
                {csvNotice}
              </p>
            )}
            {csvError && (
              <AnalysisErrorPanel
                title="CSV response import rejected"
                error={csvError}
                note="The payload was not stored; no partial measurement was registered and no device was touched."
              />
            )}
          </form>

          <div
            className="analysis-subcard"
            role="group"
            aria-labelledby="measurements-wav-heading"
          >
            <h3 id="measurements-wav-heading">WAV import</h3>
            <p className="muted small">
              Read locally as an ArrayBuffer and sent as base64; encoded cap{" "}
              {MAX_WAV_BASE64_BYTES} bytes (4 MiB). No audio is played,
              captured or recorded.
            </p>
            <div className="analysis-field-grid">
              <label className="field-label" htmlFor="wav-source-name">
                WAV source name (optional)
                <input
                  id="wav-source-name"
                  className="text-input"
                  type="text"
                  value={wavSourceName}
                  onChange={(event) => setWavSourceName(event.target.value)}
                  placeholder="Defaults to selected file name"
                  disabled={wavBusy}
                />
              </label>
              <label className="field-label" htmlFor="wav-channel-label">
                WAV channel label (optional)
                <input
                  id="wav-channel-label"
                  className="text-input"
                  type="text"
                  value={wavChannelLabel}
                  onChange={(event) => setWavChannelLabel(event.target.value)}
                  placeholder="e.g. REF / SPK"
                  disabled={wavBusy}
                />
              </label>
              <label className="field-label" htmlFor="wav-recording-kind">
                Recording role
                <select
                  id="wav-recording-kind"
                  className="select"
                  value={wavRecordingKind}
                  onChange={(event) =>
                    setWavRecordingKind(
                      event.target.value as MeasurementRecordingKind,
                    )
                  }
                  disabled={wavBusy}
                >
                  <option value="impulse_response">
                    Impulse response (mono)
                  </option>
                  <option value="measurement_block">
                    Measurement block (stereo: ch0 input / ch1 output)
                  </option>
                </select>
              </label>
            </div>
            <label className="field-label" htmlFor="wav-file-input">
              Choose WAV file (.wav)
              <input
                id="wav-file-input"
                className="text-input"
                type="file"
                accept=".wav,audio/wav"
                onChange={handleWavFileChange}
                disabled={wavBusy}
              />
            </label>
            <p className="muted small">
              Mono impulse response for Auto TA; stereo measurement block has
              channel 0 = test input and channel 1 = measured output.
            </p>
            {wavFieldError && (
              <p className="field-error" role="alert">
                {wavFieldError}
              </p>
            )}
            <div className="actions">
              <button
                type="button"
                className="button"
                onClick={importSyntheticPair}
                disabled={wavBusy}
              >
                {wavBusy
                  ? "Importing SYNTHETIC impulse pair…"
                  : "Import SYNTHETIC impulse pair (REF + delayed SPK, not hardware capture)"}
              </button>
            </div>
            {wavNotice && (
              <p className="muted small" role="status" aria-live="polite">
                {wavNotice}
              </p>
            )}
            {wavError && (
              <AnalysisErrorPanel
                title="WAV import rejected"
                error={wavError}
                note="The payload was not stored; no partial measurement was registered and no device was touched."
              />
            )}
          </div>
        </div>
      </section>

      <section className="card" aria-labelledby="measurements-list-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              studio_measurement_list · in-memory session store · non-persistent
            </p>
            <h2 id="measurements-list-heading">Imported measurements</h2>
          </div>
          <div className="tag-row">
            {listState.status === "ready" && (
              <span className="badge badge-neutral">
                {listState.data.count} / {listState.data.maxMeasurements}
              </span>
            )}
            <button
              type="button"
              className="button"
              onClick={onRefresh}
              disabled={listState.status === "loading"}
            >
              {listState.status === "loading"
                ? "Refreshing measurements…"
                : "Refresh measurements"}
            </button>
          </div>
        </div>
        <p className="muted small">
          {ANALYTICS_STORAGE_NOTE} SPL calibration validation is not implemented
          in this offline build; imported measurements are treated as
          uncalibrated relative dB and rows show "calibrated SPL" and
          "calibration validated" as false.
        </p>

        {listState.status === "loading" && (
          <div className="status-card" role="status" aria-live="polite">
            <span className="spinner" aria-hidden="true" />
            <div>
              <h3>Loading imported measurements…</h3>
              <p className="muted small">
                Reading the in-memory session store (read-only; zero device
                access).
              </p>
            </div>
          </div>
        )}

        {listState.status === "error" && (
          <AnalysisErrorPanel
            title="Measurement list unavailable"
            error={listState.error}
            onRetry={onRefresh}
            retryLabel="Retry measurement list"
            note="Listing measurements is offline and read-only; no device access occurs."
          />
        )}

        {listState.status === "ready" && (
          <>
            <dl className="kv-list kv-list--compact">
              <dt>Session store</dt>
              <dd>
                {listState.data.count} of {listState.data.maxMeasurements}{" "}
                entries · {listState.data.totalStoredBytes} of{" "}
                {listState.data.maxTotalBytes} estimated bytes
              </dd>
              <dt>Import caps</dt>
              <dd>
                CSV ≤ {listState.data.maxCsvContentBytes} bytes · WAV base64 ≤{" "}
                {listState.data.maxWavBase64Bytes} bytes · preview ≤{" "}
                {listState.data.maxPreviewPoints} points
              </dd>
              <dt>Persistence</dt>
              <dd>In-memory app session only; lost on exit.</dd>
            </dl>

            {deleteNotice && (
              <p className="callout-note" role="status" aria-live="polite">
                {deleteNotice}
              </p>
            )}
            {deleteError && (
              <AnalysisErrorPanel
                title="Measurement delete failed"
                error={deleteError}
                note="Nothing was deleted; no device or disk write occurred."
              />
            )}

            {listState.data.measurements.length === 0 ? (
              <p className="callout-note" role="status">
                No measurements imported in this app session. Import a CSV
                response above for Auto EQ, or a WAV impulse/block for Auto TA.
              </p>
            ) : (
              <ul className="measurement-list">
                {listState.data.measurements.map((measurement) => (
                  <li key={measurement.measurementId}>
                    <article
                      className="measurement-card"
                      aria-labelledby={`measurement-heading-${measurement.measurementId}`}
                    >
                      <div className="measurement-head">
                        <h3 id={`measurement-heading-${measurement.measurementId}`}>
                          {measurementHeading(measurement)}
                        </h3>
                        <div className="tag-row">
                          <span className="badge badge-neutral">
                            {measurement.kind === "csv_response"
                              ? "CSV response"
                              : "WAV"}
                          </span>
                          {measurement.channelLabel && (
                            <span className="badge badge-neutral">
                              Channel {measurement.channelLabel}
                            </span>
                          )}
                        </div>
                      </div>
                      <dl className="kv-list kv-list--compact">
                        <dt>Source</dt>
                        <dd>
                          {measurement.sourceName} · ID{" "}
                          <code>{measurement.measurementId}</code>
                        </dd>
                        <dt>Recording role</dt>
                        <dd>
                          {measurement.recordingKind ?? "—"} · kind{" "}
                          {measurement.kind}
                        </dd>
                        <dt>Calibration</dt>
                        <dd>
                          calibratedSpl: {String(measurement.calibratedSpl)} ·
                          calibrationValidated:{" "}
                          {String(measurement.calibrationValidated)} · not SPL
                        </dd>
                        {measurement.kind === "csv_response" ? (
                          <>
                            <dt>Frequency points</dt>
                            <dd>
                              {measurement.frequencyCount ?? "—"} points ·{" "}
                              {formatNumber(measurement.frequencyMinHz, 2)}–
                              {formatNumber(measurement.frequencyMaxHz, 2)} Hz
                            </dd>
                            <dt>Magnitude / phase</dt>
                            <dd>
                              {measurement.magnitudeUnit ?? "—"} · phase{" "}
                              {measurement.hasPhase === null
                                ? "—"
                                : measurement.hasPhase
                                  ? measurement.phaseUnit ?? "present"
                                  : "none"}
                            </dd>
                            <dt>Sample rate</dt>
                            <dd>
                              {measurement.sampleRateHz === null
                                ? "not declared"
                                : `${formatNumber(measurement.sampleRateHz, 3)} Hz`}
                            </dd>
                          </>
                        ) : (
                          <>
                            <dt>WAV format</dt>
                            <dd>
                              {measurement.channelCount ?? "—"} channels ·{" "}
                              {measurement.bitsPerSample ?? "—"} bit ·{" "}
                              {measurement.encoding ?? "—"} ·{" "}
                              {formatNumber(measurement.sampleRateHz, 3)} Hz
                            </dd>
                            <dt>Frames / duration</dt>
                            <dd>
                              {measurement.frameCount ?? "—"} frames ·{" "}
                              {measurement.durationSeconds === null
                              ? "—"
                              : formatNumber(
                                  measurement.durationSeconds * 1000,
                                  3,
                                )}{" "}
                              ms · peak |x|{" "}
                              {formatNumber(measurement.peakAbs, 6)}
                            </dd>
                          </>
                        )}
                        <dt>Warnings</dt>
                        <dd>
                          {measurement.warnings.length === 0
                            ? "none"
                            : measurement.warnings.join("; ")}
                        </dd>
                      </dl>
                      <div className="measurement-actions">
                        <button
                          type="button"
                          className="button"
                          onClick={() =>
                            requestPreview(measurement.measurementId)
                          }
                          disabled={
                            preview.status === "loading" &&
                            preview.measurementId === measurement.measurementId
                          }
                        >
                          Preview {measurement.measurementId}
                        </button>
                        {confirmingId === measurement.measurementId ? (
                          <div
                            className="inline-confirm measurement-confirm"
                            role="group"
                            aria-label={`Confirm delete ${measurement.measurementId}`}
                          >
                            <p>
                              Delete <code>{measurement.measurementId}</code>{" "}
                              from the in-memory session store? The device and
                              disk are not touched; this cannot be undone.
                            </p>
                            <div className="actions">
                              <button
                                type="button"
                                className="button button--danger"
                                onClick={() =>
                                  confirmDelete(measurement.measurementId)
                                }
                                disabled={deletingId !== null}
                              >
                                {deletingId === measurement.measurementId
                                  ? "Deleting…"
                                  : `Confirm delete ${measurement.measurementId}`}
                              </button>
                              <button
                                type="button"
                                className="button"
                                onClick={() => setConfirmingId(null)}
                                disabled={deletingId !== null}
                              >
                                Cancel delete {measurement.measurementId}
                              </button>
                            </div>
                          </div>
                        ) : (
                          <button
                            type="button"
                            className="button button--danger"
                            onClick={() => {
                              setDeleteError(null);
                              setDeleteNotice(null);
                              setConfirmingId(measurement.measurementId);
                            }}
                            disabled={deletingId !== null}
                          >
                            Delete {measurement.measurementId}
                          </button>
                        )}
                      </div>
                    </article>
                  </li>
                ))}
              </ul>
            )}
          </>
        )}
      </section>

      <section className="card" aria-labelledby="measurement-preview-heading">
        <div className="card-header">
          <div>
            <p className="card-kicker">
              studio_measurement_preview · bounded ≤256 points · read-only
            </p>
            <h2 id="measurement-preview-heading">Measurement preview</h2>
          </div>
          <span className="badge badge-neutral">Nominal / uncalibrated</span>
        </div>

        {preview.status === "idle" && (
          <p className="muted small" role="status">
            Select <strong>Preview</strong> on an imported measurement to view
            bounded metadata, an uncalibrated chart and a data table. No audio
            is played or captured.
          </p>
        )}

        {preview.status === "loading" && (
          <div className="status-card" role="status" aria-live="polite">
            <span className="spinner" aria-hidden="true" />
            <div>
              <h3>Loading preview for {preview.measurementId}…</h3>
              <p className="muted small">
                Bounded point preview; no device access.
              </p>
            </div>
          </div>
        )}

        {preview.status === "error" && (
          <AnalysisErrorPanel
            title={`Preview unavailable for ${preview.measurementId}`}
            error={preview.error}
            onRetry={() => requestPreview(preview.measurementId)}
            retryLabel={`Retry preview ${preview.measurementId}`}
            note="Preview is read-only and offline."
          />
        )}

        {preview.status === "ready" && (
          <PreviewContent data={preview.data} />
        )}
      </section>
    </div>
  );
}

function PreviewContent({ data }: { data: MeasurementPreviewResponse }) {
  const { measurement, preview } = data;
  const csvExports = [
    {
      key: "preview-meta",
      label: "Preview metadata JSON",
      filename: `${measurement.measurementId}-preview-metadata.json`,
      mimeType: "application/json",
      content: JSON.stringify(
        {
          measurement,
          preview: {
            kind: preview.kind,
            maxPoints: preview.maxPoints,
            totalPoints: preview.totalPoints,
            returnedPoints: preview.returnedPoints,
            channelIndex: preview.channelIndex,
          },
          policy: {
            uncalibratedRelative: true,
            calibratedSpl: false,
            audioPlayback: false,
            deviceWrites: false,
          },
        },
        null,
        2,
      ),
    },
  ];

  return (
    <div className="analysis-stack">
      <div className="tag-row">
        <span className="badge badge-readonly">
          {preview.kind === "frequency_response"
            ? "Frequency response (log-f Hz vs dB)"
            : "Waveform (channel 0 amplitude vs time)"}
        </span>
        <span className="badge badge-neutral">
          {preview.returnedPoints} / {preview.totalPoints} points (cap{" "}
          {preview.maxPoints})
        </span>
        {preview.channelIndex !== null && (
          <span className="badge badge-neutral">
            channel index {preview.channelIndex}
          </span>
        )}
      </div>
      <h3>
        {measurement.measurementId} · {measurement.sourceName}
      </h3>
      <p className="callout-note">
        <strong>Uncalibrated/nominal preview.</strong>{" "}
        {measurement.kind === "csv_response"
          ? "Magnitude is relative (not SPL); the chart is a log-frequency magnitude preview, not a hardware or DSP verification."
          : "Channel-0 amplitude versus time; this is an imported file slice, not playback, capture or calibrated SPL."}
      </p>

      {preview.kind === "frequency_response" ? (
        <FrequencyPreviewChart points={preview.frequencyPoints} />
      ) : (
        <WaveformPreviewChart points={preview.waveformPoints} />
      )}

      {preview.kind === "frequency_response" ? (
        <details className="disclosure">
          <summary>
            Show frequency preview data table ({preview.frequencyPoints.length}{" "}
            points)
          </summary>
          <div
            className="table-scroll"
            role="region"
            aria-label="Frequency preview data table"
            tabIndex={0}
          >
            <table className="data-table">
              <caption>
                Bounded CSV preview points (uncalibrated relative magnitude)
              </caption>
              <thead>
                <tr>
                  <th scope="col">Frequency (Hz)</th>
                  <th scope="col">Magnitude (dB, relative)</th>
                </tr>
              </thead>
              <tbody>
                {preview.frequencyPoints.map((point, index) => (
                  <tr key={`${index}-${point.frequencyHz}`}>
                    <td>{formatNumber(point.frequencyHz, 3)}</td>
                    <td>
                      {point.magnitudeDb === null
                        ? "null (non-finite linear)"
                        : formatNumber(point.magnitudeDb, 4)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </details>
      ) : (
        <details className="disclosure">
          <summary>
            Show waveform preview data table ({preview.waveformPoints.length}{" "}
            points)
          </summary>
          <div
            className="table-scroll"
            role="region"
            aria-label="Waveform preview data table"
            tabIndex={0}
          >
            <table className="data-table">
              <caption>
                Bounded channel-0 waveform preview points (amplitude vs time)
              </caption>
              <thead>
                <tr>
                  <th scope="col">Time (s)</th>
                  <th scope="col">Amplitude (relative)</th>
                </tr>
              </thead>
              <tbody>
                {preview.waveformPoints.map((point, index) => (
                  <tr key={`${index}-${point.timeSeconds}`}>
                    <td>{formatNumber(point.timeSeconds, 7)}</td>
                    <td>{formatNumber(point.amplitude, 6)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </details>
      )}

      <AnalysisExports
        title="Preview metadata export"
        items={csvExports}
        note="Copies/downloads only the returned metadata string browser-side (browser Copy/Download; the browser may save the file where you choose); no backend file write."
      />
    </div>
  );
}

function FrequencyPreviewChart({
  points,
}: {
  points: CsvPreviewPointDto[];
}) {
  const valid = points.filter(
    (point) =>
      point.frequencyHz > 0 &&
      Number.isFinite(point.frequencyHz) &&
      point.magnitudeDb !== null &&
      Number.isFinite(point.magnitudeDb),
  );
  const width = 720;
  const height = 260;
  const margin = { left: 60, right: 20, top: 18, bottom: 42 };
  const plotW = width - margin.left - margin.right;
  const plotH = height - margin.top - margin.bottom;
  const values = valid.map((point) => point.magnitudeDb as number);
  const minDb = values.length ? Math.min(...values) : -1;
  const maxDb = values.length ? Math.max(...values) : 1;
  const span = Math.max(1, maxDb - minDb);
  const yMin = minDb - span * 0.1;
  const yMax = maxDb + span * 0.1;
  const logMin = valid.length
    ? Math.log10(Math.min(...valid.map((p) => p.frequencyHz)))
    : 2;
  const logMax = valid.length
    ? Math.log10(Math.max(...valid.map((p) => p.frequencyHz)))
    : 4;
  const xSpan = Math.max(logMax - logMin, 0.001);
  const xFor = (freq: number) =>
    margin.left + ((Math.log10(freq) - logMin) / xSpan) * plotW;
  const yFor = (db: number) =>
    margin.top + (1 - (db - yMin) / (yMax - yMin)) * plotH;

  const segments: string[] = [];
  let current: string[] = [];
  for (const point of points) {
    if (
      point.frequencyHz > 0 &&
      Number.isFinite(point.frequencyHz) &&
      point.magnitudeDb !== null &&
      Number.isFinite(point.magnitudeDb)
    ) {
      const cmd = current.length === 0 ? "M" : "L";
      current.push(
        `${cmd}${xFor(point.frequencyHz).toFixed(2)},${yFor(point.magnitudeDb).toFixed(2)}`,
      );
    } else if (current.length > 0) {
      segments.push(current.join(" "));
      current = [];
    }
  }
  if (current.length > 0) {
    segments.push(current.join(" "));
  }

  const yTicks = [yMin, yMin + (yMax - yMin) / 2, yMax];
  const xTicks = [0, 1, 2].map((index) => logMin + (xSpan * index) / 2);

  return (
    <figure className="analysis-figure">
      <svg
        className="analysis-chart-svg"
        viewBox={`0 0 ${width} ${height}`}
        role="img"
        aria-labelledby="csv-preview-chart-title csv-preview-chart-desc"
      >
        <title id="csv-preview-chart-title">
          CSV frequency response preview (uncalibrated dB vs log frequency)
        </title>
        <desc id="csv-preview-chart-desc">
          Log-frequency magnitude chart with {valid.length} finite points out of{" "}
          {points.length}. Relative uncalibrated levels; no SPL calibration.
        </desc>
        <rect
          className="analysis-chart-plot"
          x={margin.left}
          y={margin.top}
          width={plotW}
          height={plotH}
        />
        {yTicks.map((tick, index) => (
          <g key={`y-${index}`}>
            <line
              className="analysis-chart-grid"
              x1={margin.left}
              x2={margin.left + plotW}
              y1={yFor(tick)}
              y2={yFor(tick)}
            />
            <text
              className="analysis-chart-label"
              x={margin.left - 8}
              y={yFor(tick) + 4}
              textAnchor="end"
            >
              {tick.toFixed(1)}
            </text>
          </g>
        ))}
        {xTicks.map((tick, index) => {
          const freq = 10 ** tick;
          return (
            <g key={`x-${index}`}>
              <line
                className="analysis-chart-grid"
                x1={xFor(freq)}
                x2={xFor(freq)}
                y1={margin.top}
                y2={margin.top + plotH}
              />
              <text
                className="analysis-chart-label"
                x={xFor(freq)}
                y={margin.top + plotH + 18}
                textAnchor="middle"
              >
                {freq >= 1000
                  ? `${(freq / 1000).toFixed(1)}k`
                  : freq.toFixed(0)}
              </text>
            </g>
          );
        })}
        <text
          className="analysis-chart-label"
          x={margin.left + plotW / 2}
          y={height - 6}
          textAnchor="middle"
        >
          Frequency (Hz, log)
        </text>
        <text
          className="analysis-chart-label"
          x={14}
          y={margin.top + plotH / 2}
          textAnchor="middle"
          transform={`rotate(-90 14 ${margin.top + plotH / 2})`}
        >
          Magnitude (dB, relative)
        </text>
        {segments.map((segment, index) => (
          <path
            key={`seg-${index}`}
            className="analysis-chart-curve"
            d={segment}
          />
        ))}
      </svg>
      <figcaption className="muted small">
        Uncalibrated/nominal relative frequency response (log frequency).
        Missing/non-finite points are skipped, never interpolated; not SPL and
        not a measured before/after or DSP verification.
      </figcaption>
    </figure>
  );
}

function WaveformPreviewChart({ points }: { points: WavPreviewPointDto[] }) {
  const width = 720;
  const height = 260;
  const margin = { left: 60, right: 20, top: 18, bottom: 42 };
  const plotW = width - margin.left - margin.right;
  const plotH = height - margin.top - margin.bottom;
  const valid = points.filter(
    (point) =>
      Number.isFinite(point.timeSeconds) && Number.isFinite(point.amplitude),
  );
  const minT = valid.length ? Math.min(...valid.map((p) => p.timeSeconds)) : 0;
  const maxT = valid.length ? Math.max(...valid.map((p) => p.timeSeconds)) : 1;
  const tSpan = Math.max(maxT - minT, 1e-9);
  const maxAbs = Math.max(
    1e-6,
    ...valid.map((point) => Math.abs(point.amplitude)),
  );
  const yFor = (amp: number) =>
    margin.top + (1 - (amp / maxAbs + 1) / 2) * plotH;
  const xFor = (time: number) =>
    margin.left + ((time - minT) / tSpan) * plotW;
  const path = valid
    .map(
      (point, index) =>
        `${index === 0 ? "M" : "L"}${xFor(point.timeSeconds).toFixed(2)},${yFor(point.amplitude).toFixed(2)}`,
    )
    .join(" ");

  return (
    <figure className="analysis-figure">
      <svg
        className="analysis-chart-svg"
        viewBox={`0 0 ${width} ${height}`}
        role="img"
        aria-labelledby="wav-preview-chart-title wav-preview-chart-desc"
      >
        <title id="wav-preview-chart-title">
          WAV waveform preview (channel 0 amplitude vs time)
        </title>
        <desc id="wav-preview-chart-desc">
          Bounded waveform chart with {valid.length} points over{" "}
          {maxT - minT} seconds. Not playback or calibrated SPL.
        </desc>
        <rect
          className="analysis-chart-plot"
          x={margin.left}
          y={margin.top}
          width={plotW}
          height={plotH}
        />
        {[-1, 0, 1].map((fraction) => (
          <g key={`y-${fraction}`}>
            <line
              className={
                fraction === 0
                  ? "analysis-chart-grid analysis-chart-grid--zero"
                  : "analysis-chart-grid"
              }
              x1={margin.left}
              x2={margin.left + plotW}
              y1={yFor(fraction * maxAbs)}
              y2={yFor(fraction * maxAbs)}
            />
            <text
              className="analysis-chart-label"
              x={margin.left - 8}
              y={yFor(fraction * maxAbs) + 4}
              textAnchor="end"
            >
              {(fraction * maxAbs).toFixed(3)}
            </text>
          </g>
        ))}
        <text
          className="analysis-chart-label"
          x={margin.left}
          y={margin.top + plotH + 18}
          textAnchor="start"
        >
          {minT.toFixed(4)} s
        </text>
        <text
          className="analysis-chart-label"
          x={margin.left + plotW}
          y={margin.top + plotH + 18}
          textAnchor="end"
        >
          {maxT.toFixed(4)} s
        </text>
        <text
          className="analysis-chart-label"
          x={margin.left + plotW / 2}
          y={height - 6}
          textAnchor="middle"
        >
          Time (s)
        </text>
        <text
          className="analysis-chart-label"
          x={14}
          y={margin.top + plotH / 2}
          textAnchor="middle"
          transform={`rotate(-90 14 ${margin.top + plotH / 2})`}
        >
          Amplitude (relative)
        </text>
        {path && (
          <path className="analysis-chart-curve" d={path} />
        )}
      </svg>
      <figcaption className="muted small">
        Channel-0 waveform/impulse amplitude preview (bounded points). No
        audio playback or capture; relative amplitude, not calibrated SPL.
      </figcaption>
    </figure>
  );
}
