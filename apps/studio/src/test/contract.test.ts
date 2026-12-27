import { describe, expect, it } from "vitest";

import compareGolden from "../../contracts/compare.json";
import connectionGolden from "../../contracts/connection.json";
import diagnosticsGolden from "../../contracts/diagnostics.json";
import diagnosticsExportGolden from "../../contracts/diagnostics_export.json";
import diagnosticsTraceGolden from "../../contracts/diagnostics_trace.json";
import errorConfirmationGolden from "../../contracts/error_confirmation_required.json";
import errorConfirmationMismatchGolden from "../../contracts/error_confirmation_mismatch.json";
import errorInvalidRequestGolden from "../../contracts/error_invalid_request.json";
import errorGolden from "../../contracts/error_invalid_channel.json";
import errorPolicyRejectedGolden from "../../contracts/error_policy_rejected.json";
import errorPresetCorruptedGolden from "../../contracts/error_preset_corrupted.json";
import errorStaleGolden from "../../contracts/error_stale_plan.json";
import executePlanGolden from "../../contracts/execute_plan.json";
import overviewGolden from "../../contracts/overview.json";
import planApplyGolden from "../../contracts/plan_apply.json";
import planRestoreGolden from "../../contracts/plan_restore.json";
import presetDeleteGolden from "../../contracts/preset_delete.json";
import presetListGolden from "../../contracts/preset_list.json";
import presetLoadSnapshotGolden from "../../contracts/preset_load_snapshot.json";
import presetSaveGolden from "../../contracts/preset_save.json";
import channelGolden from "../../contracts/read_channel_h1.json";
import snapshotGolden from "../../contracts/snapshot.json";
import verifyStateGolden from "../../contracts/verify_state.json";
import type {
  ChannelOutputSummaryDto,
  ChannelReadResponse,
  ChannelSummaryDto,
  ChannelUnknownSummaryDto,
  ConnectionResponse,
  CrossoverCodeDto,
  CrossoverDto,
  CrossoverFreqDto,
  CrossoverSideSummaryDto,
  CrossoverSummaryDto,
  DeviceInfo,
  DiagnosticsResponse,
  EvidenceEntryDto,
  EvidenceSummary,
  FixtureInfo,
  GlobalsG0Dto,
  GlobalsG0FlagsDto,
  GlobalsG0ModeDto,
  GlobalsG1Dto,
  GlobalsG1GateDto,
  GlobalsG1LevelDto,
  GlobalsG2Dto,
  GlobalsInfo,
  OutputEnableDto,
  OutputGainDto,
  OutputPolarityDto,
  OutputRecordDto,
  OutputTimeDto,
  OutputTimeSummaryDto,
  OutputUnknownBytesDto,
  OverviewGlobalsDto,
  OverviewResponse,
  PeqBandDto,
  PeqBandwidthDto,
  PeqDto,
  PeqFreqDto,
  PeqGainDto,
  PeqPadDto,
  PeqSummaryDto,
  PeqVerifiedScopeDto,
  ProtocolInfo,
  RawRecordDto,
  RoutingDto,
  RoutingLaneDto,
  RoutingOutsideDto,
  RoutingSummaryDto,
  SessionInfo,
  StudioError,
  UnknownRecordDto,
  UnknownRecordSummaryDto,
  VerificationFlags,
} from "../api/types";
import type {
  BankSnapshotDto,
  BlockDigestDto,
  BlockSnapshotDto,
  ByteDiffDto,
  CompareByteDiffDto,
  CompareChannelDto,
  CompareRecordDto,
  CompareReferenceDto,
  CompareResponse,
  DecodedFieldDiffDto,
  DiagnosticsExportResponse,
  DiagnosticsExportSafetyDto,
  DiagnosticsTraceResponse,
  ExecuteFailureDto,
  OperationHistoryDto,
  RawLogEntryDto,
  ExecutePlanResponse,
  GlobalsSnapshotDto,
  OperationVerificationDto,
  PlanDigestsDto,
  PlanResponse,
  PlannedWriteDto,
  PresetDeleteResponse,
  PresetFileErrorDto,
  PresetListResponse,
  PresetLoadedMetadataDto,
  PresetLoadSnapshotResponse,
  PresetProvenanceDto,
  PresetRecordDto,
  PresetResponse,
  PresetSnapshotDto,
  PresetSummaryDto,
  PresetTypedFieldsDto,
  ReadbackVerificationDto,
  RecordExecutionDto,
  SafetyFlagsDto,
  SnapshotDigestsDto,
  SnapshotDto,
  SnapshotIdentityDto,
  VerifyByteDiffDto,
  VerifyRecordDiffDto,
  VerifyStateResponse,
  VerifyTargetDto,
} from "../api/types";

/**
 * Compile-time + runtime exact-key helper:
 * - extra key in the literal list -> constraint error;
 * - interface field missing from the literal list -> `never` intersection error;
 * - runtime golden object keys must equal the same literal list.
 */
function exactKeys<Interface>() {
  return <const Keys extends readonly (keyof Interface)[]>(
    keys: Keys &
      (Exclude<keyof Interface, Keys[number]> extends never ? unknown : never),
  ) => keys;
}

type KeyList = readonly string[];
type JsonObject = Record<string, unknown>;

function asObject(value: unknown, label: string): JsonObject {
  expect(value, `${label} must be an object`).toBeTypeOf("object");
  expect(value, `${label} must not be null`).not.toBeNull();
  return value as JsonObject;
}

function assertKeys(
  value: unknown,
  expected: KeyList,
  label: string,
  optional: readonly string[] = [],
): JsonObject {
  const object = asObject(value, label);
  const actualKeys = Object.keys(object);
  const expectedSet = new Set(expected);
  for (const key of actualKeys) {
    expect(expectedSet.has(key), `${label}: unexpected key "${key}"`).toBe(true);
  }
  for (const key of expected) {
    if (!optional.includes(key)) {
      expect(
        Object.prototype.hasOwnProperty.call(object, key),
        `${label}: missing key "${key}"`,
      ).toBe(true);
    }
  }
  return object;
}

function assertArray(value: unknown, label: string): unknown[] {
  expect(Array.isArray(value), `${label} must be an array`).toBe(true);
  return value as unknown[];
}

