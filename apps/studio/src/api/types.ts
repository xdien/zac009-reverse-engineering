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
 * verification flags `false`) encode the simulator-only no-hardware/no-proof
 * boundary in the type system as well as at runtime. Simulator-only writes
 * exist exclusively through explicit dry-run plan + confirmation commands.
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

export interface RawLogEntryDto {
  seq: number;
  direction: string;
  hex: string;
  length: number;
  kind: number | null;
  address: number | null;
  slot: number | null;
  group: number | null;
  index: number | null;
  selector: number | null;
  echo: string | null;
  payloadLen: number | null;
  note: string;
}

export interface OperationHistoryDto {
  seq: number;
  action: string;
  summary: string;
  channel: string | null;
  planKind: string | null;
  result: string | null;
  errorCode: string | null;
  a1Frames: number;
  a2Frames: number;
  writesAttempted: number;
  writesPerformed: boolean;
  ackReceived: boolean | null;
  readbackPerformed: boolean | null;
  readbackMatches: boolean | null;
}

export interface DiagnosticsTraceResponse {
  ok: true;
  simulated: true;
  transport: "simulator";
  readOnly: true;
  appVersion: string;
  contractVersion: number;
  serviceReady: boolean;
  failure?: StudioError;
  logLimit: number;
  logTotal: number;
  logTruncated: boolean;
  rawLog: RawLogEntryDto[];
  historyLimit: number;
  historyTotal: number;
  historyTruncated: boolean;
  operationHistory: OperationHistoryDto[];
  a1FramesTotal: number;
  a2FramesTotal: number;
  warnings: string[];
  limitations: string[];
  verification: VerificationFlags;
  hardwareAccess: false;
  networkAccess: false;
  persistenceEnabled: false;
}

export interface DiagnosticsExportSafetyDto {
  simulated: true;
  readOnly: true;
  hardwareAccess: false;
  networkAccess: false;
  persistenceEnabled: false;
  persistedVerified: false;
  dspEffectVerified: false;
  hardwareValidated: false;
  a1FramesTotal: number;
  a2FramesTotal: number;
}

