import { describe, expect, it } from "vitest";

import acousticProposalGolden from "../../contracts/auto_ta_acoustic_proposal.json";
import acousticRefusalGolden from "../../contracts/auto_ta_acoustic_refusal.json";
import autoEqProposalGolden from "../../contracts/auto_eq_proposal.json";
import autoEqRefusalGolden from "../../contracts/auto_eq_refusal.json";
import manualProposalGolden from "../../contracts/auto_ta_manual_proposal.json";
import manualRefusalGolden from "../../contracts/auto_ta_manual_refusal.json";
import errorIncompatibleGolden from "../../contracts/error_incompatible_measurement.json";
import errorInvalidAnalysisGolden from "../../contracts/error_invalid_analysis_request.json";
import errorInvalidMeasurementIdGolden from "../../contracts/error_invalid_measurement_id.json";
import errorCsvImportGolden from "../../contracts/error_measurement_import_rejected_csv.json";
import errorWavImportGolden from "../../contracts/error_measurement_import_rejected_wav.json";
import errorNotFoundGolden from "../../contracts/error_measurement_not_found.json";
import deleteGolden from "../../contracts/measurement_delete.json";
import csvImportGolden from "../../contracts/measurement_import_csv.json";
import wavImportGolden from "../../contracts/measurement_import_wav.json";
import listGolden from "../../contracts/measurement_list.json";
import previewCsvGolden from "../../contracts/measurement_preview_csv.json";
import previewWavGolden from "../../contracts/measurement_preview_wav.json";
import type {
  AutoEqBandSummaryDto,
  AutoEqFlagsSummaryDto,
  AutoEqMetricsSummaryDto,
  AutoEqResidualIssueDto,
  AutoEqResponse,
  AutoEqSummaryDto,
  AutoTaAcousticResponse,
  AutoTaAcousticSummaryDto,
  AutoTaAmbiguitySummaryDto,
  AutoTaCalibrationSummaryDto,
  AutoTaChannelSummaryDto,
  AutoTaConfidenceSummaryDto,
  AutoTaDriftSummaryDto,
  AutoTaManualResponse,
  ManualChannelSummaryDto,
  ManualTaSummaryDto,
  CsvPreviewPointDto,
  MeasurementDeleteResponse,
  MeasurementImportResponse,
  MeasurementListResponse,
  MeasurementPreviewResponse,
  MeasurementSummaryDto,
  RawDelayMappingSummaryDto,
  RefusalSummaryDto,
  RoundingDto,
  TaFlagsSummaryDto,
  WavPreviewPointDto,
} from "../api/types";

function exactKeys<Interface>() {
  return <const Keys extends readonly (keyof Interface)[]>(
    keys: Keys &
      (Exclude<keyof Interface, Keys[number]> extends never ? unknown : never),
  ) => keys;
}

type JsonObject = Record<string, unknown>;

function asObject(value: unknown, label: string): JsonObject {
  expect(value, `${label} must be an object`).toBeTypeOf("object");
  expect(value, `${label} must not be null`).not.toBeNull();
  return value as JsonObject;
}

function assertKeys(
  value: unknown,
  expected: readonly string[],
  label: string,
): JsonObject {
  const object = asObject(value, label);
  expect(Object.keys(object).sort(), `${label} keys`).toEqual([...expected].sort());
  return object;
}

function assertNoTruthyProofClaims(value: unknown, label: string): void {
  const forbidden = new Set([
    "persistedVerified",
    "dspEffectVerified",
    "hardwareValidated",
    "writesPerformed",
    "stateMutated",
    "hardwareAccess",
    "networkAccess",
    "hardwareWriteAttempted",
  ]);
  if (Array.isArray(value)) {
    for (const item of value) assertNoTruthyProofClaims(item, label);
    return;
  }
  if (value && typeof value === "object") {
    for (const [key, child] of Object.entries(value as JsonObject)) {
      if (forbidden.has(key)) {
        expect(child, `${label}: forbidden truthy ${key}`).not.toBe(true);
      }
      assertNoTruthyProofClaims(child, label);
    }
  }
}