const VERIFICATION_KEYS = exactKeys<VerificationFlags>()([
  "persistedVerified",
  "dspEffectVerified",
  "hardwareValidated",
]);
const DEVICE_KEYS = exactKeys<DeviceInfo>()([
  "identity",
  "vendorId",
  "productId",
  "firmware",
  "serial",
  "state",
  "mode",
  "modeStatus",
  "readOnly",
  "writePolicy",
]);
const FIXTURE_KEYS = exactKeys<FixtureInfo>()([
  "name",
  "sha256",
  "expectedSha256",
  "size",
  "evidenceClass",
  "mode",
  "firmwareVersion",
  "provenance",
  "limitations",
]);
const GLOBALS_KEYS = exactKeys<GlobalsInfo>()([
  "source",
  "notDeviceCapture",
  "rawHex",
  "size",
  "sha256",
  "note",
]);
const PROTOCOL_KEYS = exactKeys<ProtocolInfo>()([
  "name",
  "reportSize",
  "framing",
  "expectedFirmware",
  "expectedIdentity",
  "firmwareMatchesExpected",
  "identityMatchesExpected",
  "sessionVersionVerified",
]);
const CONNECTION_KEYS = exactKeys<ConnectionResponse>()([
  "ok",
  "simulated",
  "transport",
  "readOnly",
  "appVersion",
  "contractVersion",
  "fixtureSource",
  "device",
  "fixtures",
  "globals",
  "protocol",
  "verification",
  "warnings",
  "limitations",
]);
const SESSION_KEYS = exactKeys<SessionInfo>()([
  "writePolicy",
  "verified",
  "faulted",
  "closed",
  "deviceIdentityMatches",
  "writeRecoveryState",
  "dspEffectVerified",
  "persistedVerified",
  "readCalls",
]);
const EVIDENCE_SUMMARY_KEYS = exactKeys<EvidenceSummary>()([
  "source",
  "classes",
  "auxiliaryMarkers",
  "note",
]);
const DIAGNOSTICS_KEYS = exactKeys<DiagnosticsResponse>()([
  "ok",
  "simulated",
  "transport",
  "readOnly",
  "appVersion",
  "contractVersion",
  "serviceReady",
  "failure",
  "device",
  "session",
  "fixtures",
  "fixtureSource",
  "globals",
  "evidence",
  "unsupported",
  "warnings",
  "limitations",
  "verification",
  "hardwareAccess",
  "networkAccess",
  "persistenceEnabled",
]);
const RAW_RECORD_KEYS = exactKeys<RawRecordDto>()([
  "record",
  "offset",
  "rawHex",
  "kind",
]);
const OUTPUT_ENABLE_KEYS = exactKeys<OutputEnableDto>()([
  "raw",
  "rawHex",
  "enabled",
  "legacyDisplay",
  "withinVerifiedValues",
  "evidenceClass",
]);
const OUTPUT_POLARITY_KEYS = exactKeys<OutputPolarityDto>()([
  "raw",
  "rawHex",
  "inverted",
  "label",
  "legacySdkLabel",
  "withinVerifiedValues",
  "evidenceClass",
]);
const OUTPUT_GAIN_KEYS = exactKeys<OutputGainDto>()([
  "raw",
  "gainDb",
  "panelLevel",
  "inVerifiedWindow",
  "evidenceClass",
  "verifiedWindowMin",
  "verifiedWindowMax",
]);
const OUTPUT_TIME_KEYS = exactKeys<OutputTimeDto>()([
  "raw",
  "runtimeVerifiedValue",
  "inferredDelaySeconds",
  "inferredDelayMs",
  "inferredDelayUs",
  "dcp680HypothesisMs",
  "dcp680Display",
  "dcp680Hypothesis",
  "dcp680LegacyConfidence",
  "dcp680EvidenceClass",
  "functionalEvidenceClass",
  "encodingEvidenceClass",
  "maxDelayEvidenceClass",
  "persistenceEvidenceClass",
  "testedSafeRawValues",
]);
const OUTPUT_UNKNOWN_BYTES_KEYS = exactKeys<OutputUnknownBytesDto>()([
  "eqOnRaw",
  "eqOnHex",
  "eqPresetRaw",
  "eqPresetHex",
  "hex",
  "eqOnEvidenceClass",
  "eqPresetEvidenceClass",
  "note",
]);
const OUTPUT_RECORD_KEYS = exactKeys<OutputRecordDto>()([
  "record",
  "offset",
  "rawHex",
  "enable",
  "polarity",
  "gain",
  "time",
  "unknownBytes",
]);
const PEQ_FREQ_KEYS = exactKeys<PeqFreqDto>()([
  "raw",
  "hz",
  "runtimeVerifiedValue",
  "inStaticCandidateRange",
  "evidenceClass",
  "encodingEvidenceClass",
]);
const PEQ_GAIN_KEYS = exactKeys<PeqGainDto>()([
  "raw",
  "db",
  "runtimeVerifiedValue",
  "inSoftwareRange",
  "evidenceClass",
  "encodingEvidenceClass",
]);
const PEQ_BANDWIDTH_KEYS = exactKeys<PeqBandwidthDto>()([
  "raw",
  "octaves",
  "encodingStatus",
  "runtimeVerifiedValue",
  "inSoftwareRange",
  "evidenceClass",
  "encodingEvidenceClass",
]);
const PEQ_PAD_KEYS = exactKeys<PeqPadDto>()(["hex", "evidenceClass"]);
const PEQ_BAND_KEYS = exactKeys<PeqBandDto>()([
  "record",
  "offset",
  "rawHex",
  "freq",
  "gain",
  "bandwidth",
  "pad",
  "runtimeVerifiedScope",
]);
const PEQ_VERIFIED_SCOPE_KEYS = exactKeys<PeqVerifiedScopeDto>()([
  "channel",
  "block",
  "record",
  "note",
]);
const PEQ_KEYS = exactKeys<PeqDto>()([
  "bands",
  "tailHex",
  "bandCount",
  "verifiedScope",
]);
const CROSSOVER_FREQ_KEYS = exactKeys<CrossoverFreqDto>()([
  "raw",
  "hz",
  "runtimeVerifiedValue",
  "evidenceClass",
]);
const CROSSOVER_CODE_KEYS = exactKeys<CrossoverCodeDto>()([
  "raw",
  "rawHex",
  "dcp680CandidateLabel",
  "evidenceClass",
  "note",
]);
const CROSSOVER_KEYS = exactKeys<CrossoverDto>()([
  "record",
  "offset",
  "rawHex",
  "hpfFreq",
  "hpfType",
  "hpfSlope",
  "lpfFreq",
  "lpfType",
  "lpfSlope",
  "togglesSupported",
  "note",
]);
const ROUTING_OUTSIDE_KEYS = exactKeys<RoutingOutsideDto>()([
  "lane",
  "raw",
  "rawHex",
]);
const ROUTING_LANE_KEYS = exactKeys<RoutingLaneDto>()([
  "lane",
  "raw",
  "rawHex",
  "physicalPercentCandidate",
  "inCandidateRange",
  "inConservativeVerifiedValues",
  "sideHypothesis",
  "evidenceClass",
  "semanticsEvidenceClass",
]);
const ROUTING_KEYS = exactKeys<RoutingDto>()([
  "record",
  "offset",
  "rawHex",
  "output",
  "activeLanes",
  "offLanes",
  "outsideVerifiedValues",
  "lanes",
  "runtimeVerifiedScope",
  "hypothesis",
]);
const UNKNOWN_RECORD_KEYS = exactKeys<UnknownRecordDto>()([
  "record",
  "offset",
  "rawHex",
  "evidenceClass",
  "readOnly",
  "note",
]);
const EVIDENCE_ENTRY_KEYS = exactKeys<EvidenceEntryDto>()([
  "field",
  "evidenceClass",
  "encodingEvidenceClass",
  "basis",
]);
const CHANNEL_KEYS = exactKeys<ChannelReadResponse>()([
  "ok",
  "simulated",
  "transport",
  "readOnly",
  "channel",
  "channelNumber",
  "blockIndex",
  "group",
  "blockSize",
  "blockSha256",
  "rawHex",
  "records",
  "output",
  "peq",
  "crossover",
  "routing",
  "unknownRecords",
  "evidence",
  "unsupported",
  "limitations",
  "verification",
]);
const GLOBALS_G0_MODE_KEYS = exactKeys<GlobalsG0ModeDto>()([
  "raw",
  "rawHex",
  "label",
  "evidenceClass",
]);
const GLOBALS_G0_FLAGS_KEYS = exactKeys<GlobalsG0FlagsDto>()([
  "raw",
  "rawHex",
  "bootReadyBit0",
  "peerStatusBit1",
  "evidenceClass",
]);
const GLOBALS_G0_KEYS = exactKeys<GlobalsG0Dto>()([
  "rawHex",
  "mode",
  "flags",
  "unknownBytesHex",
]);
const GLOBALS_G1_LEVEL_KEYS = exactKeys<GlobalsG1LevelDto>()([
  "raw",
  "rawHex",
  "panelLevel",
  "gainDbApproximation",
  "inRuntimeVerifiedWindow",
  "evidenceClass",
]);
const GLOBALS_G1_GATE_KEYS = exactKeys<GlobalsG1GateDto>()([
  "raw",
  "rawHex",
  "open",
  "evidenceClass",
]);
const GLOBALS_G1_KEYS = exactKeys<GlobalsG1Dto>()([
  "rawHex",
  "level",
  "gate",
  "unknownBytesHex",
]);
const GLOBALS_G2_KEYS = exactKeys<GlobalsG2Dto>()([
  "rawHex",
  "evidenceClass",
  "note",
]);
const OVERVIEW_GLOBALS_KEYS = exactKeys<OverviewGlobalsDto>()([
  "source",
  "notDeviceCapture",
  "rawHex",
  "size",
  "sha256",
  "g0",
  "g1",
  "g2",
  "note",
]);
const OUTPUT_TIME_SUMMARY_KEYS = exactKeys<OutputTimeSummaryDto>()([
  "raw",
  "runtimeVerifiedValue",
  "inferredDelayMs",
  "dcp680HypothesisMs",
  "dcp680Display",
  "functionalEvidenceClass",
  "encodingEvidenceClass",
  "dcp680EvidenceClass",
  "maxDelayEvidenceClass",
  "persistenceEvidenceClass",
  "testedSafeRawValues",
]);
const CHANNEL_OUTPUT_SUMMARY_KEYS = exactKeys<ChannelOutputSummaryDto>()([
  "record",
  "rawHex",
  "enable",
  "polarity",
  "gain",
  "time",
  "unknownBytes",
]);
const PEQ_SUMMARY_KEYS = exactKeys<PeqSummaryDto>()([
  "slotCount",
  "decodedBandCount",
  "runtimeVerifiedScopeBandCount",
  "nonFlatGainBandCount",
  "minGainDb",
  "maxGainDb",
  "functionalEvidenceClass",
  "encodingEvidenceClass",
  "padEvidenceClass",
  "verifiedScope",
  "note",
]);
const CROSSOVER_SIDE_SUMMARY_KEYS = exactKeys<CrossoverSideSummaryDto>()([
  "freqHz",
  "freqRaw",
  "freqRuntimeVerifiedValue",
  "freqEvidenceClass",
  "typeRawHex",
  "typeEvidenceClass",
  "slopeRawHex",
  "slopeEvidenceClass",
]);
const CROSSOVER_SUMMARY_KEYS = exactKeys<CrossoverSummaryDto>()([
  "record",
  "rawHex",
  "hpf",
  "lpf",
  "togglesSupported",
  "note",
]);
const ROUTING_SUMMARY_KEYS = exactKeys<RoutingSummaryDto>()([
  "record",
  "rawHex",
  "output",
  "activeLanes",
  "offLanes",
  "outsideVerifiedValues",
  "laneEvidenceClass",
  "laneSemanticsEvidenceClass",
  "runtimeVerifiedScope",
  "hypothesis",
]);
const UNKNOWN_RECORD_SUMMARY_KEYS = exactKeys<UnknownRecordSummaryDto>()([
  "record",
  "rawHex",
  "evidenceClass",
  "readOnly",
]);
const CHANNEL_UNKNOWN_SUMMARY_KEYS = exactKeys<ChannelUnknownSummaryDto>()([
  "records",
  "limiterSupported",
  "note",
]);
const CHANNEL_SUMMARY_KEYS = exactKeys<ChannelSummaryDto>()([
  "channel",
  "channelNumber",
  "blockIndex",
  "blockSha256",
  "output",
  "peq",
  "crossover",
  "routing",
  "unknown",
]);
const OVERVIEW_KEYS = exactKeys<OverviewResponse>()([
  "ok",
  "simulated",
  "transport",
  "readOnly",
  "appVersion",
  "contractVersion",
  "fixtureSource",
  "deviceMode",
  "deviceModeStatus",
  "fixtureModeNote",
  "globals",
  "channels",
  "limiterSupported",
  "unsupported",
  "warnings",
  "limitations",
  "verification",
]);
const ERROR_KEYS = exactKeys<StudioError>()(["code", "message", "details"]);

const connection = connectionGolden as unknown as ConnectionResponse;
const diagnostics = diagnosticsGolden as unknown as DiagnosticsResponse;
const error = errorGolden as unknown as StudioError;
const overview = overviewGolden as unknown as OverviewResponse;
const channel = channelGolden as unknown as ChannelReadResponse;

const FORBIDDEN_TRUE_KEYS = [
  "persistedVerified",
  "dspEffectVerified",
  "hardwareValidated",
  "writesPerformed",
  "stateMutated",
  "hardwareAccess",
  "networkAccess",
];

function assertNoForbiddenTrue(value: unknown, path: string): void {
  if (Array.isArray(value)) {
    value.forEach((item, index) =>
      assertNoForbiddenTrue(item, `${path}[${index}]`),
    );
    return;
  }
  if (value !== null && typeof value === "object") {
    for (const [key, child] of Object.entries(value)) {
      if (FORBIDDEN_TRUE_KEYS.includes(key)) {
        expect(child, `${path}.${key} must not be true`).not.toBe(true);
      }
      assertNoForbiddenTrue(child, `${path}.${key}`);
    }
  }
}

function assertNoHostPaths(serialized: string, label: string): void {
  expect(serialized, `${label} leaks /home/`).not.toContain("/home/");
  expect(serialized, `${label} leaks Windows user path`).not.toContain(
    "\\\\Users\\\\",
  );
  expect(serialized, `${label} leaks src-tauri path`).not.toContain("src-tauri");
  expect(serialized, `${label} leaks file URL`).not.toContain("file://");
}

