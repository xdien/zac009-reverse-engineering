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
  `schema_version: 1` and for each fixture:
  `path`, `size`, `sha256`, `kind`, `source`, `evidence_class`, `limitations`,
  and (where applicable) `firmware_version`, `mode`, `block`, `record`,
  `test_ids` and `raw_fields`.
- Provenance must cite an existing repo artifact/test/doc. Synthetic fixtures
  are explicitly `kind: "synthetic"`; never label them hardware captures.
- Do not embed secrets or live-device identifiers in fixtures or manifest.
  Diagnostics export is sanitized separately.
- Keep binary evidence in place; manifest records hashes rather than duplicating
  large binary blobs. A fixture entry is immutable by path/hash: if a value is
  corrected, add a new entry/version and record the reason in the report.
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