const MEASUREMENT_KEYS = exactKeys<MeasurementSummaryDto>()([
  "measurementId",
  "kind",
  "sourceName",
  "channelLabel",
  "frequencyCount",
  "frequencyMinHz",
  "frequencyMaxHz",
  "magnitudeUnit",
  "phaseUnit",
  "hasPhase",
  "sampleRateHz",
  "recordingKind",
  "channelCount",
  "frameCount",
  "durationSeconds",
  "encoding",
  "bitsPerSample",
  "peakAbs",
  "calibratedSpl",
  "calibrationValidated",
  "warnings",
]);
const MEASUREMENT_IMPORT_KEYS = exactKeys<MeasurementImportResponse>()([
  "ok",
  "simulated",
  "offlineAnalysis",
  "transport",
  "measurement",
  "writesAttempted",
  "a1Frames",
  "a2Frames",
  "hardwareAccess",
  "networkAccess",
  "hardwareValidated",
  "warnings",
  "limitations",
]);
const MEASUREMENT_LIST_KEYS = exactKeys<MeasurementListResponse>()([
  "ok",
  "simulated",
  "offlineAnalysis",
  "transport",
  "count",
  "totalStoredBytes",
  "maxMeasurements",
  "maxTotalBytes",
  "maxCsvContentBytes",
  "maxWavBase64Bytes",
  "maxPreviewPoints",
  "measurements",
  "writesAttempted",
  "a1Frames",
  "a2Frames",
  "hardwareAccess",
  "networkAccess",
  "hardwareValidated",
  "warnings",
  "limitations",
]);
const MEASUREMENT_PREVIEW_KEYS = exactKeys<MeasurementPreviewResponse>()([
  "ok",
  "simulated",
  "offlineAnalysis",
  "transport",
  "measurement",
  "preview",
  "writesAttempted",
  "a1Frames",
  "a2Frames",
  "hardwareAccess",
  "networkAccess",
  "hardwareValidated",
  "warnings",
  "limitations",
]);
const PREVIEW_KEYS = [
  "kind",
  "maxPoints",
  "totalPoints",
  "returnedPoints",
  "channelIndex",
  "frequencyPoints",
  "waveformPoints",
] as const;
const CSV_POINT_KEYS = exactKeys<CsvPreviewPointDto>()([
  "frequencyHz",
  "magnitudeDb",
]);
const WAV_POINT_KEYS = exactKeys<WavPreviewPointDto>()([
  "timeSeconds",
  "amplitude",
]);
const MEASUREMENT_DELETE_KEYS = exactKeys<MeasurementDeleteResponse>()([
  "ok",
  "simulated",
  "offlineAnalysis",
  "transport",
  "deletedMeasurementId",
  "remainingCount",
  "writesAttempted",
  "a1Frames",
  "a2Frames",
  "hardwareAccess",
  "networkAccess",
  "hardwareValidated",
  "warnings",
  "limitations",
]);