describe("shared JSON contract goldens (Rust -> TS drift protection)", () => {
  it("uses the same key sets declared by TS interfaces", () => {
    expect([VERIFICATION_KEYS, DEVICE_KEYS, FIXTURE_KEYS]).toHaveLength(3);
    assertKeys(diagnostics.evidence, EVIDENCE_SUMMARY_KEYS, "evidence");
  });

  it("connection golden matches the TS interface and safety invariants", () => {
    const golden = assertKeys(
      connectionGolden,
      CONNECTION_KEYS,
      "connection",
    );
    expect(connection.appVersion).toBe("0.1.0");
    expect(connection.contractVersion).toBe(1);
    expect(connection.ok).toBe(true);
    expect(connection.simulated).toBe(true);
    expect(connection.transport).toBe("simulator");
    expect(connection.readOnly).toBe(true);
    expect(connection.fixtureSource).toBe("default-export-01");
    expect(connection.device.identity).toBe("0483:5750");
    expect(connection.device.firmware).toBe("MLPH-EV1.03");
    expect(connection.device.serial).toBe("ZAC009-SIMULATOR");
    expect(connection.device.mode).toBeNull();
    expect(connection.device.modeStatus).toBe("unknown");
    expect(connection.device.readOnly).toBe(true);
    assertKeys(connectionGolden.device, DEVICE_KEYS, "connection.device");
    assertKeys(
      connectionGolden.verification,
      VERIFICATION_KEYS,
      "connection.verification",
    );
    expect(connection.verification).toEqual({
      persistedVerified: false,
      dspEffectVerified: false,
      hardwareValidated: false,
    });
    assertKeys(connectionGolden.globals, GLOBALS_KEYS, "connection.globals");
    expect(connection.globals.source).toBe("simulator-default");
    expect(connection.globals.notDeviceCapture).toBe(true);
    assertKeys(connectionGolden.protocol, PROTOCOL_KEYS, "connection.protocol");

    const fixtures = assertArray(golden.fixtures, "connection.fixtures");
    expect(fixtures).toHaveLength(2);
    for (const [index, fixture] of fixtures.entries()) {
      assertKeys(fixture, FIXTURE_KEYS, `connection.fixtures[${index}]`);
    }
    expect(connection.fixtures.map((fixture) => fixture.name)).toEqual([
      "python-zac009/export-01/bank-03.bin",
      "python-zac009/export-01/bank-04.bin",
    ]);
    expect(connection.fixtures.map((fixture) => fixture.mode)).toEqual([2, 2]);
    expect(
      connection.fixtures.every(
        (fixture) =>
          fixture.sha256 === fixture.expectedSha256 &&
          fixture.evidenceClass === "VERIFIED_RUNTIME",
      ),
    ).toBe(true);
  });

  it("diagnostics golden matches the TS interface and is path-free", () => {
    assertKeys(diagnosticsGolden, DIAGNOSTICS_KEYS, "diagnostics", ["failure"]);
    expect(diagnostics.serviceReady).toBe(true);
    expect(diagnostics.failure).toBeUndefined();
    expect(diagnostics.simulated).toBe(true);
    expect(diagnostics.readOnly).toBe(true);
    expect(diagnostics.hardwareAccess).toBe(false);
    expect(diagnostics.networkAccess).toBe(false);
    expect(diagnostics.persistenceEnabled).toBe(false);
    expect(diagnostics.verification).toEqual({
      persistedVerified: false,
      dspEffectVerified: false,
      hardwareValidated: false,
    });
    if (diagnostics.device !== null) {
      assertKeys(diagnosticsGolden.device, DEVICE_KEYS, "diagnostics.device");
    }
    if (diagnostics.session !== null) {
      assertKeys(diagnosticsGolden.session, SESSION_KEYS, "diagnostics.session");
      expect(diagnostics.session.writePolicy).toBe("read-only");
      expect(diagnostics.session.dspEffectVerified).toBe(false);
      expect(diagnostics.session.persistedVerified).toBe(false);
      expect(diagnostics.session.readCalls).toBe(0);
    }
    assertKeys(
      diagnosticsGolden.evidence,
      EVIDENCE_SUMMARY_KEYS,
      "diagnostics.evidence",
    );
    expect(diagnostics.evidence.classes).toEqual([
      "VERIFIED_STATIC",
      "VERIFIED_RUNTIME",
      "OFFLINE_EMULATED",
      "INFERRED",
      "UNKNOWN",
    ]);
    expect(diagnostics.evidence.auxiliaryMarkers).toEqual(["SYNTHETIC"]);
  });

  it("error golden matches StudioError and carries structured details", () => {
    assertKeys(errorGolden, ERROR_KEYS, "error");
    expect(error.code).toBe("invalid_channel");
    expect(error.message).toContain("H1..H10");
    expect(error.details).toEqual({
      channel: "H0",
      allowed: ["H1", "H2", "H3", "H4", "H5", "H6", "H7", "H8", "H9", "H10"],
    });
  });

  it("channel golden matches TS interfaces, raw record geometry and read-only flags", () => {
    const golden = assertKeys(channelGolden, CHANNEL_KEYS, "channel");
    expect(channel.ok).toBe(true);
    expect(channel.simulated).toBe(true);
    expect(channel.transport).toBe("simulator");
    expect(channel.readOnly).toBe(true);
    expect(channel.channel).toBe("H1");
    expect(channel.channelNumber).toBe(1);
    expect(channel.blockIndex).toBe(0);
    expect(channel.group).toBe(4);
    expect(channel.blockSize).toBe(296);
    expect(channel.rawHex).toMatch(/^[0-9a-f]+$/);
    expect(channel.rawHex).toHaveLength(296 * 2);
    expect(channel.blockSha256).toMatch(/^[0-9a-f]{64}$/);
    expect(channel.verification).toEqual({
      persistedVerified: false,
      dspEffectVerified: false,
      hardwareValidated: false,
    });
    assertKeys(
      golden.verification,
      VERIFICATION_KEYS,
      "channel.verification",
    );

    const records = assertArray(golden.records, "channel.records");
    expect(records).toHaveLength(37);
    let joined = "";
    for (const [index, record] of records.entries()) {
      const parsed = assertKeys(
        record,
        RAW_RECORD_KEYS,
        `channel.records[${index}]`,
      );
      expect(parsed.rawHex).toMatch(/^[0-9a-f]{16}$/);
      joined += String(parsed.rawHex);
    }
    expect(joined).toBe(channel.rawHex);

    const outputGolden = assertKeys(
      golden.output,
      OUTPUT_RECORD_KEYS,
      "channel.output",
    );
    assertKeys(
      outputGolden.enable,
      OUTPUT_ENABLE_KEYS,
      "channel.output.enable",
    );
    assertKeys(
      outputGolden.polarity,
      OUTPUT_POLARITY_KEYS,
      "channel.output.polarity",
    );
    assertKeys(outputGolden.gain, OUTPUT_GAIN_KEYS, "channel.output.gain");
    expect(channel.output.gain.verifiedWindowMin).toBe(480);
    expect(channel.output.gain.verifiedWindowMax).toBe(600);
    assertKeys(outputGolden.time, OUTPUT_TIME_KEYS, "channel.output.time");
    expect(channel.output.time.testedSafeRawValues).toEqual([0, 5, 10, 20]);
    assertKeys(
      outputGolden.unknownBytes,
      OUTPUT_UNKNOWN_BYTES_KEYS,
      "channel.output.unknownBytes",
    );
    expect(channel.output.unknownBytes.eqOnEvidenceClass).toBe("UNKNOWN");
    expect(channel.output.unknownBytes.eqPresetEvidenceClass).toBe("UNKNOWN");

    const peqGolden = assertKeys(golden.peq, PEQ_KEYS, "channel.peq");
    expect(channel.peq.bandCount).toBe(31);
    const bands = assertArray(peqGolden.bands, "channel.peq.bands");
    expect(bands).toHaveLength(31);
    for (const [index, band] of bands.entries()) {
      const parsed = assertKeys(
        band,
        PEQ_BAND_KEYS,
        `channel.peq.bands[${index}]`,
      );
      assertKeys(parsed.freq, PEQ_FREQ_KEYS, `peq.bands[${index}].freq`);
      assertKeys(parsed.gain, PEQ_GAIN_KEYS, `peq.bands[${index}].gain`);
      assertKeys(
        parsed.bandwidth,
        PEQ_BANDWIDTH_KEYS,
        `peq.bands[${index}].bandwidth`,
      );
      assertKeys(parsed.pad, PEQ_PAD_KEYS, `peq.bands[${index}].pad`);
    }
    assertKeys(
      peqGolden.verifiedScope,
      PEQ_VERIFIED_SCOPE_KEYS,
      "channel.peq.verifiedScope",
    );

    const crossoverGolden = assertKeys(
      golden.crossover,
      CROSSOVER_KEYS,
      "channel.crossover",
    );
    assertKeys(
      crossoverGolden.hpfFreq,
      CROSSOVER_FREQ_KEYS,
      "channel.crossover.hpfFreq",
    );
    assertKeys(
      crossoverGolden.lpfFreq,
      CROSSOVER_FREQ_KEYS,
      "channel.crossover.lpfFreq",
    );
    for (const key of ["hpfType", "hpfSlope", "lpfType", "lpfSlope"] as const) {
      assertKeys(
        crossoverGolden[key],
        CROSSOVER_CODE_KEYS,
        `channel.crossover.${key}`,
      );
    }
    expect(channel.crossover.togglesSupported).toBe(false);

    const routingGolden = assertKeys(
      golden.routing,
      ROUTING_KEYS,
      "channel.routing",
    );
    const lanes = assertArray(routingGolden.lanes, "channel.routing.lanes");
    expect(lanes).toHaveLength(8);
    for (const [index, lane] of lanes.entries()) {
      assertKeys(lane, ROUTING_LANE_KEYS, `channel.routing.lanes[${index}]`);
    }
    const outside = assertArray(
      routingGolden.outsideVerifiedValues,
      "channel.routing.outsideVerifiedValues",
    );
    for (const [index, item] of outside.entries()) {
      assertKeys(item, ROUTING_OUTSIDE_KEYS, `routing.outside[${index}]`);
    }

    const unknownRecords = assertArray(
      golden.unknownRecords,
      "channel.unknownRecords",
    );
    expect(unknownRecords).toHaveLength(3);
    for (const [index, record] of unknownRecords.entries()) {
      const parsed = assertKeys(
        record,
        UNKNOWN_RECORD_KEYS,
        `channel.unknownRecords[${index}]`,
      );
      expect(parsed.record).toBe(34 + index);
      expect(parsed.evidenceClass).toBe("UNKNOWN");
      expect(parsed.readOnly).toBe(true);
    }

    const evidence = assertArray(golden.evidence, "channel.evidence");
    expect(evidence.length).toBeGreaterThan(0);
    for (const [index, entry] of evidence.entries()) {
      assertKeys(entry, EVIDENCE_ENTRY_KEYS, `channel.evidence[${index}]`);
    }
    expect(channel.unsupported.length).toBeGreaterThan(0);
    expect(channel.limitations.length).toBeGreaterThan(0);
  });

  it("overview golden matches TS interfaces, all channels and safety invariants", () => {
    const golden = assertKeys(overviewGolden, OVERVIEW_KEYS, "overview");
    expect(overview.ok).toBe(true);
    expect(overview.simulated).toBe(true);
    expect(overview.transport).toBe("simulator");
    expect(overview.readOnly).toBe(true);
    expect(overview.appVersion).toBe("0.1.0");
    expect(overview.contractVersion).toBe(1);
    expect(overview.fixtureSource).toBe("default-export-01");
    expect(overview.deviceMode).toBeNull();
    expect(overview.deviceModeStatus).toBe("unknown");
    expect(overview.fixtureModeNote).toContain("export mode 2");
    expect(overview.fixtureModeNote).toContain("not a device/preset mode");
    expect(overview.limiterSupported).toBe(false);
    expect(overview.verification).toEqual({
      persistedVerified: false,
      dspEffectVerified: false,
      hardwareValidated: false,
    });
    assertKeys(
      golden.verification,
      VERIFICATION_KEYS,
      "overview.verification",
    );
    expect(overview.unsupported.length).toBeGreaterThan(0);
    expect(overview.warnings.length).toBeGreaterThan(0);
    expect(overview.limitations.length).toBeGreaterThan(0);
    expect(
      overview.unsupported.some((note) => note.includes("LIMITER_SUPPORTED=false")),
    ).toBe(true);

    const globals = assertKeys(
      golden.globals,
      OVERVIEW_GLOBALS_KEYS,
      "overview.globals",
    );
    expect(overview.globals.source).toBe("simulator-default");
    expect(overview.globals.notDeviceCapture).toBe(true);
    expect(overview.globals.size).toBe(24);
    expect(overview.globals.rawHex).toBe(
      "04000100000000003c00190000320100060c0f1216170000",
    );
    expect(overview.globals.g0.mode.raw).toBe(4);
    expect(overview.globals.g0.mode.rawHex).toBe("0x04");
    expect(overview.globals.g0.mode.label).toBe("UNKNOWN");
    expect(overview.globals.g0.mode.evidenceClass).toBe("UNKNOWN");
    expect(overview.globals.g0.flags.raw).toBe(1);
    expect(overview.globals.g0.flags.bootReadyBit0).toBe(true);
    expect(overview.globals.g0.flags.peerStatusBit1).toBe(false);
    expect(overview.globals.g0.flags.evidenceClass).toBe("VERIFIED_STATIC");
    expect(overview.globals.g0.unknownBytesHex).toBe("000000000000");
    expect(overview.globals.g1.level.raw).toBe(60);
    expect(overview.globals.g1.level.rawHex).toBe("0x003c");
    expect(overview.globals.g1.level.panelLevel).toBe(60);
    expect(overview.globals.g1.level.gainDbApproximation).toBe(-6);
    expect(overview.globals.g1.level.inRuntimeVerifiedWindow).toBe(true);
    expect(overview.globals.g1.level.evidenceClass).toBe("VERIFIED_RUNTIME");
    expect(overview.globals.g1.gate.raw).toBe(1);
    expect(overview.globals.g1.gate.open).toBe(true);
    expect(overview.globals.g1.gate.evidenceClass).toBe("VERIFIED_STATIC");
    expect(overview.globals.g1.unknownBytesHex).toBe("1900003200");
    expect(overview.globals.g2.rawHex).toBe("060c0f1216170000");
    expect(overview.globals.g2.evidenceClass).toBe("UNKNOWN");
    assertKeys(globals.g0, GLOBALS_G0_KEYS, "overview.globals.g0");
    assertKeys(
      overview.globals.g0.mode,
      GLOBALS_G0_MODE_KEYS,
      "overview.globals.g0.mode",
    );
    assertKeys(
      overview.globals.g0.flags,
      GLOBALS_G0_FLAGS_KEYS,
      "overview.globals.g0.flags",
    );
    assertKeys(globals.g1, GLOBALS_G1_KEYS, "overview.globals.g1");
    assertKeys(
      overview.globals.g1.level,
      GLOBALS_G1_LEVEL_KEYS,
      "overview.globals.g1.level",
    );
    assertKeys(
      overview.globals.g1.gate,
      GLOBALS_G1_GATE_KEYS,
      "overview.globals.g1.gate",
    );
    assertKeys(globals.g2, GLOBALS_G2_KEYS, "overview.globals.g2");

    const channels = assertArray(golden.channels, "overview.channels");
    expect(channels).toHaveLength(10);
    expect(overview.channels.map((item) => item.channel)).toEqual([
      "H1",
      "H2",
      "H3",
      "H4",
      "H5",
      "H6",
      "H7",
      "H8",
      "H9",
      "H10",
    ]);
    for (const [index, entry] of channels.entries()) {
      const parsed = assertKeys(
        entry,
        CHANNEL_SUMMARY_KEYS,
        `overview.channels[${index}]`,
      );
      const item = overview.channels[index];
      expect(item.channelNumber).toBe(index + 1);
      expect(item.blockIndex).toBe(index);
      expect(item.blockSha256).toMatch(/^[0-9a-f]{64}$/);
      expect(item.peq.slotCount).toBe(31);
      expect(item.peq.decodedBandCount).toBe(31);
      expect(item.peq.functionalEvidenceClass).toBe("VERIFIED_RUNTIME");
      expect(item.peq.encodingEvidenceClass).toBe("INFERRED");
      expect(item.peq.padEvidenceClass).toBe("UNKNOWN");
      expect(item.peq.runtimeVerifiedScopeBandCount).toBe(index === 2 ? 1 : 0);
      expect(item.crossover.togglesSupported).toBe(false);
      expect(item.crossover.record).toBe(32);
      expect(item.routing.record).toBe(33);
      expect(item.routing.runtimeVerifiedScope).toBe(index === 7);
      expect(item.unknown.limiterSupported).toBe(false);
      expect(item.output.record).toBe(31);

      const output = assertKeys(
        parsed.output,
        CHANNEL_OUTPUT_SUMMARY_KEYS,
        `overview.channels[${index}].output`,
      );
      assertKeys(
        output.enable,
        OUTPUT_ENABLE_KEYS,
        `overview.channels[${index}].output.enable`,
      );
      assertKeys(
        output.polarity,
        OUTPUT_POLARITY_KEYS,
        `overview.channels[${index}].output.polarity`,
      );
      assertKeys(
        output.gain,
        OUTPUT_GAIN_KEYS,
        `overview.channels[${index}].output.gain`,
      );
      assertKeys(
        output.time,
        OUTPUT_TIME_SUMMARY_KEYS,
        `overview.channels[${index}].output.time`,
      );
      assertKeys(
        output.unknownBytes,
        OUTPUT_UNKNOWN_BYTES_KEYS,
        `overview.channels[${index}].output.unknownBytes`,
      );

      const peq = assertKeys(
        parsed.peq,
        PEQ_SUMMARY_KEYS,
        `overview.channels[${index}].peq`,
      );
      assertKeys(
        peq.verifiedScope,
        PEQ_VERIFIED_SCOPE_KEYS,
        `overview.channels[${index}].peq.verifiedScope`,
      );

      const crossover = assertKeys(
        parsed.crossover,
        CROSSOVER_SUMMARY_KEYS,
        `overview.channels[${index}].crossover`,
      );
      for (const side of ["hpf", "lpf"] as const) {
        assertKeys(
          crossover[side],
          CROSSOVER_SIDE_SUMMARY_KEYS,
          `overview.channels[${index}].crossover.${side}`,
        );
      }

      const routing = assertKeys(
        parsed.routing,
        ROUTING_SUMMARY_KEYS,
        `overview.channels[${index}].routing`,
      );
      const outside = assertArray(
        routing.outsideVerifiedValues,
        `overview.channels[${index}].routing.outsideVerifiedValues`,
      );
      for (const [outsideIndex, item] of outside.entries()) {
        assertKeys(
          item,
          ROUTING_OUTSIDE_KEYS,
          `overview.channels[${index}].routing.outsideVerifiedValues[${outsideIndex}]`,
        );
      }

      const unknown = assertKeys(
        parsed.unknown,
        CHANNEL_UNKNOWN_SUMMARY_KEYS,
        `overview.channels[${index}].unknown`,
      );
      const records = assertArray(
        unknown.records,
        `overview.channels[${index}].unknown.records`,
      );
      expect(records).toHaveLength(3);
      for (const [recordIndex, record] of records.entries()) {
        const parsedRecord = assertKeys(
          record,
          UNKNOWN_RECORD_SUMMARY_KEYS,
          `overview.channels[${index}].unknown.records[${recordIndex}]`,
        );
        expect(parsedRecord.record).toBe(34 + recordIndex);
        expect(parsedRecord.evidenceClass).toBe("UNKNOWN");
        expect(parsedRecord.readOnly).toBe(true);
      }
    }

    const h1 = overview.channels[0];
    expect(h1.output.rawHex).toBe("0000580200000106");
    expect(h1.output.enable.raw).toBe(0);
    expect(h1.output.enable.rawHex).toBe("0x00");
    expect(h1.output.enable.enabled).toBe(false);
    expect(h1.output.polarity.label).toBe("Normal");
    expect(h1.output.polarity.inverted).toBe(false);
    expect(h1.output.gain.raw).toBe(600);
    expect(h1.output.gain.gainDb).toBe(0);
    expect(h1.output.gain.inVerifiedWindow).toBe(true);
    expect(h1.output.time.raw).toBe(0);
    expect(h1.output.time.runtimeVerifiedValue).toBe(true);
    expect(h1.output.time.functionalEvidenceClass).toBe("VERIFIED_RUNTIME");
    expect(h1.output.time.encodingEvidenceClass).toBe("INFERRED");
    expect(h1.output.time.dcp680EvidenceClass).toBe("INFERRED");
    expect(h1.output.time.maxDelayEvidenceClass).toBe("UNKNOWN");
    expect(h1.output.time.persistenceEvidenceClass).toBe("UNKNOWN");
    expect(h1.output.time.testedSafeRawValues).toEqual([0, 5, 10, 20]);
    expect(h1.output.unknownBytes.hex).toBe("0106");
    expect(h1.output.unknownBytes.eqOnEvidenceClass).toBe("UNKNOWN");
    expect(h1.output.unknownBytes.eqPresetEvidenceClass).toBe("UNKNOWN");
    expect(h1.peq.nonFlatGainBandCount).toBe(12);
    expect(h1.peq.minGainDb).toBeCloseTo(-0.4);
    expect(h1.peq.maxGainDb).toBeCloseTo(7.1);
    expect(h1.crossover.hpf.freqHz).toBe(20);
    expect(h1.crossover.hpf.freqRuntimeVerifiedValue).toBe(false);
    expect(h1.crossover.hpf.typeEvidenceClass).toBe("UNKNOWN");
    expect(h1.crossover.hpf.slopeEvidenceClass).toBe("INFERRED");
    expect(h1.crossover.lpf.freqHz).toBe(16000);
    expect(h1.crossover.lpf.freqRuntimeVerifiedValue).toBe(true);
    expect(h1.crossover.lpf.slopeEvidenceClass).toBe("UNKNOWN");
    expect(h1.routing.activeLanes).toEqual([4, 5, 6, 7]);
    expect(h1.routing.offLanes).toEqual([0, 1, 2, 3]);
    expect(h1.routing.outsideVerifiedValues).toEqual([]);
    expect(h1.routing.laneEvidenceClass).toBe("VERIFIED_RUNTIME");
    expect(h1.routing.laneSemanticsEvidenceClass).toBe("INFERRED");
    expect(h1.unknown.records.map((record) => record.rawHex)).toEqual([
      "01003800f4010100",
      "a4013800f4010000",
      "0000000000000000",
    ]);

    expect(overview.channels[2].output.enable.enabled).toBe(true);
    expect(overview.channels[2].output.enable.rawHex).toBe("0x01");
    expect(overview.channels[2].peq.runtimeVerifiedScopeBandCount).toBe(1);
    expect(overview.channels[4].peq.nonFlatGainBandCount).toBe(0);
    expect(overview.channels[4].routing.activeLanes).toEqual([]);
    expect(overview.channels[5].crossover.hpf.freqHz).toBe(1000);
    expect(overview.channels[5].routing.activeLanes).toEqual([2, 3]);
    expect(overview.channels[7].routing.runtimeVerifiedScope).toBe(true);
    expect(overview.channels[8].peq.nonFlatGainBandCount).toBe(21);
    expect(overview.channels[9].routing.activeLanes).toEqual([
      0, 1, 2, 3, 4, 5, 6, 7,
    ]);

    expect(JSON.stringify(overviewGolden)).not.toContain('"bands"');
    expect(JSON.stringify(overviewGolden)).not.toContain('"writable":true');
  });

  it("never claims hardware, persistence or DSP proof and never leaks host paths", () => {
    const goldens: Array<[string, unknown]> = [
      ["connection", connectionGolden],
      ["diagnostics", diagnosticsGolden],
      ["error", errorGolden],
      ["read_channel_h1", channelGolden],
      ["overview", overviewGolden],
    ];
    for (const [label, value] of goldens) {
      const serialized = JSON.stringify(value);
      assertNoForbiddenTrue(value, label);
      assertNoHostPaths(serialized, label);
    }
    expect(JSON.stringify(connectionGolden)).not.toContain(
      '"writable":true',
    );
    expect(JSON.stringify(diagnosticsGolden)).not.toContain(
      '"persistedVerified":true',
    );
  });
});

