import { describe, expect, it } from "vitest";

import connectionGolden from "../../contracts/connection.json";
import diagnosticsGolden from "../../contracts/diagnostics.json";
import errorGolden from "../../contracts/error_invalid_channel.json";
import overviewGolden from "../../contracts/overview.json";
import channelGolden from "../../contracts/read_channel_h1.json";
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