const REFUSAL_KEYS = exactKeys<RefusalSummaryDto>()([
  "reasons",
  "proposalCreated",
  "hardwareWriteAttempted",
  "autoApply",
  "policyNote",
]);
const RAW_MAPPING_KEYS = exactKeys<RawDelayMappingSummaryDto>()([
  "model",
  "modelLabel",
  "evidenceLabel",
  "candidateRaw",
  "raw",
  "rawInTransportRange",
  "decodedDelayMs",
  "quantizationErrorMs",
  "inVerifiedPolicySet",
  "applyPolicyValid",
  "issues",
]);
const ROUNDING_KEYS = exactKeys<RoundingDto>()([
  "msDecimals",
  "distanceDecimals",
]);
const TA_FLAGS_KEYS = exactKeys<TaFlagsSummaryDto>()([
  "proposalOnly",
  "requiresUserReview",
  "autoApply",
  "hardwareGateRequired",
  "measuredBeforeAfter",
  "dspEffectVerified",
  "hardwareValidated",
  "modelLabel",
  "hypothesisLabel",
]);
const AUTO_EQ_FLAGS_KEYS = exactKeys<AutoEqFlagsSummaryDto>()([
  "proposalOnly",
  "requiresUserReview",
  "autoApply",
  "hardwareGateRequired",
  "measuredBeforeAfter",
  "dspEffectVerified",
  "hardwareValidated",
  "modelLabel",
  "modelClassification",
  "inputCalibratedSpl",
]);
const AUTO_EQ_BAND_KEYS = exactKeys<AutoEqBandSummaryDto>()([
  "proposedSlot",
  "frequencyHz",
  "gainDb",
  "bandwidthOct",
  "q",
  "direction",
]);
const AUTO_EQ_METRICS_KEYS = exactKeys<AutoEqMetricsSummaryDto>()([
  "baselineWeightedRmsErrorDb",
  "proposedWeightedRmsErrorDb",
  "weightedRmsImprovementDb",
  "baselineMaxAbsErrorDb",
  "proposedMaxAbsErrorDb",
  "maxAbsImprovementDb",
  "baselineMinResidualDb",
  "baselineMaxResidualDb",
  "proposedMinResidualDb",
  "proposedMaxResidualDb",
  "totalPositiveGainDb",
  "predictedMaxBoostDb",
]);
const AUTO_EQ_RESIDUAL_KEYS = exactKeys<AutoEqResidualIssueDto>()([
  "frequencyHz",
  "residualDb",
  "magnitudeDb",
  "regionMinHz",
  "regionMaxHz",
  "regionWidthOct",
  "reason",
]);
const AUTO_EQ_SUMMARY_KEYS = exactKeys<AutoEqSummaryDto>()([
  "channelLabel",
  "sampleRateHz",
  "targetSource",
  "targetLabel",
  "targetOverridesGlobal",
  "filterCount",
  "bands",
  "status",
  "stopReason",
  "metrics",
  "residualIssues",
  "uncertaintyConfidence",
  "calibratedSpl",
  "uncalibratedRelative",
  "warnings",
  "flags",
]);
const AUTO_EQ_RESPONSE_KEYS = exactKeys<AutoEqResponse>()([
  "ok",
  "simulated",
  "offlineAnalysis",
  "transport",
  "status",
  "proposalOnly",
  "autoApply",
  "requiresUserReview",
  "hardwareGateRequired",
  "writesAttempted",
  "a1Frames",
  "a2Frames",
  "hardwareAccess",
  "networkAccess",
  "hardwareValidated",
  "proposalJson",
  "refusalJson",
  "exportCsv",
  "diagnosticsCsv",
  "refusalReasons",
  "refusal",
  "summary",
  "warnings",
  "limitations",
]);
const MANUAL_SUMMARY_KEYS = exactKeys<ManualTaSummaryDto>()([
  "proposalVersion",
  "speedOfSoundMps",
  "temperatureC",
  "distanceUnit",
  "displayUnit",
  "rounding",
  "referenceMode",
  "referenceChannel",
  "referenceDistanceM",
  "encodingModel",
  "allChannelsApplyPolicyValid",
  "channels",
  "warnings",
  "flags",
]);
const MANUAL_CHANNEL_KEYS = exactKeys<ManualChannelSummaryDto>()([
  "channel",
  "isReference",
  "inputDistanceValue",
  "inputDistanceUnit",
  "distanceM",
  "proposedElectronicDelayMs",
  "acousticArrivalOffsetVsReferenceMs",
  "proposedElectronicDelaySeconds",
  "delayCm",
  "delayInches",
  "displayUnit",
  "displayValue",
  "displayText",
  "crossoverGroupDelayIncluded",
  "selectedRaw",
  "core48kRaw",
  "dcp680Raw",
  "applyPolicyValid",
  "issues",
]);
const MANUAL_RESPONSE_KEYS = exactKeys<AutoTaManualResponse>()([
  "ok",
  "simulated",
  "offlineAnalysis",
  "transport",
  "status",
  "proposalOnly",
  "autoApply",
  "requiresUserReview",
  "hardwareGateRequired",
  "writesAttempted",
  "a1Frames",
  "a2Frames",
  "hardwareAccess",
  "networkAccess",
  "hardwareValidated",
  "proposalJson",
  "refusalJson",
  "exportCsv",
  "refusalReasons",
  "refusal",
  "summary",
  "warnings",
  "limitations",
]);
const ACOUSTIC_RESPONSE_KEYS = exactKeys<AutoTaAcousticResponse>()([
  "ok",
  "simulated",
  "offlineAnalysis",
  "transport",
  "status",
  "proposalOnly",
  "autoApply",
  "requiresUserReview",
  "hardwareGateRequired",
  "writesAttempted",
  "a1Frames",
  "a2Frames",
  "hardwareAccess",
  "networkAccess",
  "hardwareValidated",
  "proposalJson",
  "refusalJson",
  "exportCsv",
  "repeatDiagnosticsCsv",
  "refusalReasons",
  "refusal",
  "summary",
  "warnings",
  "limitations",
]);
const ACOUSTIC_SUMMARY_KEYS = exactKeys<AutoTaAcousticSummaryDto>()([
  "proposalVersion",
  "sampleRateHz",
  "referenceChannel",
  "referenceMeasurementId",
  "calibration",
  "encodingModel",
  "allChannelsApplyPolicyValid",
  "channels",
  "warnings",
  "flags",
]);
const ACOUSTIC_CALIBRATION_KEYS = exactKeys<AutoTaCalibrationSummaryDto>()([
  "calibrationMode",
  "loopbackCalibrated",
  "loopbackLatencyMs",
  "referenceValidated",
  "commonClockSession",
  "sequentialCapture",
  "sequentialDriftBoundMs",
  "latencyUncertaintyMs",
  "maxLatencyUncertaintyMs",
  "bluetoothPath",
  "commonPathLatencyCancelsInRelativeDifference",
  "absoluteLatencyClaimed",
]);
const ACOUSTIC_CHANNEL_KEYS = exactKeys<AutoTaChannelSummaryDto>()([
  "channel",
  "isReference",
  "repeatCount",
  "estimatedRelativeDelayMs",
  "proposedElectronicDelayMs",
  "acousticArrivalOffsetVsReferenceMs",
  "equivalentDistanceM",
  "crossoverGroupDelaySeparated",
  "applyPolicyValid",
  "selectedRaw",
  "core48kRaw",
  "dcp680Raw",
  "issues",
  "confidence",
  "ambiguity",
  "drift",
]);
const ACOUSTIC_CONFIDENCE_KEYS = exactKeys<AutoTaConfidenceSummaryDto>()([
  "repeatCount",
  "meanDelayMs",
  "minRepeatDelayMs",
  "maxRepeatDelayMs",
  "repeatSpreadMs",
  "repeatStdDevMs",
  "minPeakCorrelationAbs",
  "maxPeakCorrelationAbs",
  "meanPeakCorrelationAbs",
  "worstPeakToSidelobeRatioDb",
  "meanPeakToSidelobeRatioDb",
  "minReferenceEffectiveSnrDb",
  "minChannelEffectiveSnrDb",
  "qualityLabel",
  "repeatDelaysMs",
]);
const ACOUSTIC_AMBIGUITY_KEYS = exactKeys<AutoTaAmbiguitySummaryDto>()([
  "minPeakCorrelationAbs",
  "minRequiredPeakCorrelation",
  "worstPeakToSidelobeRatioDb",
  "minRequiredPeakToSidelobeRatioDb",
  "conclusive",
]);
const ACOUSTIC_DRIFT_KEYS = exactKeys<AutoTaDriftSummaryDto>()([
  "sequentialCapture",
  "sequentialDriftBoundMs",
  "measuredRepeatSpreadMs",
  "maxRepeatSpreadMs",
  "driftWithinBound",
]);