const SAFETY_FLAGS_KEYS = exactKeys<SafetyFlagsDto>()([
  "persistedVerified",
  "dspAudioEffectVerified",
  "hardwareValidated",
]);
const OPERATION_VERIFICATION_KEYS = exactKeys<OperationVerificationDto>()([
  "ackReceived",
  "readbackPerformed",
  "readbackMatches",
  "persistedVerified",
  "dspAudioEffectVerified",
  "hardwareValidated",
]);
const SNAPSHOT_IDENTITY_KEYS = exactKeys<SnapshotIdentityDto>()([
  "identity",
  "vendorId",
  "productId",
  "firmware",
  "serial",
  "mode",
  "modeStatus",
]);
const BLOCK_SNAPSHOT_KEYS = exactKeys<BlockSnapshotDto>()([
  "block",
  "size",
  "sha256",
  "rawHex",
]);
const BANK_SNAPSHOT_KEYS = exactKeys<BankSnapshotDto>()([
  "group",
  "size",
  "sha256",
  "blocks",
]);
const GLOBALS_SNAPSHOT_KEYS = exactKeys<GlobalsSnapshotDto>()([
  "source",
  "notDeviceCapture",
  "rawHex",
  "size",
  "sha256",
]);
const SNAPSHOT_DIGESTS_KEYS = exactKeys<SnapshotDigestsDto>()([
  "bank03Sha256",
  "bank04Sha256",
  "globalsSha256",
  "snapshotDigest",
]);
const SNAPSHOT_KEYS = exactKeys<SnapshotDto>()([
  "ok",
  "simulated",
  "transport",
  "snapshotId",
  "capturedAt",
  "source",
  "schemaVersion",
  "protocolVersion",
  "fixtureSource",
  "identity",
  "fixtures",
  "bank03",
  "bank04",
  "globals",
  "digests",
  "warnings",
  "limitations",
  "verification",
]);
const PRESET_PROVENANCE_KEYS = exactKeys<PresetProvenanceDto>()([
  "fixtureSource",
  "fixtures",
]);
const PRESET_SNAPSHOT_KEYS = exactKeys<PresetSnapshotDto>()([
  "bank03",
  "bank04",
  "globals",
]);
const PRESET_TYPED_FIELDS_KEYS = exactKeys<PresetTypedFieldsDto>()([
  "channels",
  "note",
]);
const PRESET_RECORD_KEYS = exactKeys<PresetRecordDto>()([
  "schemaVersion",
  "recordKind",
  "protocolVersion",
  "presetId",
  "seriesId",
  "version",
  "name",
  "description",
  "createdAt",
  "source",
  "identity",
  "provenance",
  "sourceSnapshotId",
  "sourceCapturedAt",
  "snapshot",
  "typedFields",
  "warnings",
  "limitations",
]);
const PRESET_RESPONSE_KEYS = exactKeys<PresetResponse>()([
  "ok",
  "simulated",
  "transport",
  "localLibraryOperation",
  "deviceWrite",
  "preset",
  "warnings",
  "limitations",
  "verification",
]);
const PRESET_SUMMARY_KEYS = exactKeys<PresetSummaryDto>()([
  "presetId",
  "seriesId",
  "version",
  "name",
  "description",
  "createdAt",
  "schemaVersion",
  "recordKind",
  "source",
  "deviceIdentity",
  "firmware",
  "mode",
  "modeStatus",
  "sourceSnapshotId",
  "bank03Sha256",
  "bank04Sha256",
  "globalsSha256",
]);
const PRESET_FILE_ERROR_KEYS = exactKeys<PresetFileErrorDto>()([
  "file",
  "reason",
  "message",
]);
const PRESET_LIST_KEYS = exactKeys<PresetListResponse>()([
  "ok",
  "simulated",
  "transport",
  "localLibraryOperation",
  "deviceWrite",
  "presets",
  "errors",
  "warnings",
  "limitations",
  "verification",
]);
const PRESET_DELETE_KEYS = exactKeys<PresetDeleteResponse>()([
  "ok",
  "simulated",
  "transport",
  "localLibraryOperation",
  "deviceWrite",
  "deletedPresetId",
  "warnings",
  "limitations",
  "verification",
]);
const COMPARE_REFERENCE_KEYS = exactKeys<CompareReferenceDto>()([
  "kind",
  "id",
  "name",
  "capturedAt",
  "source",
  "deviceIdentity",
  "vendorId",
  "productId",
  "firmware",
  "serial",
  "mode",
  "modeStatus",
  "fixtureSource",
  "bank03Sha256",
  "bank04Sha256",
  "globalsSha256",
]);
const COMPARE_BYTE_DIFF_KEYS = exactKeys<CompareByteDiffDto>()([
  "recordOffset",
  "blockOffset",
  "base",
  "target",
]);
const DECODED_FIELD_DIFF_KEYS = exactKeys<DecodedFieldDiffDto>()([
  "field",
  "evidenceClass",
  "base",
  "target",
]);
const COMPARE_RECORD_KEYS = exactKeys<CompareRecordDto>()([
  "record",
  "kind",
  "baseRawHex",
  "targetRawHex",
  "byteDiffs",
  "decodedDiff",
]);
const COMPARE_CHANNEL_KEYS = exactKeys<CompareChannelDto>()([
  "channel",
  "channelNumber",
  "blockIndex",
  "blockSha256Base",
  "blockSha256Target",
  "unchangedRecordCount",
  "changedRecordCount",
  "changedRecords",
]);
const COMPARE_RESPONSE_KEYS = exactKeys<CompareResponse>()([
  "ok",
  "simulated",
  "transport",
  "readOnlyOperation",
  "base",
  "target",
  "metadataWarnings",
  "bank03Equal",
  "globalsEqual",
  "totalRecords",
  "unchangedRecords",
  "changedRecords",
  "channels",
  "warnings",
  "limitations",
  "verification",
]);
const BYTE_DIFF_KEYS = exactKeys<ByteDiffDto>()([
  "recordOffset",
  "blockOffset",
  "predecessor",
  "proposed",
]);
const PLANNED_WRITE_KEYS = exactKeys<PlannedWriteDto>()([
  "block",
  "record",
  "kind",
  "predecessorHex",
  "proposedHex",
  "byteDiffs",
  "evidenceClass",
  "evidenceScope",
  "risk",
]);
const PLAN_DIGESTS_KEYS = exactKeys<PlanDigestsDto>()([
  "sessionDigest",
  "stateDigest",
  "predecessorDigest",
  "targetDigest",
  "targetSnapshotDigest",
]);
const PLAN_RESPONSE_KEYS = exactKeys<PlanResponse>()([
  "ok",
  "simulated",
  "transport",
  "planId",
  "planKind",
  "approvedToApply",
  "confirmationRequired",
  "confirmationValue",
  "expiresAt",
  "channel",
  "channelNumber",
  "blockIndex",
  "sourceSnapshotId",
  "digests",
  "writes",
  "writeCount",
  "writesAttempted",
  "writesPerformed",
  "a1Frames",
  "a2Frames",
  "performsWrites",
  "metadataWarnings",
  "warnings",
  "limitations",
  "verification",
]);
const RECORD_EXECUTION_KEYS = exactKeys<RecordExecutionDto>()([
  "block",
  "record",
  "kind",
  "status",
  "ackReceived",
  "readbackPerformed",
  "readbackMatches",
  "errorCode",
  "message",
]);
const EXECUTE_FAILURE_KEYS = exactKeys<ExecuteFailureDto>()([
  "code",
  "message",
  "block",
  "record",
  "stage",
  "writeStateUnknown",
  "ackReceived",
  "readbackMatches",
]);
const BLOCK_DIGEST_KEYS = exactKeys<BlockDigestDto>()([
  "block",
  "sha256",
  "matches",
]);
const VERIFY_BYTE_DIFF_KEYS = exactKeys<VerifyByteDiffDto>()([
  "recordOffset",
  "blockOffset",
  "expected",
  "actual",
]);
const VERIFY_RECORD_DIFF_KEYS = exactKeys<VerifyRecordDiffDto>()([
  "block",
  "record",
  "kind",
  "expectedHex",
  "actualHex",
  "byteDiffs",
]);
const READBACK_VERIFICATION_KEYS = exactKeys<ReadbackVerificationDto>()([
  "performed",
  "matches",
  "expectedBank04Sha256",
  "actualBank04Sha256",
  "blocks",
  "mismatches",
]);
const EXECUTE_PLAN_KEYS = exactKeys<ExecutePlanResponse>()([
  "ok",
  "simulated",
  "transport",
  "planId",
  "planKind",
  "result",
  "backupSnapshotId",
  "backupBank04Sha256",
  "targetBank04Sha256",
  "writesAttempted",
  "writesPerformed",
  "a1Frames",
  "a2Frames",
  "stateMutated",
  "stateMutatedObserved",
  "records",
  "readbackVerification",
  "failure",
  "verification",
  "warnings",
  "limitations",
]);
const VERIFY_TARGET_KEYS = exactKeys<VerifyTargetDto>()([
  "kind",
  "id",
  "bank04Sha256",
]);
const VERIFY_STATE_KEYS = exactKeys<VerifyStateResponse>()([
  "ok",
  "simulated",
  "transport",
  "matched",
  "target",
  "readbackBank04Sha256",
  "blocks",
  "diffs",
  "matchedRecords",
  "mismatchedRecords",
  "writesAttempted",
  "writesPerformed",
  "a1Frames",
  "a2Frames",
  "stateMutated",
  "verification",
  "warnings",
  "limitations",
]);

