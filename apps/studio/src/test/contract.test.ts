import { describe, expect, it } from "vitest";

import connectionGolden from "../../contracts/connection.json";
import diagnosticsGolden from "../../contracts/diagnostics.json";
import errorGolden from "../../contracts/error_invalid_channel.json";
import channelGolden from "../../contracts/read_channel_h1.json";
import type {
  ChannelReadResponse,
  ConnectionResponse,
  CrossoverCodeDto,
  CrossoverDto,
  CrossoverFreqDto,
  DeviceInfo,
  DiagnosticsResponse,
  EvidenceEntryDto,
  EvidenceSummary,
  FixtureInfo,
  GlobalsInfo,
  OutputEnableDto,
  OutputGainDto,
  OutputPolarityDto,
  OutputRecordDto,
  OutputTimeDto,
  OutputUnknownBytesDto,
  PeqBandDto,
  PeqBandwidthDto,
  PeqDto,
  PeqFreqDto,
  PeqGainDto,
  PeqPadDto,
  PeqVerifiedScopeDto,
  ProtocolInfo,
  RawRecordDto,
  RoutingDto,
  RoutingLaneDto,
  RoutingOutsideDto,
  SessionInfo,
  StudioError,
  UnknownRecordDto,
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
const ERROR_KEYS = exactKeys<StudioError>()(["code", "message", "details"]);

const connection = connectionGolden as unknown as ConnectionResponse;
const diagnostics = diagnosticsGolden as unknown as DiagnosticsResponse;
const error = errorGolden as unknown as StudioError;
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

  it("never claims hardware, persistence or DSP proof and never leaks host paths", () => {
    const goldens: Array<[string, unknown]> = [
      ["connection", connectionGolden],
      ["diagnostics", diagnosticsGolden],
      ["error", errorGolden],
      ["read_channel_h1", channelGolden],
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
