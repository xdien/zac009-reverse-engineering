/**
 * Explicit TypeScript interfaces mirroring the Rust DTOs in
 * `src-tauri/src/dto.rs` (serde `camelCase`).
 *
 * Drift protection: Rust contract tests (`src-tauri/tests/contracts.rs`) pin
 * serialized JSON to the shared goldens in `apps/studio/contracts/*.json`, and
 * `src/test/contract.test.ts` loads those same goldens and validates the key
 * sets and invariant values declared here.
 *
 * Literal safety types (`simulated: true`, `readOnly: true`, mode `null`,
 * verification flags `false`) encode the scaffold's no-hardware/no-write/no-
 * proof boundary in the type system as well as at runtime.
 */

export type EvidenceClass =
  | "VERIFIED_STATIC"
  | "VERIFIED_RUNTIME"
  | "OFFLINE_EMULATED"
  | "INFERRED"
  | "UNKNOWN";

export interface StudioError {
  code: string;
  message: string;
  details?: Record<string, unknown>;
}

export interface VerificationFlags {
  persistedVerified: false;
  dspEffectVerified: false;
  hardwareValidated: false;
}

export interface DeviceInfo {
  identity: string;
  vendorId: number | null;
  productId: number | null;
  firmware: string;
  serial: string;
  state: string;
  mode: null;
  modeStatus: "unknown";
  readOnly: true;
  writePolicy: string;
}

export interface FixtureInfo {
  name: string;
  sha256: string;
  expectedSha256: string;
  size: number;
  evidenceClass: string;
  mode: number;
  firmwareVersion: string;
  provenance: string;
  limitations: string;
}

export interface GlobalsInfo {
  source: "simulator-default";
  notDeviceCapture: true;
  rawHex: string;
  size: number;
  sha256: string;
  note: string;
}

export interface ProtocolInfo {
  name: string;
  reportSize: number;
  framing: string;
  expectedFirmware: string;
  expectedIdentity: string;
  firmwareMatchesExpected: boolean;
  identityMatchesExpected: boolean;
  sessionVersionVerified: boolean;
}

export interface ConnectionResponse {
  ok: true;
  simulated: true;
  transport: "simulator";
  readOnly: true;
  appVersion: string;
  contractVersion: number;
  fixtureSource: string;
  device: DeviceInfo;
  fixtures: FixtureInfo[];
  globals: GlobalsInfo;
  protocol: ProtocolInfo;
  verification: VerificationFlags;
  warnings: string[];
  limitations: string[];
}

export interface SessionInfo {
  writePolicy: string;
  verified: boolean;
  faulted: boolean;
  closed: boolean;
  deviceIdentityMatches: boolean;
  writeRecoveryState: string;
  dspEffectVerified: false;
  persistedVerified: false;
  readCalls: number;
}

export interface EvidenceSummary {
  source: string;
  classes: EvidenceClass[];
  auxiliaryMarkers: string[];
  note: string;
}

export interface DiagnosticsResponse {
  ok: true;
  simulated: true;
  transport: "simulator";
  readOnly: true;
  appVersion: string;
  contractVersion: number;
  serviceReady: boolean;
  failure?: StudioError;
  device: DeviceInfo | null;
  session: SessionInfo | null;
  fixtures: FixtureInfo[];
  fixtureSource: string;
  globals: GlobalsInfo | null;
  evidence: EvidenceSummary;
  unsupported: string[];
  warnings: string[];
  limitations: string[];
  verification: VerificationFlags;
  hardwareAccess: false;
  networkAccess: false;
  persistenceEnabled: false;
}

export interface RawRecordDto {
  record: number;
  offset: number;
  rawHex: string;
  kind: "peq" | "output" | "crossover" | "routing" | "unknown" | string;
}

export interface OutputEnableDto {
  raw: number;
  rawHex: string;
  enabled: boolean | null;
  legacyDisplay: string;
  withinVerifiedValues: boolean;
  evidenceClass: EvidenceClass;
}

export interface OutputPolarityDto {
  raw: number;
  rawHex: string;
  inverted: boolean | null;
  label: string;
  legacySdkLabel: string | null;
  withinVerifiedValues: boolean;
  evidenceClass: EvidenceClass;
}

export interface OutputGainDto {
  raw: number;
  gainDb: number;
  panelLevel: number;
  inVerifiedWindow: boolean;
  evidenceClass: EvidenceClass;
  verifiedWindowMin: number;
  verifiedWindowMax: number;
}

export interface OutputTimeDto {
  raw: number;
  runtimeVerifiedValue: boolean;
  inferredDelaySeconds: number;
  inferredDelayMs: number;
  inferredDelayUs: number;
  dcp680HypothesisMs: number;
  dcp680Display: string;
  dcp680Hypothesis: string;
  dcp680LegacyConfidence: string;
  dcp680EvidenceClass: EvidenceClass;
  functionalEvidenceClass: EvidenceClass;
  encodingEvidenceClass: EvidenceClass;
  maxDelayEvidenceClass: EvidenceClass;
  persistenceEvidenceClass: EvidenceClass;
  testedSafeRawValues: number[];
}