const PROOF_FALSE_KEYS = [
  "persistedVerified",
  "dspEffectVerified",
  "dspAudioEffectVerified",
  "hardwareValidated",
  "hardwareAccess",
  "networkAccess",
  "deviceWrite",
];

function assertNoProofTrue(value: unknown, path: string): void {
  if (Array.isArray(value)) {
    value.forEach((item, index) =>
      assertNoProofTrue(item, `${path}[${index}]`),
    );
    return;
  }
  if (value !== null && typeof value === "object") {
    for (const [key, child] of Object.entries(value)) {
      if (PROOF_FALSE_KEYS.includes(key)) {
        expect(child, `${path}.${key} must not be true`).not.toBe(true);
      }
      assertNoProofTrue(child, `${path}.${key}`);
    }
  }
}

describe("P3-05a snapshot/preset/plan/execute/verify contract goldens", () => {
  it("snapshot golden matches SnapshotDto keys and safety invariants", () => {
    const snapshot = assertKeys(snapshotGolden, SNAPSHOT_KEYS, "snapshot");
    expect(snapshot.simulated).toBe(true);
    expect(snapshot.transport).toBe("simulator");
    expect(snapshot.source).toBe("simulator");
    expect(snapshot.schemaVersion).toBe(1);
    expect(snapshot.protocolVersion).toBe(1);
    assertKeys(snapshot.identity, SNAPSHOT_IDENTITY_KEYS, "snapshot.identity");
    expect((snapshot.identity as Record<string, unknown>).mode).toBeNull();
    expect((snapshot.identity as Record<string, unknown>).modeStatus).toBe(
      "unknown",
    );
    const fixtures = assertArray(snapshot.fixtures, "snapshot.fixtures");
    expect(fixtures).toHaveLength(2);
    for (const [index, fixture] of fixtures.entries()) {
      assertKeys(fixture, FIXTURE_KEYS, `snapshot.fixtures[${index}]`);
    }
    for (const bankName of ["bank03", "bank04"] as const) {
      const bank = assertKeys(
        snapshot[bankName],
        BANK_SNAPSHOT_KEYS,
        `snapshot.${bankName}`,
      );
      const blocks = assertArray(bank.blocks, `snapshot.${bankName}.blocks`);
      for (const [index, block] of blocks.entries()) {
        assertKeys(
          block,
          BLOCK_SNAPSHOT_KEYS,
          `snapshot.${bankName}.blocks[${index}]`,
        );
      }
    }
    expect(assertArray(
      (snapshot.bank03 as Record<string, unknown>).blocks,
      "bank03 blocks",
    )).toHaveLength(5);
    expect(assertArray(
      (snapshot.bank04 as Record<string, unknown>).blocks,
      "bank04 blocks",
    )).toHaveLength(10);
    assertKeys(snapshot.globals, GLOBALS_SNAPSHOT_KEYS, "snapshot.globals");
    expect((snapshot.globals as Record<string, unknown>).notDeviceCapture).toBe(
      true,
    );
    assertKeys(snapshot.digests, SNAPSHOT_DIGESTS_KEYS, "snapshot.digests");
    assertKeys(snapshot.verification, SAFETY_FLAGS_KEYS, "snapshot.verification");
    expect(snapshot.verification).toEqual({
      persistedVerified: false,
      dspAudioEffectVerified: false,
      hardwareValidated: false,
    });
    expect(snapshot.capturedAt).toBe(0);
  });

  it("preset_save golden matches PresetRecordDto keys and immutable metadata", () => {
    const response = assertKeys(
      presetSaveGolden,
      PRESET_RESPONSE_KEYS,
      "preset_save",
    );
    expect(response.simulated).toBe(true);
    expect(response.transport).toBe("simulator");
    expect(response.localLibraryOperation).toBe(true);
    expect(response.deviceWrite).toBe(false);
    const preset = assertKeys(
      response.preset,
      PRESET_RECORD_KEYS,
      "preset_save.preset",
    );
    expect(preset.schemaVersion).toBe(1);
    expect(preset.recordKind).toBe("zac009.preset.v1");
    expect(preset.presetId).toBe("preset-normalized");
    expect(preset.seriesId).toBe("series-normalized");
    expect(preset.version).toBe(1);
    expect(preset.createdAt).toBe(0);
    expect(preset.sourceCapturedAt).toBe(0);
    assertKeys(preset.identity, SNAPSHOT_IDENTITY_KEYS, "preset.identity");
    assertKeys(
      preset.provenance,
      PRESET_PROVENANCE_KEYS,
      "preset.provenance",
    );
    expect(assertArray(
      (preset.provenance as Record<string, unknown>).fixtures,
      "preset.provenance.fixtures",
    )).toHaveLength(2);
    const snapshot = assertKeys(
      preset.snapshot,
      PRESET_SNAPSHOT_KEYS,
      "preset.snapshot",
    );
    for (const bankName of ["bank03", "bank04"] as const) {
      const bank = assertKeys(
        (snapshot as Record<string, unknown>)[bankName],
        BANK_SNAPSHOT_KEYS,
        `preset.snapshot.${bankName}`,
      );
      const blocks = assertArray(bank.blocks, `preset.snapshot.${bankName}.blocks`);
      for (const [index, block] of blocks.entries()) {
        assertKeys(
          block,
          BLOCK_SNAPSHOT_KEYS,
          `preset.snapshot.${bankName}.blocks[${index}]`,
        );
      }
    }
    assertKeys(
      (snapshot as Record<string, unknown>).globals,
      GLOBALS_SNAPSHOT_KEYS,
      "preset.snapshot.globals",
    );
    const typed = assertKeys(
      preset.typedFields,
      PRESET_TYPED_FIELDS_KEYS,
      "preset.typedFields",
    );
    const channels = assertArray(typed.channels, "preset.typedFields.channels");
    expect(channels).toHaveLength(10);
    for (const [index, channel] of channels.entries()) {
      assertKeys(
        channel,
        CHANNEL_SUMMARY_KEYS,
        `preset.typedFields.channels[${index}]`,
      );
    }
    assertKeys(response.verification, SAFETY_FLAGS_KEYS, "preset.verification");
    expect(response.verification).toEqual({
      persistedVerified: false,
      dspAudioEffectVerified: false,
      hardwareValidated: false,
    });
  });

  it("compare golden matches CompareResponse keys and read-only invariants", () => {
    const response = assertKeys(compareGolden, COMPARE_RESPONSE_KEYS, "compare");
    expect(response.simulated).toBe(true);
    expect(response.transport).toBe("simulator");
    expect(response.readOnlyOperation).toBe(true);
    expect(response.totalRecords).toBe(370);
    expect(response.changedRecords).toBe(0);
    expect(response.unchangedRecords).toBe(370);
    for (const side of ["base", "target"] as const) {
      const reference = assertKeys(
        response[side],
        COMPARE_REFERENCE_KEYS,
        `compare.${side}`,
      );
      expect((reference as Record<string, unknown>).mode).toBeNull();
      expect((reference as Record<string, unknown>).modeStatus).toBe("unknown");
      expect((reference as Record<string, unknown>).capturedAt).toBe(0);
    }
    const metadataWarnings = assertArray(
      response.metadataWarnings,
      "compare.metadataWarnings",
    );
    expect(
      metadataWarnings.some(
        (warning) =>
          typeof warning === "string" && warning.includes("mode"),
      ),
    ).toBe(true);
    const channels = assertArray(response.channels, "compare.channels");
    expect(channels).toHaveLength(10);
    for (const [index, channel] of channels.entries()) {
      const parsed = assertKeys(
        channel,
        COMPARE_CHANNEL_KEYS,
        `compare.channels[${index}]`,
      );
      expect(parsed.changedRecords).toEqual([]);
    }
    assertKeys(response.verification, SAFETY_FLAGS_KEYS, "compare.verification");
    expect(response.verification).toEqual({
      persistedVerified: false,
      dspAudioEffectVerified: false,
      hardwareValidated: false,
    });
    // Key lists for diff entries are exercised with synthetic shapes.
    assertKeys(
      {
        recordOffset: 2,
        blockOffset: 138,
        base: 1,
        target: 2,
      },
      COMPARE_BYTE_DIFF_KEYS,
      "compare.byteDiff",
    );
    assertKeys(
      {
        field: "eq.gain.raw",
        evidenceClass: "INFERRED",
        base: "600",
        target: "593",
      },
      DECODED_FIELD_DIFF_KEYS,
      "compare.decodedFieldDiff",
    );
    assertKeys(
      {
        record: 17,
        kind: "peq",
        baseRawHex: "00",
        targetRawHex: "01",
        byteDiffs: [],
        decodedDiff: [],
      },
      COMPARE_RECORD_KEYS,
      "compare.record",
    );
  });

  it("plan_apply golden matches PlanResponse keys and zero-write reminder", () => {
    const plan = assertKeys(planApplyGolden, PLAN_RESPONSE_KEYS, "plan_apply");
    expect(plan.simulated).toBe(true);
    expect(plan.transport).toBe("simulator");
    expect(plan.planKind).toBe("apply");
    expect(plan.planId).toBe("plan-normalized");
    expect(plan.confirmationValue).toBe("plan-normalized");
    expect(plan.confirmationRequired).toBe(true);
    expect(plan.approvedToApply).toBe(true);
    expect(plan.expiresAt).toBe(0);
    expect(plan.writesAttempted).toBe(0);
    expect(plan.writesPerformed).toBe(false);
    expect(plan.a1Frames).toBe(0);
    expect(plan.performsWrites).toBe(false);
    expect(plan.writeCount).toBe(1);
    assertKeys(plan.digests, PLAN_DIGESTS_KEYS, "plan.digests");
    expect((plan.digests as Record<string, unknown>).sessionDigest).toBe(
      "session-digest-normalized",
    );
    const writes = assertArray(plan.writes, "plan.writes");
    expect(writes).toHaveLength(1);
    for (const [index, write] of writes.entries()) {
      const parsedWrite = assertKeys(
        write,
        PLANNED_WRITE_KEYS,
        `plan.writes[${index}]`,
      );
      const diffs = assertArray(
        parsedWrite.byteDiffs,
        `plan.writes[${index}].byteDiffs`,
      );
      for (const [diffIndex, diff] of diffs.entries()) {
        assertKeys(
          diff,
          BYTE_DIFF_KEYS,
          `plan.writes[${index}].byteDiffs[${diffIndex}]`,
        );
      }
    }
    assertKeys(plan.verification, SAFETY_FLAGS_KEYS, "plan.verification");
    expect(plan.verification).toEqual({
      persistedVerified: false,
      dspAudioEffectVerified: false,
      hardwareValidated: false,
    });
  });

  it("execute_plan golden matches ExecutePlanResponse keys and truthful accounting", () => {
    const result = assertKeys(
      executePlanGolden,
      EXECUTE_PLAN_KEYS,
      "execute_plan",
    );
    expect(result.simulated).toBe(true);
    expect(result.transport).toBe("simulator");
    expect(result.planId).toBe("plan-normalized");
    expect(result.planKind).toBe("apply");
    expect(result.result).toBe("applied");
    expect(result.ok).toBe(true);
    expect(result.writesAttempted).toBe(1);
    expect(result.writesPerformed).toBe(true);
    expect(result.a1Frames).toBe(1);
    const a1Frames = result.a1Frames as number;
    expect(result.writesPerformed).toBe(a1Frames > 0);
    expect(result.stateMutated).toBe(true);
    expect(result.stateMutatedObserved).toBe(true);
    expect(result.failure).toBeNull();
    const records = assertArray(result.records, "execute_plan.records");
    expect(records).toHaveLength(1);
    for (const [index, record] of records.entries()) {
      const parsedRecord = assertKeys(
        record,
        RECORD_EXECUTION_KEYS,
        `execute_plan.records[${index}]`,
      );
      expect(parsedRecord.ackReceived).toBe(true);
      expect(parsedRecord.readbackMatches).toBe(true);
      expect(parsedRecord.status).toBe("readback_matched");
    }
    const readback = assertKeys(
      result.readbackVerification,
      READBACK_VERIFICATION_KEYS,
      "execute_plan.readbackVerification",
    );
    expect(readback.performed).toBe(true);
    expect(readback.matches).toBe(true);
    expect(readback.mismatches).toEqual([]);
    const blocks = assertArray(readback.blocks, "readbackVerification.blocks");
    expect(blocks).toHaveLength(10);
    for (const [index, block] of blocks.entries()) {
      assertKeys(
        block,
        BLOCK_DIGEST_KEYS,
        `execute_plan.readbackVerification.blocks[${index}]`,
      );
    }
    const verification = assertKeys(
      result.verification,
      OPERATION_VERIFICATION_KEYS,
      "execute_plan.verification",
    );
    expect(verification).toEqual({
      ackReceived: true,
      readbackPerformed: true,
      readbackMatches: true,
      persistedVerified: false,
      dspAudioEffectVerified: false,
      hardwareValidated: false,
    });
    // Failure/diff shapes validated via synthetic objects.
    assertKeys(
      {
        code: "ack_rejected",
        message: "example",
        block: 2,
        record: 17,
        stage: "ack-receive",
        writeStateUnknown: true,
        ackReceived: false,
        readbackMatches: false,
      },
      EXECUTE_FAILURE_KEYS,
      "execute_plan.failureShape",
    );
    assertKeys(
      {
        block: 2,
        record: 17,
        kind: "peq",
        expectedHex: "00",
        actualHex: "01",
        byteDiffs: [],
      },
      VERIFY_RECORD_DIFF_KEYS,
      "execute_plan.verifyRecordDiffShape",
    );
    assertKeys(
      {
        recordOffset: 2,
        blockOffset: 138,
        expected: 0,
        actual: 1,
      },
      VERIFY_BYTE_DIFF_KEYS,
      "execute_plan.verifyByteDiffShape",
    );
  });

  it("verify_state golden matches VerifyStateResponse keys and separates classes", () => {
    const verified = assertKeys(
      verifyStateGolden,
      VERIFY_STATE_KEYS,
      "verify_state",
    );
    expect(verified.simulated).toBe(true);
    expect(verified.transport).toBe("simulator");
    expect(verified.matched).toBe(true);
    expect(verified.writesAttempted).toBe(0);
    expect(verified.writesPerformed).toBe(false);
    expect(verified.a1Frames).toBe(0);
    expect(verified.stateMutated).toBe(false);
    expect(verified.diffs).toEqual([]);
    expect(verified.matchedRecords).toBe(370);
    expect(verified.mismatchedRecords).toBe(0);
    assertKeys(verified.target, VERIFY_TARGET_KEYS, "verify.target");
    const blocks = assertArray(verified.blocks, "verify.blocks");
    expect(blocks).toHaveLength(10);
    for (const [index, block] of blocks.entries()) {
      assertKeys(block, BLOCK_DIGEST_KEYS, `verify.blocks[${index}]`);
    }
    const verification = assertKeys(
      verified.verification,
      OPERATION_VERIFICATION_KEYS,
      "verify.verification",
    );
    expect(verification).toEqual({
      ackReceived: false,
      readbackPerformed: true,
      readbackMatches: true,
      persistedVerified: false,
      dspAudioEffectVerified: false,
      hardwareValidated: false,
    });
  });

  it("new error goldens keep stable structured keys", () => {
    for (const [label, golden] of [
      ["error_confirmation_required", errorConfirmationGolden],
      ["error_stale_plan", errorStaleGolden],
    ] as const) {
      const error = assertKeys(golden, ERROR_KEYS, label);
      expect(error.code).toBe(
        label === "error_confirmation_required"
          ? "confirmation_required"
          : "stale_plan",
      );
      expect(typeof error.message).toBe("string");
    }
  });

  it("new goldens contain no proof-true claims or host paths", () => {
    for (const [label, value] of [
      ["snapshot", snapshotGolden],
      ["preset_save", presetSaveGolden],
      ["compare", compareGolden],
      ["plan_apply", planApplyGolden],
      ["execute_plan", executePlanGolden],
      ["verify_state", verifyStateGolden],
      ["error_confirmation_required", errorConfirmationGolden],
      ["error_stale_plan", errorStaleGolden],
    ] as const) {
      assertNoProofTrue(value, label);
      assertNoHostPaths(JSON.stringify(value), label);
    }
  });
});