export interface DiagnosticsExportResponse {
  ok: true;
  simulated: true;
  transport: "simulator";
  readOnly: true;
  appVersion: string;
  contractVersion: number;
  protocolVersion: number;
  exportSchema: string;
  mimeType: string;
  filenameHint: string;
  content: string;
  contentSha256: string;
  contentBytes: number;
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

/* ------------------------------------------------------------------ */
/* P3-05a local presets, snapshots, dry-run plans, apply/verify/restore */
/* ------------------------------------------------------------------ */

export interface SafetyFlagsDto {
  persistedVerified: false;
  dspAudioEffectVerified: false;
  hardwareValidated: false;
}

export interface OperationVerificationDto {
  ackReceived: boolean;
  readbackPerformed: boolean;
  readbackMatches: boolean;
  persistedVerified: false;
  dspAudioEffectVerified: false;
  hardwareValidated: false;
}

export interface BlockSnapshotDto {
  block: number;
  size: number;
  sha256: string;
  rawHex: string;
}

export interface BankSnapshotDto {
  group: number;
  size: number;
  sha256: string;
  blocks: BlockSnapshotDto[];
}

export interface GlobalsSnapshotDto {
  source: string;
  notDeviceCapture: true;
  rawHex: string;
  size: number;
  sha256: string;
}

export interface SnapshotIdentityDto {
  identity: string;
  vendorId: number | null;
  productId: number | null;
  firmware: string;
  serial: string;
  mode: null;
  modeStatus: "unknown";
}

export interface SnapshotDigestsDto {
  bank03Sha256: string;
  bank04Sha256: string;
  globalsSha256: string;
  snapshotDigest: string;
}

export interface SnapshotDto {
  ok: true;
  simulated: true;
  transport: "simulator";
  snapshotId: string;
  capturedAt: number;
  source: "simulator";
  schemaVersion: number;
  protocolVersion: number;
  fixtureSource: string;
  identity: SnapshotIdentityDto;
  fixtures: FixtureInfo[];
  bank03: BankSnapshotDto;
  bank04: BankSnapshotDto;
  globals: GlobalsSnapshotDto;
  digests: SnapshotDigestsDto;
  warnings: string[];
  limitations: string[];
  verification: SafetyFlagsDto;
}

export interface PresetProvenanceDto {
  fixtureSource: string;
  fixtures: FixtureInfo[];
}

export interface PresetSnapshotDto {
  bank03: BankSnapshotDto;
  bank04: BankSnapshotDto;
  globals: GlobalsSnapshotDto;
}

export interface PresetTypedFieldsDto {
  channels: ChannelSummaryDto[];
  note: string;
}

export interface PresetRecordDto {
  schemaVersion: number;
  recordKind: string;
  protocolVersion: number;
  presetId: string;
  seriesId: string;
  version: number;
  name: string;
  description: string | null;
  createdAt: number;
  source: string;
  identity: SnapshotIdentityDto;
  provenance: PresetProvenanceDto;
  sourceSnapshotId: string;
  sourceCapturedAt: number;
  snapshot: PresetSnapshotDto;
  typedFields: PresetTypedFieldsDto;
  warnings: string[];
  limitations: string[];
}

export interface PresetResponse {
  ok: true;
  simulated: true;
  transport: "simulator";
  localLibraryOperation: true;
  deviceWrite: false;
  preset: PresetRecordDto;
  warnings: string[];
  limitations: string[];
  verification: SafetyFlagsDto;
}

export interface PresetSummaryDto {
  presetId: string;
  seriesId: string;
  version: number;
  name: string;
  description: string | null;
  createdAt: number;
  schemaVersion: number;
  recordKind: string;
  source: string;
  deviceIdentity: string;
  firmware: string;
  mode: null;
  modeStatus: "unknown";
  sourceSnapshotId: string;
  bank03Sha256: string;
  bank04Sha256: string;
  globalsSha256: string;
}

export interface PresetFileErrorDto {
  file: string;
  reason: string;
  message: string;
}

export interface PresetListResponse {
  ok: true;
  simulated: true;
  transport: "simulator";
  localLibraryOperation: true;
  deviceWrite: false;
  presets: PresetSummaryDto[];
  errors: PresetFileErrorDto[];
  warnings: string[];
  limitations: string[];
  verification: SafetyFlagsDto;
}

export interface PresetLoadedMetadataDto {
  presetId: string;
  seriesId: string;
  version: number;
  name: string;
  createdAt: number;
  source: string;
  identity: SnapshotIdentityDto;
  fixtureSource: string;
  sourceSnapshotId: string;
  sourceCapturedAt: number;
  schemaVersion: number;
  protocolVersion: number;
  bank03Sha256: string;
  bank04Sha256: string;
  globalsSha256: string;
  snapshotDigest: string;
}

export interface PresetLoadSnapshotResponse {
  ok: true;
  simulated: true;
  transport: "simulator";
  localLibraryOperation: true;
  deviceWrite: false;
  loadedFromPreset: true;
  presetId: string;
  snapshotId: string;
  metadata: PresetLoadedMetadataDto;
  warnings: string[];
  limitations: string[];
  verification: SafetyFlagsDto;
}

export interface PresetDeleteResponse {
  ok: true;
  simulated: true;
  transport: "simulator";
  localLibraryOperation: true;
  deviceWrite: false;
  deletedPresetId: string;
  warnings: string[];
  limitations: string[];
  verification: SafetyFlagsDto;
}

export interface PresetSaveRequest {
  name: string;
  description?: string | null;
  snapshotId?: string | null;
}

export interface PresetIdRequest {
  presetId: string;
}

export interface CompareSourceRequest {
  presetId?: string | null;
  snapshotId?: string | null;
  current?: boolean | null;
}

export interface CompareRequest {
  base: CompareSourceRequest;
  target: CompareSourceRequest;
}

export interface CompareReferenceDto {
  kind: "preset" | "snapshot" | "current" | string;
  id: string | null;
  name: string | null;
  capturedAt: number | null;
  source: string;
  deviceIdentity: string;
  vendorId: number | null;
  productId: number | null;
  firmware: string;
  serial: string;
  mode: null;
  modeStatus: "unknown";
  fixtureSource: string;
  bank03Sha256: string;
  bank04Sha256: string;
  globalsSha256: string;
}

export interface CompareByteDiffDto {
  recordOffset: number;
  blockOffset: number;
  base: number;
  target: number;
}

export interface DecodedFieldDiffDto {
  field: string;
  evidenceClass: EvidenceClass;
  base: string;
  target: string;
}

export interface CompareRecordDto {
  record: number;
  kind: string;
  baseRawHex: string;
  targetRawHex: string;
  byteDiffs: CompareByteDiffDto[];
  decodedDiff: DecodedFieldDiffDto[];
}

export interface CompareChannelDto {
  channel: string;
  channelNumber: number;
  blockIndex: number;
  blockSha256Base: string;
  blockSha256Target: string;
  unchangedRecordCount: number;
  changedRecordCount: number;
  changedRecords: CompareRecordDto[];
}

export interface CompareResponse {
  ok: true;
  simulated: true;
  transport: "simulator";
  readOnlyOperation: true;
  base: CompareReferenceDto;
  target: CompareReferenceDto;
  metadataWarnings: string[];
  bank03Equal: boolean;
  globalsEqual: boolean;
  totalRecords: number;
  unchangedRecords: number;
  changedRecords: number;
  channels: CompareChannelDto[];
  warnings: string[];
  limitations: string[];
  verification: SafetyFlagsDto;
}

export interface PeqBandChangeRequest {
  band: number;
  freqHz?: number | null;
  gainRaw?: number | null;
  bandwidthRaw?: number | null;
}

export interface RoutingLaneChangeRequest {
  lane: number;
  value: number;
}

export interface CrossoverChangeRequest {
  hpfFrequencyHz?: number | null;
  lpfFrequencyHz?: number | null;
}

export interface TimeAlignmentChangeRequest {
  timeRaw: number;
}

export interface ChangeSetRequest {
  peqBands?: PeqBandChangeRequest[] | null;
  routingLanes?: RoutingLaneChangeRequest[] | null;
  crossover?: CrossoverChangeRequest | null;
  timeAlignment?: TimeAlignmentChangeRequest | null;
}

export interface ApplyPlanRequest {
  channel: string;
  changes: ChangeSetRequest;
}

export interface PlanRestoreRequest {
  snapshotId: string;
}

export interface ExecutePlanRequest {
  planId: string;
  confirmPlanId?: string | null;
}

export interface VerifyStateRequest {
  snapshotId?: string | null;
  planId?: string | null;
}

export interface ByteDiffDto {
  recordOffset: number;
  blockOffset: number;
  predecessor: number;
  proposed: number;
}

export interface PlannedWriteDto {
  block: number;
  record: number;
  kind: string;
  predecessorHex: string;
  proposedHex: string;
  byteDiffs: ByteDiffDto[];
  evidenceClass: EvidenceClass;
  evidenceScope: string;
  risk: string;
}

export interface PlanDigestsDto {
  sessionDigest: string;
  stateDigest: string;
  predecessorDigest: string;
  targetDigest: string;
  targetSnapshotDigest: string;
}

export interface PlanResponse {
  ok: true;
  simulated: true;
  transport: "simulator";
  planId: string;
  planKind: "apply" | "restore";
  approvedToApply: boolean;
  confirmationRequired: true;
  confirmationValue: string;
  expiresAt: number;
  channel: string | null;
  channelNumber: number | null;
  blockIndex: number | null;
  sourceSnapshotId: string | null;
  digests: PlanDigestsDto;
  writes: PlannedWriteDto[];
  writeCount: number;
  writesAttempted: 0;
  writesPerformed: boolean;
  a1Frames: number;
  a2Frames: number;
  performsWrites: false;
  metadataWarnings: string[];
  warnings: string[];
  limitations: string[];
  verification: SafetyFlagsDto;
}

export interface RecordExecutionDto {
  block: number;
  record: number;
  kind: string;
  status: string;
  ackReceived: boolean;
  readbackPerformed: boolean;
  readbackMatches: boolean;
  errorCode: string | null;
  message: string | null;
}

export interface ExecuteFailureDto {
  code: string;
  message: string;
  block: number;
  record: number;
  stage: string | null;
  writeStateUnknown: boolean;
  ackReceived: boolean;
  readbackMatches: boolean;
}

export interface BlockDigestDto {
  block: number;
  sha256: string;
  matches: boolean;
}

export interface VerifyByteDiffDto {
  recordOffset: number;
  blockOffset: number;
  expected: number;
  actual: number;
}

export interface VerifyRecordDiffDto {
  block: number;
  record: number;
  kind: string;
  expectedHex: string;
  actualHex: string;
  byteDiffs: VerifyByteDiffDto[];
}

export interface ReadbackVerificationDto {
  performed: boolean;
  matches: boolean;
  expectedBank04Sha256: string;
  actualBank04Sha256: string;
  blocks: BlockDigestDto[];
  mismatches: VerifyRecordDiffDto[];
}

export interface ExecutePlanResponse {
  ok: boolean;
  simulated: true;
  transport: "simulator";
  planId: string;
  planKind: "apply" | "restore";
  result:
    | "applied"
    | "restored"
    | "partial"
    | "unknown_after_write"
    | "failed_before_write"
    | string;
  backupSnapshotId: string;
  backupBank04Sha256: string;
  targetBank04Sha256: string;
  writesAttempted: number;
  writesPerformed: boolean;
  a1Frames: number;
  a2Frames: number;
  stateMutated: boolean;
  stateMutatedObserved: boolean;
  records: RecordExecutionDto[];
  readbackVerification: ReadbackVerificationDto;
  failure: ExecuteFailureDto | null;
  verification: OperationVerificationDto;
  warnings: string[];
  limitations: string[];
}

export interface VerifyTargetDto {
  kind: "snapshot" | "plan" | string;
  id: string;
  bank04Sha256: string;
}

export interface VerifyStateResponse {
  ok: true;
  simulated: true;
  transport: "simulator";
  matched: boolean;
  target: VerifyTargetDto;
  readbackBank04Sha256: string;
  blocks: BlockDigestDto[];
  diffs: VerifyRecordDiffDto[];
  matchedRecords: number;
  mismatchedRecords: number;
  writesAttempted: 0;
  writesPerformed: boolean;
  a1Frames: number;
  a2Frames: number;
  stateMutated: false;
  verification: OperationVerificationDto;
  warnings: string[];
  limitations: string[];
}