export interface OutputUnknownBytesDto {
  eqOnRaw: number;
  eqOnHex: string;
  eqPresetRaw: number;
  eqPresetHex: string;
  hex: string;
  eqOnEvidenceClass: EvidenceClass;
  eqPresetEvidenceClass: EvidenceClass;
  note: string;
}

export interface OutputRecordDto {
  record: number;
  offset: number;
  rawHex: string;
  enable: OutputEnableDto;
  polarity: OutputPolarityDto;
  gain: OutputGainDto;
  time: OutputTimeDto;
  unknownBytes: OutputUnknownBytesDto;
}

export interface PeqFreqDto {
  raw: number;
  hz: number;
  runtimeVerifiedValue: boolean;
  inStaticCandidateRange: boolean;
  evidenceClass: EvidenceClass;
  encodingEvidenceClass: EvidenceClass;
}

export interface PeqGainDto {
  raw: number;
  db: number;
  runtimeVerifiedValue: boolean;
  inSoftwareRange: boolean;
  evidenceClass: EvidenceClass;
  encodingEvidenceClass: EvidenceClass;
}

export interface PeqBandwidthDto {
  raw: number;
  octaves: number;
  encodingStatus: string;
  runtimeVerifiedValue: boolean;
  inSoftwareRange: boolean;
  evidenceClass: EvidenceClass;
  encodingEvidenceClass: EvidenceClass;
}

export interface PeqPadDto {
  hex: string;
  evidenceClass: EvidenceClass;
}

export interface PeqBandDto {
  record: number;
  offset: number;
  rawHex: string;
  freq: PeqFreqDto;
  gain: PeqGainDto;
  bandwidth: PeqBandwidthDto;
  pad: PeqPadDto;
  runtimeVerifiedScope: boolean;
}

export interface PeqVerifiedScopeDto {
  channel: string;
  block: number;
  record: number;
  note: string;
}

export interface PeqDto {
  bands: PeqBandDto[];
  tailHex: string;
  bandCount: number;
  verifiedScope: PeqVerifiedScopeDto;
}

export interface CrossoverFreqDto {
  raw: number;
  hz: number;
  runtimeVerifiedValue: boolean;
  evidenceClass: EvidenceClass;
}

export interface CrossoverCodeDto {
  raw: number;
  rawHex: string;
  dcp680CandidateLabel: string | null;
  evidenceClass: EvidenceClass;
  note: string;
}

export interface CrossoverDto {
  record: number;
  offset: number;
  rawHex: string;
  hpfFreq: CrossoverFreqDto;
  hpfType: CrossoverCodeDto;
  hpfSlope: CrossoverCodeDto;
  lpfFreq: CrossoverFreqDto;
  lpfType: CrossoverCodeDto;
  lpfSlope: CrossoverCodeDto;
  togglesSupported: false;
  note: string;
}

export interface RoutingOutsideDto {
  lane: number;
  raw: number;
  rawHex: string;
}

export interface RoutingLaneDto {
  lane: number;
  raw: number;
  rawHex: string;
  physicalPercentCandidate: number | null;
  inCandidateRange: boolean;
  inConservativeVerifiedValues: boolean;
  sideHypothesis: string;
  evidenceClass: EvidenceClass;
  semanticsEvidenceClass: EvidenceClass;
}

export interface RoutingDto {
  record: number;
  offset: number;
  rawHex: string;
  output: number | null;
  activeLanes: number[];
  offLanes: number[];
  outsideVerifiedValues: RoutingOutsideDto[];
  lanes: RoutingLaneDto[];
  runtimeVerifiedScope: boolean;
  hypothesis: string;
}

export interface UnknownRecordDto {
  record: number;
  offset: number;
  rawHex: string;
  evidenceClass: "UNKNOWN";
  readOnly: true;
  note: string;
}

export interface EvidenceEntryDto {
  field: string;
  evidenceClass: EvidenceClass;
  encodingEvidenceClass: EvidenceClass | null;
  basis: string;
}

export interface ChannelReadResponse {
  ok: true;
  simulated: true;
  transport: "simulator";
  readOnly: true;
  channel: string;
  channelNumber: number;
  blockIndex: number;
  group: number;
  blockSize: number;
  blockSha256: string;
  rawHex: string;
  records: RawRecordDto[];
  output: OutputRecordDto;
  peq: PeqDto;
  crossover: CrossoverDto;
  routing: RoutingDto;
  unknownRecords: UnknownRecordDto[];
  evidence: EvidenceEntryDto[];
  unsupported: string[];
  limitations: string[];
  verification: VerificationFlags;
}

export interface GlobalsG0ModeDto {
  raw: number;
  rawHex: string;
  label: "UNKNOWN";
  evidenceClass: "UNKNOWN";
}