describe("P3-05a preset list/delete, restore plan and error goldens", () => {
  it("preset_list golden matches PresetListResponse keys", () => {
    const list = assertKeys(presetListGolden, PRESET_LIST_KEYS, "preset_list");
    expect(list.simulated).toBe(true);
    expect(list.transport).toBe("simulator");
    expect(list.localLibraryOperation).toBe(true);
    expect(list.deviceWrite).toBe(false);
    const presets = assertArray(list.presets, "preset_list.presets");
    expect(presets).toHaveLength(1);
    for (const [index, preset] of presets.entries()) {
      const parsed = assertKeys(
        preset,
        PRESET_SUMMARY_KEYS,
        `preset_list.presets[${index}]`,
      );
      expect(parsed.presetId).toBe("preset-normalized");
      expect(parsed.seriesId).toBe("series-normalized");
      expect(parsed.createdAt).toBe(0);
      expect(parsed.mode).toBeNull();
      expect(parsed.modeStatus).toBe("unknown");
    }
    const errors = assertArray(list.errors, "preset_list.errors");
    for (const [index, error] of errors.entries()) {
      assertKeys(error, PRESET_FILE_ERROR_KEYS, `preset_list.errors[${index}]`);
    }
    assertKeys(list.verification, SAFETY_FLAGS_KEYS, "preset_list.verification");
    expect(list.verification).toEqual({
      persistedVerified: false,
      dspAudioEffectVerified: false,
      hardwareValidated: false,
    });
    assertKeys(
      { file: "bad.json", reason: "invalid_json", message: "static" },
      PRESET_FILE_ERROR_KEYS,
      "preset_file_error_shape",
    );
  });

  it("preset_delete golden matches PresetDeleteResponse keys", () => {
    const response = assertKeys(
      presetDeleteGolden,
      PRESET_DELETE_KEYS,
      "preset_delete",
    );
    expect(response.simulated).toBe(true);
    expect(response.transport).toBe("simulator");
    expect(response.localLibraryOperation).toBe(true);
    expect(response.deviceWrite).toBe(false);
    expect(response.deletedPresetId).toBe("preset-normalized");
    assertKeys(response.verification, SAFETY_FLAGS_KEYS, "preset_delete.verification");
    expect(response.verification).toEqual({
      persistedVerified: false,
      dspAudioEffectVerified: false,
      hardwareValidated: false,
    });
  });

  it("plan_restore golden matches PlanResponse keys with restore metadata warnings", () => {
    const plan = assertKeys(planRestoreGolden, PLAN_RESPONSE_KEYS, "plan_restore");
    expect(plan.simulated).toBe(true);
    expect(plan.transport).toBe("simulator");
    expect(plan.planKind).toBe("restore");
    expect(plan.planId).toBe("plan-normalized");
    expect(plan.confirmationValue).toBe("plan-normalized");
    expect(plan.channel).toBeNull();
    expect(plan.channelNumber).toBeNull();
    expect(plan.blockIndex).toBeNull();
    expect(typeof plan.sourceSnapshotId).toBe("string");
    expect(plan.writesAttempted).toBe(0);
    expect(plan.writesPerformed).toBe(false);
    expect(plan.a1Frames).toBe(0);
    expect(plan.performsWrites).toBe(false);
    assertKeys(plan.digests, PLAN_DIGESTS_KEYS, "plan_restore.digests");
    const metadataWarnings = assertArray(
      plan.metadataWarnings,
      "plan_restore.metadataWarnings",
    );
    expect(
      metadataWarnings.some(
        (warning) =>
          typeof warning === "string" && warning.includes("mode"),
      ),
    ).toBe(true);
    const writes = assertArray(plan.writes, "plan_restore.writes");
    expect(writes.length).toBeGreaterThan(0);
    for (const [index, write] of writes.entries()) {
      assertKeys(write, PLANNED_WRITE_KEYS, `plan_restore.writes[${index}]`);
    }
    assertKeys(plan.verification, SAFETY_FLAGS_KEYS, "plan_restore.verification");
    expect(plan.verification).toEqual({
      persistedVerified: false,
      dspAudioEffectVerified: false,
      hardwareValidated: false,
    });
  });

  it("additional error goldens keep stable structured keys", () => {
    for (const [label, golden, expectedCode] of [
      ["error_confirmation_mismatch", errorConfirmationMismatchGolden, "confirmation_mismatch"],
      ["error_policy_rejected", errorPolicyRejectedGolden, "policy_rejected"],
      ["error_invalid_request", errorInvalidRequestGolden, "invalid_request"],
    ] as const) {
      const error = assertKeys(golden, ERROR_KEYS, label);
      expect(error.code).toBe(expectedCode);
      expect(typeof error.message).toBe("string");
    }
  });

  it("additional goldens contain no proof-true claims or host paths", () => {
    for (const [label, value] of [
      ["preset_list", presetListGolden],
      ["preset_delete", presetDeleteGolden],
      ["plan_restore", planRestoreGolden],
      ["error_confirmation_mismatch", errorConfirmationMismatchGolden],
      ["error_policy_rejected", errorPolicyRejectedGolden],
      ["error_invalid_request", errorInvalidRequestGolden],
    ] as const) {
      assertNoProofTrue(value, label);
      assertNoHostPaths(JSON.stringify(value), label);
    }
  });
});