describe("P4-04a measurement and analysis contract goldens", () => {
  it("pins measurement import/list/preview/delete envelopes and exact keys", () => {
    const csv = assertKeys(csvImportGolden, MEASUREMENT_IMPORT_KEYS, "csv import");
    assertNoTruthyProofClaims(csv, "csv import");
    const csvMeasurement = assertKeys(
      csv.measurement,
      MEASUREMENT_KEYS,
      "csv measurement",
    );
    expect(csvMeasurement.kind).toBe("csv_response");
    expect(csvMeasurement.calibratedSpl).toBe(false);
    expect(csvMeasurement.calibrationValidated).toBe(false);
    expect(csv.writesAttempted).toBe(0);
    expect(csv.a1Frames).toBe(0);
    expect(csv.a2Frames).toBe(0);
    expect(csv.proposalJson).toBeUndefined();

    const wav = assertKeys(wavImportGolden, MEASUREMENT_IMPORT_KEYS, "wav import");
    const wavMeasurement = assertKeys(
      wav.measurement,
      MEASUREMENT_KEYS,
      "wav measurement",
    );
    expect(wavMeasurement.kind).toBe("wav");
    expect(wavMeasurement.recordingKind).toBe("impulse_response");
    expect(wavMeasurement.calibratedSpl).toBe(false);

    const list = assertKeys(listGolden, MEASUREMENT_LIST_KEYS, "list");
    const measurements = list.measurements as unknown[];
    expect(measurements).toHaveLength(2);
    for (const [index, item] of measurements.entries()) {
      assertKeys(item, MEASUREMENT_KEYS, `list item ${index}`);
    }

    for (const [name, golden, pointKeys] of [
      ["preview csv", previewCsvGolden, CSV_POINT_KEYS],
      ["preview wav", previewWavGolden, WAV_POINT_KEYS],
    ] as const) {
      const response = assertKeys(golden, MEASUREMENT_PREVIEW_KEYS, name);
      assertKeys(response.measurement, MEASUREMENT_KEYS, `${name} measurement`);
      const preview = assertKeys(response.preview, PREVIEW_KEYS, `${name} preview`);
      const pointsKey =
        preview.kind === "waveform" ? "waveformPoints" : "frequencyPoints";
      const points = preview[pointsKey] as unknown[];
      expect(points.length).toBeGreaterThan(0);
      expect(points.length).toBeLessThanOrEqual(256);
      for (const [index, point] of points.entries()) {
        assertKeys(point, pointKeys, `${name} point ${index}`);
      }
    }

    const deleted = assertKeys(deleteGolden, MEASUREMENT_DELETE_KEYS, "delete");
    expect(deleted.deletedMeasurementId).toBe("m1");
    expect(deleted.writesAttempted).toBe(0);
  });

  it("pins Auto EQ proposal/refusal envelopes and summary exact keys", () => {
    const proposal = assertKeys(
      autoEqProposalGolden,
      AUTO_EQ_RESPONSE_KEYS,
      "auto eq proposal",
    );
    assertNoTruthyProofClaims(proposal, "auto eq proposal");
    expect(proposal.status).toBe("proposal");
    expect(proposal.proposalJson).toBeTypeOf("string");
    expect((proposal as Record<string, unknown>).exportJson).toBeUndefined();
    expect(proposal.refusalJson).toBeNull();
    expect(proposal.refusal).toBeNull();
    expect(proposal.writesAttempted).toBe(0);
    const summary = assertKeys(
      proposal.summary,
      AUTO_EQ_SUMMARY_KEYS,
      "auto eq summary",
    );
    assertKeys(summary.flags, AUTO_EQ_FLAGS_KEYS, "auto eq flags");
    assertKeys(summary.metrics, AUTO_EQ_METRICS_KEYS, "auto eq metrics");
    const bands = summary.bands as unknown[];
    for (const [index, band] of bands.entries()) {
      assertKeys(band, AUTO_EQ_BAND_KEYS, `auto eq band ${index}`);
    }
    const issues = summary.residualIssues as unknown[];
    for (const [index, issue] of issues.entries()) {
      assertKeys(issue, AUTO_EQ_RESIDUAL_KEYS, `auto eq residual ${index}`);
    }
    expect((summary.flags as JsonObject).autoApply).toBe(false);
    expect((summary.flags as JsonObject).hardwareGateRequired).toBe(true);
    expect((summary.flags as JsonObject).hardwareValidated).toBe(false);
    expect((summary.flags as JsonObject).proposalOnly).toBe(true);

    const refusal = assertKeys(
      autoEqRefusalGolden,
      AUTO_EQ_RESPONSE_KEYS,
      "auto eq refusal",
    );
    assertNoTruthyProofClaims(refusal, "auto eq refusal");
    expect(refusal.status).toBe("refused");
    expect(refusal.proposalJson).toBeNull();
    expect(refusal.summary).toBeNull();
    expect(refusal.exportCsv).toBeNull();
    expect(refusal.diagnosticsCsv).toBeNull();
    assertKeys(refusal.refusal, REFUSAL_KEYS, "auto eq refusal summary");
  });

  it("pins manual TA proposal/refusal envelopes and summary exact keys", () => {
    const proposal = assertKeys(
      manualProposalGolden,
      MANUAL_RESPONSE_KEYS,
      "manual proposal",
    );
    assertNoTruthyProofClaims(proposal, "manual proposal");
    expect(proposal.status).toBe("proposal");
    expect(proposal.writesAttempted).toBe(0);
    const summary = assertKeys(
      proposal.summary,
      MANUAL_SUMMARY_KEYS,
      "manual summary",
    );
    assertKeys(summary.rounding, ROUNDING_KEYS, "manual rounding");
    assertKeys(summary.flags, TA_FLAGS_KEYS, "manual flags");
    const channels = summary.channels as unknown[];
    expect(channels).toHaveLength(2);
    for (const [index, channel] of channels.entries()) {
      const row = assertKeys(
        channel,
        MANUAL_CHANNEL_KEYS,
        `manual channel ${index}`,
      );
      assertKeys(row.selectedRaw, RAW_MAPPING_KEYS, "manual selectedRaw");
      assertKeys(row.core48kRaw, RAW_MAPPING_KEYS, "manual core48kRaw");
      assertKeys(row.dcp680Raw, RAW_MAPPING_KEYS, "manual dcp680Raw");
    }
    const refusal = assertKeys(
      manualRefusalGolden,
      MANUAL_RESPONSE_KEYS,
      "manual refusal",
    );
    expect(refusal.status).toBe("refused");
    expect(refusal.summary).toBeNull();
    expect(refusal.proposalJson).toBeNull();
    assertKeys(refusal.refusal, REFUSAL_KEYS, "manual refusal summary");
  });

  it("pins acoustic TA proposal/refusal envelopes and summary exact keys", () => {
    const proposal = assertKeys(
      acousticProposalGolden,
      ACOUSTIC_RESPONSE_KEYS,
      "acoustic proposal",
    );
    assertNoTruthyProofClaims(proposal, "acoustic proposal");
    expect(proposal.status).toBe("proposal");
    expect(proposal.repeatDiagnosticsCsv).toBeTypeOf("string");
    const summary = assertKeys(
      proposal.summary,
      ACOUSTIC_SUMMARY_KEYS,
      "acoustic summary",
    );
    assertKeys(
      summary.calibration,
      ACOUSTIC_CALIBRATION_KEYS,
      "acoustic calibration",
    );
    assertKeys(summary.flags, TA_FLAGS_KEYS, "acoustic flags");
    const channels = summary.channels as unknown[];
    expect(channels).toHaveLength(2);
    for (const [index, channel] of channels.entries()) {
      const row = assertKeys(
        channel,
        ACOUSTIC_CHANNEL_KEYS,
        `acoustic channel ${index}`,
      );
      assertKeys(row.selectedRaw, RAW_MAPPING_KEYS, "acoustic selectedRaw");
      assertKeys(row.core48kRaw, RAW_MAPPING_KEYS, "acoustic core48kRaw");
      assertKeys(row.dcp680Raw, RAW_MAPPING_KEYS, "acoustic dcp680Raw");
      assertKeys(row.drift, ACOUSTIC_DRIFT_KEYS, "acoustic drift");
      if (row.confidence !== null) {
        assertKeys(
          row.confidence,
          ACOUSTIC_CONFIDENCE_KEYS,
          "acoustic confidence",
        );
      }
      if (row.ambiguity !== null) {
        assertKeys(
          row.ambiguity,
          ACOUSTIC_AMBIGUITY_KEYS,
          "acoustic ambiguity",
        );
      }
    }
    const refusal = assertKeys(
      acousticRefusalGolden,
      ACOUSTIC_RESPONSE_KEYS,
      "acoustic refusal",
    );
    expect(refusal.status).toBe("refused");
    expect(refusal.summary).toBeNull();
    expect(refusal.repeatDiagnosticsCsv).toBeNull();
    assertKeys(refusal.refusal, REFUSAL_KEYS, "acoustic refusal summary");
  });

  it("pins structured error goldens", () => {
    for (const [label, golden] of [
      ["not found", errorNotFoundGolden],
      ["invalid id", errorInvalidMeasurementIdGolden],
      ["csv import", errorCsvImportGolden],
      ["wav import", errorWavImportGolden],
      ["incompatible", errorIncompatibleGolden],
      ["invalid analysis", errorInvalidAnalysisGolden],
    ] as const) {
      const error = assertKeys(golden, ["code", "message", "details"], label);
      expect(error.code).toBeTypeOf("string");
      expect(error.message).toBeTypeOf("string");
      const details = asObject(error.details, `${label} details`);
      expect(details.reason).toBeTypeOf("string");
    }
    expect(errorNotFoundGolden.code).toBe("measurement_not_found");
    expect(errorInvalidMeasurementIdGolden.code).toBe("invalid_measurement_id");
    expect(errorCsvImportGolden.code).toBe("measurement_import_rejected");
    expect(errorWavImportGolden.code).toBe("measurement_import_rejected");
    expect(errorIncompatibleGolden.code).toBe("incompatible_measurement");
    expect(errorInvalidAnalysisGolden.code).toBe("invalid_analysis_request");
  });
});