export interface GlobalsG0FlagsDto {
  raw: number;
  rawHex: string;
  bootReadyBit0: boolean;
  peerStatusBit1: boolean;
  evidenceClass: EvidenceClass;
}

export interface GlobalsG0Dto {
  rawHex: string;
  mode: GlobalsG0ModeDto;
  flags: GlobalsG0FlagsDto;
  unknownBytesHex: string;
}

export interface GlobalsG1LevelDto {
  raw: number;
  rawHex: string;
  panelLevel: number;
  gainDbApproximation: number;
  inRuntimeVerifiedWindow: boolean;
  evidenceClass: EvidenceClass;
}

export interface GlobalsG1GateDto {
  raw: number;
  rawHex: string;
  open: boolean;
  evidenceClass: EvidenceClass;
}

export interface GlobalsG1Dto {
  rawHex: string;
  level: GlobalsG1LevelDto;
  gate: GlobalsG1GateDto;
  unknownBytesHex: string;
}

export interface GlobalsG2Dto {
  rawHex: string;
  evidenceClass: "UNKNOWN";
  note: string;
}

export interface OverviewGlobalsDto {
  source: string;
  notDeviceCapture: true;
  rawHex: string;
  size: number;
  sha256: string;
  g0: GlobalsG0Dto;
  g1: GlobalsG1Dto;
  g2: GlobalsG2Dto;
  note: string;
}

export interface OutputTimeSummaryDto {
  raw: number;
  runtimeVerifiedValue: boolean;
  inferredDelayMs: number;
  dcp680HypothesisMs: number;
  dcp680Display: string;
  functionalEvidenceClass: EvidenceClass;
  encodingEvidenceClass: EvidenceClass;
  dcp680EvidenceClass: EvidenceClass;
  maxDelayEvidenceClass: EvidenceClass;
  persistenceEvidenceClass: EvidenceClass;
  testedSafeRawValues: number[];
}

export interface ChannelOutputSummaryDto {
  record: number;
  rawHex: string;
  enable: OutputEnableDto;
  polarity: OutputPolarityDto;
  gain: OutputGainDto;
  time: OutputTimeSummaryDto;
  unknownBytes: OutputUnknownBytesDto;
}

export interface PeqSummaryDto {
  slotCount: number;
  decodedBandCount: number;
  runtimeVerifiedScopeBandCount: number;
  nonFlatGainBandCount: number;
  minGainDb: number;
  maxGainDb: number;
  functionalEvidenceClass: EvidenceClass;
  encodingEvidenceClass: EvidenceClass;
  padEvidenceClass: EvidenceClass;
  verifiedScope: PeqVerifiedScopeDto;
  note: string;
}

export interface CrossoverSideSummaryDto {
  freqHz: number;
  freqRaw: number;
  freqRuntimeVerifiedValue: boolean;
  freqEvidenceClass: EvidenceClass;
  typeRawHex: string;
  typeEvidenceClass: EvidenceClass;
  slopeRawHex: string;
  slopeEvidenceClass: EvidenceClass;
}

export interface CrossoverSummaryDto {
  record: number;
  rawHex: string;
  hpf: CrossoverSideSummaryDto;
  lpf: CrossoverSideSummaryDto;
  togglesSupported: false;
  note: string;
}

export interface RoutingSummaryDto {
  record: number;
  rawHex: string;
  output: number | null;
  activeLanes: number[];
  offLanes: number[];
  outsideVerifiedValues: RoutingOutsideDto[];
  laneEvidenceClass: EvidenceClass;
  laneSemanticsEvidenceClass: EvidenceClass;
  runtimeVerifiedScope: boolean;
  hypothesis: string;
}

export interface UnknownRecordSummaryDto {
  record: number;
  rawHex: string;
  evidenceClass: "UNKNOWN";
  readOnly: true;
}

export interface ChannelUnknownSummaryDto {
  records: UnknownRecordSummaryDto[];
  limiterSupported: false;
  note: string;
}

export interface ChannelSummaryDto {
  channel: string;
  channelNumber: number;
  blockIndex: number;
  blockSha256: string;
  output: ChannelOutputSummaryDto;
  peq: PeqSummaryDto;
  crossover: CrossoverSummaryDto;
  routing: RoutingSummaryDto;
  unknown: ChannelUnknownSummaryDto;
}

export interface OverviewResponse {
  ok: true;
  simulated: true;
  transport: "simulator";
  readOnly: true;
  appVersion: string;
  contractVersion: number;
  fixtureSource: string;
  deviceMode: null;
  deviceModeStatus: "unknown";
  fixtureModeNote: string;
  globals: OverviewGlobalsDto;
  channels: ChannelSummaryDto[];
  limiterSupported: false;
  unsupported: string[];
  warnings: string[];
  limitations: string[];
  verification: VerificationFlags;
}