const RAW_LOG_ENTRY_KEYS = exactKeys<RawLogEntryDto>()([
  "seq",
  "direction",
  "hex",
  "length",
  "kind",
  "address",
  "slot",
  "group",
  "index",
  "selector",
  "echo",
  "payloadLen",
  "note",
]);
const OPERATION_HISTORY_KEYS = exactKeys<OperationHistoryDto>()([
  "seq",
  "action",
  "summary",
  "channel",
  "planKind",
  "result",
  "errorCode",
  "a1Frames",
  "a2Frames",
  "writesAttempted",
  "writesPerformed",
  "ackReceived",
  "readbackPerformed",
  "readbackMatches",
]);
const DIAGNOSTICS_TRACE_KEYS = exactKeys<DiagnosticsTraceResponse>()([
  "ok",
  "simulated",
  "transport",
  "readOnly",
  "appVersion",
  "contractVersion",
  "serviceReady",
  "failure",
  "logLimit",
  "logTotal",
  "logTruncated",
  "rawLog",
  "historyLimit",
  "historyTotal",
  "historyTruncated",
  "operationHistory",
  "a1FramesTotal",
  "a2FramesTotal",
  "warnings",
  "limitations",
  "verification",
  "hardwareAccess",
  "networkAccess",
  "persistenceEnabled",
]);
const DIAGNOSTICS_EXPORT_SAFETY_KEYS = exactKeys<DiagnosticsExportSafetyDto>()([
  "simulated",
  "readOnly",
  "hardwareAccess",
  "networkAccess",
  "persistenceEnabled",
  "persistedVerified",
  "dspEffectVerified",
  "hardwareValidated",
  "a1FramesTotal",
  "a2FramesTotal",
]);
const DIAGNOSTICS_EXPORT_KEYS = exactKeys<DiagnosticsExportResponse>()([
  "ok",
  "simulated",
  "transport",
  "readOnly",
  "appVersion",
  "contractVersion",
  "protocolVersion",
  "exportSchema",
  "mimeType",
  "filenameHint",
  "content",
  "contentSha256",
  "contentBytes",
  "warnings",
  "limitations",
  "verification",
  "hardwareAccess",
  "networkAccess",
  "persistenceEnabled",
]);
const PRESET_LOADED_METADATA_KEYS = exactKeys<PresetLoadedMetadataDto>()([
  "presetId",
  "seriesId",
  "version",
  "name",
  "createdAt",
  "source",
  "identity",
  "fixtureSource",
  "sourceSnapshotId",
  "sourceCapturedAt",
  "schemaVersion",
  "protocolVersion",
  "bank03Sha256",
  "bank04Sha256",
  "globalsSha256",
  "snapshotDigest",
]);
const PRESET_LOAD_SNAPSHOT_KEYS = exactKeys<PresetLoadSnapshotResponse>()([
  "ok",
  "simulated",
  "transport",
  "localLibraryOperation",
  "deviceWrite",
  "loadedFromPreset",
  "presetId",
  "snapshotId",
  "metadata",
  "warnings",
  "limitations",
  "verification",
]);

