# ADR-0004 — Fixture versioning and provenance

- Status: Accepted (Phase 0)
- Date: 2026-12-27
- Owners: Protocol / QA / lead

## Context

Tests and the app must use reproducible byte fixtures without inventing captures
or leaking secrets. Existing firmware/RAM/EEPROM artifacts were obtained from
prior authorized reverse-engineering work and have recorded hashes.

## Decision

- `fixtures/manifest.json` is the machine-readable index, with
  `schema: "zac009-fixture-manifest/1"`, `schema_version: "1.0.0"` and for each
  fixture/metadata/protocol entry:
  `path` (or `id`), `size`/`sha256` (for files), `kind`, `provenance`,
  `evidence_class`, `limitations`, `firmware_version`, `mode`, `block`,
  `record`, `raw_values` and `test_ids`. `null` in the structured fields means
  not applicable or not established by the cited source; never infer a value to
  fill a gap. Where applicable entries may carry additional protocol keys
  (`frame_hex`, `checksum`, `payload_hex`, `record_hex`, `block_sha256`,
  `diff_vs_baseline`, etc.).
- Canonical provenance key is `provenance` across `fixtures[]`,
  `metadata_fixtures[]` and `protocol_fixtures[]`. `schema_version` is a semver
  string; changes to structure bump it and are recorded in the manifest notes
  and this ADR. Add-only field additions use the same schema version only when
  existing readers remain compatible.
- Provenance must cite an existing repo artifact/test/doc. Synthetic fixtures
  are explicitly `evidence_class: "SYNTHETIC"`; never label them hardware
  captures. Offline emulation fixtures use `OFFLINE_EMULATED`.
- Do not embed **new** secrets or live-device identifiers in fixtures or
  manifest. Diagnostics export is sanitized separately. Preserved historical
  evidence may already contain legacy device identifiers (for example the
  tracked prior `python-zac009/export-01/manifest.json`); such a file is indexed
  in `metadata_fixtures[]`, documented as a preservation exception and must not
  be used as a template for new captures or external distribution; provide a
  sanitized copy if distribution outside the repo is needed.
- Keep binary evidence in place; manifest records hashes rather than duplicating
  large binary blobs. A fixture entry is immutable by path/hash: if a value is
  corrected, add a new entry/version or record the reason in the manifest
  notes/report (see the inspector-fixture limitation correction in the notes).
- Golden protocol vectors in Rust tests must match Python reference encode/decode
  bytes for the same input. Verified captured frames may be used only with
  their evidence class and limitations.
- The manifest covers at least the existing ZAC-009 firmware, RAM, EEPROM bank
  and synthetic protocol/measurement fixtures. Unknown records are not promoted
  to typed/supported fixtures until evidence exists.

## Consequences

- `cargo test` and Python tests can share hashes/provenance without a runtime
  dependency on Python.
- Reviewers can detect an invented fixture, silent binary replacement or
  source mismatch from the manifest.
- Adding new evidence requires updating the manifest and documenting its scope.