describe("P3-07 remediation contract goldens (diagnostics trace/export, preset load)", () => {
  it("diagnostics_trace golden matches raw log and operation history keys", () => {
    const trace = diagnosticsTraceGolden as unknown as DiagnosticsTraceResponse;
    assertKeys(
      diagnosticsTraceGolden,
      DIAGNOSTICS_TRACE_KEYS,
      "diagnostics_trace",
      ["failure"],
    );
    expect(trace.ok).toBe(true);
    expect(trace.simulated).toBe(true);
    expect(trace.transport).toBe("simulator");
    expect(trace.readOnly).toBe(true);
    expect(trace.serviceReady).toBe(true);
    expect(trace.failure).toBeUndefined();
    expect(trace.logLimit).toBe(200);
    expect(trace.historyLimit).toBe(200);
    expect(trace.a1FramesTotal).toBe(0);
    expect(trace.hardwareAccess).toBe(false);
    expect(trace.networkAccess).toBe(false);
    expect(trace.persistenceEnabled).toBe(false);
    const rawLog = assertArray(trace.rawLog, "trace.rawLog");
    expect(rawLog.length).toBeGreaterThan(0);
    for (const [index, entry] of rawLog.entries()) {
      const parsed = assertKeys(
        entry,
        RAW_LOG_ENTRY_KEYS,
        `trace.rawLog[${index}]`,
      );
      expect(String(parsed.hex)).toMatch(/^[0-9a-f]*$/);
      expect(String(parsed.note)).not.toContain("\n");
    }
    const history = assertArray(
      trace.operationHistory,
      "trace.operationHistory",
    );
    expect(history.length).toBeGreaterThan(0);
    for (const [index, entry] of history.entries()) {
      const parsed = assertKeys(
        entry,
        OPERATION_HISTORY_KEYS,
        `trace.operationHistory[${index}]`,
      );
      expect(parsed.a1Frames).toBe(0);
      expect(parsed.writesPerformed).toBe(false);
    }
    assertKeys(
      diagnosticsTraceGolden.verification,
      VERIFICATION_KEYS,
      "trace.verification",
    );
    expect(trace.verification).toEqual({
      persistedVerified: false,
      dspEffectVerified: false,
      hardwareValidated: false,
    });
  });

  it("diagnostics_export golden carries deterministic sanitized bundle content", () => {
    const exported =
      diagnosticsExportGolden as unknown as DiagnosticsExportResponse;
    assertKeys(
      diagnosticsExportGolden,
      DIAGNOSTICS_EXPORT_KEYS,
      "diagnostics_export",
    );
    expect(exported.ok).toBe(true);
    expect(exported.readOnly).toBe(true);
    expect(exported.exportSchema).toBe("zac-studio-diagnostics-export/1");
    expect(exported.mimeType).toBe("application/json");
    expect(exported.filenameHint).toBe("zac-studio-diagnostics.json");
    expect(exported.protocolVersion).toBe(1);
    expect(exported.contentSha256).toMatch(/^[0-9a-f]{64}$/);
    expect(new TextEncoder().encode(exported.content).length).toBe(
      exported.contentBytes,
    );
    expect(exported.hardwareAccess).toBe(false);
    expect(exported.networkAccess).toBe(false);
    expect(exported.persistenceEnabled).toBe(false);
    const bundle = JSON.parse(exported.content) as Record<string, unknown>;
    assertKeys(
      bundle,
      [
        "schema",
        "appVersion",
        "contractVersion",
        "protocolVersion",
        "connection",
        "diagnostics",
        "trace",
        "warnings",
        "limitations",
        "verification",
        "safety",
      ],
      "export.content",
    );
    expect(bundle.schema).toBe("zac-studio-diagnostics-export/1");
    expect(bundle.appVersion).toBe("0.1.0");
    expect(bundle.contractVersion).toBe(1);
    expect(bundle.protocolVersion).toBe(1);
    const safety = assertKeys(
      bundle.safety,
      DIAGNOSTICS_EXPORT_SAFETY_KEYS,
      "export.content.safety",
    );
    expect(safety.persistedVerified).toBe(false);
    expect(safety.dspEffectVerified).toBe(false);
    expect(safety.hardwareValidated).toBe(false);
    expect(safety.hardwareAccess).toBe(false);
    expect(safety.networkAccess).toBe(false);
    expect(safety.persistenceEnabled).toBe(false);
    expect(assertArray(bundle.warnings, "export.warnings").length).toBeGreaterThan(0);
    expect(assertArray(bundle.limitations, "export.limitations").length).toBeGreaterThan(0);
    assertKeys(bundle.diagnostics, DIAGNOSTICS_KEYS, "export.content.diagnostics", [
      "failure",
    ]);
    assertKeys(bundle.trace, DIAGNOSTICS_TRACE_KEYS, "export.content.trace", [
      "failure",
    ]);
  });

  it("preset_load_snapshot golden matches metadata/registry response keys", () => {
    const response =
      presetLoadSnapshotGolden as unknown as PresetLoadSnapshotResponse;
    assertKeys(
      presetLoadSnapshotGolden,
      PRESET_LOAD_SNAPSHOT_KEYS,
      "preset_load_snapshot",
    );
    expect(response.ok).toBe(true);
    expect(response.simulated).toBe(true);
    expect(response.transport).toBe("simulator");
    expect(response.localLibraryOperation).toBe(true);
    expect(response.deviceWrite).toBe(false);
    expect(response.loadedFromPreset).toBe(true);
    expect(response.presetId).toBe("preset-normalized");
    expect(response.snapshotId).toMatch(/^snap_[0-9a-f]{64}$/);
    assertKeys(
      response.metadata,
      PRESET_LOADED_METADATA_KEYS,
      "preset_load_snapshot.metadata",
    );
    const metadata = response.metadata;
    expect(metadata.presetId).toBe("preset-normalized");
    expect(metadata.seriesId).toBe("series-normalized");
    expect(metadata.createdAt).toBe(0);
    expect(metadata.sourceCapturedAt).toBe(0);
    expect(metadata.schemaVersion).toBe(1);
    expect(metadata.protocolVersion).toBe(1);
    expect(metadata.snapshotDigest).toMatch(/^[0-9a-f]{64}$/);
    expect(response.snapshotId).toBe(`snap_${metadata.snapshotDigest}`);
    assertKeys(metadata.identity, SNAPSHOT_IDENTITY_KEYS, "loaded.identity");
    expect(metadata.identity.mode).toBeNull();
    expect(metadata.identity.modeStatus).toBe("unknown");
    assertKeys(
      response.verification,
      SAFETY_FLAGS_KEYS,
      "preset_load_snapshot.verification",
    );
    expect(response.verification).toEqual({
      persistedVerified: false,
      dspAudioEffectVerified: false,
      hardwareValidated: false,
    });
    expect(response.warnings.length).toBeGreaterThanOrEqual(2);
    expect(response.limitations.length).toBeGreaterThan(0);
  });

  it("corrupted preset error golden keeps structured path-free error keys", () => {
    const error = errorPresetCorruptedGolden as unknown as StudioError;
    assertKeys(
      errorPresetCorruptedGolden,
      ERROR_KEYS,
      "error_preset_corrupted",
    );
    expect(error.code).toBe("preset_corrupted");
    expect(typeof error.message).toBe("string");
    expect(error.details).toEqual({
      presetId: "badpreset",
      reason: "invalid_json",
    });
  });

  it("P3-07 goldens contain no proof-true claims or host paths", () => {
    for (const [label, value] of [
      ["diagnostics_trace", diagnosticsTraceGolden],
      ["diagnostics_export", diagnosticsExportGolden],
      ["preset_load_snapshot", presetLoadSnapshotGolden],
      ["error_preset_corrupted", errorPresetCorruptedGolden],
    ] as const) {
      assertNoProofTrue(value, label);
      assertNoHostPaths(JSON.stringify(value), label);
    }
    const exported =
      diagnosticsExportGolden as unknown as DiagnosticsExportResponse;
    assertKeys(
      diagnosticsExportGolden,
      DIAGNOSTICS_EXPORT_KEYS,
      "diagnostics_export",
    );
    assertNoHostPaths(exported.content, "diagnostics_export.content");
  });
});
