# ADR-0001 — Workspace layering and Rust stack

- Status: Accepted (Phase 0)
- Date: 2026-12-27
- Owners: Architecture / lead

## Context

ZAC Studio needs an original, maintainable tuning application while preserving
the Python reference SDK and reverse-engineering evidence. The existing repo
has no Rust workspace, no Tauri app and no tracked project context for this
development program. The application must remain usable offline and later
support mobile/wireless adapters without rewriting domain logic.

## Decision

Adopt a Rust workspace under `crates/` with strict layer boundaries:

1. `zac009-protocol` — pure wire codecs, checksums, report boundaries,
   validation and typed errors. No HID, filesystem, UI or async runtime.
2. `zac009-transport` — typed identity/state/errors and a bounded byte-message
   transport trait with explicit deadlines. USB HID report-ID/fragmentation
   normalization belongs in the USB adapter, not in the protocol crate.
3. `zac009-core` (next implementation slice) — session lifecycle, operation
   serialization, RMW/write plans, evidence/safety policy, backups/restore.
4. `zac009-simulator`, `zac009-analysis`, `zac009-cli` — added when real
   implementation exists; no empty placeholder crates.
5. `apps/zac009-studio` — Tauri 2 + React/TypeScript UI added in Phase 3.
6. `python-zac009/` remains the reference/oracle and is not a runtime
   dependency of the desktop app.

Use stable Rust, edition 2024, workspace MSRV **1.85**, `unsafe_code = "forbid"`,
`cargo fmt`, `clippy -D warnings` and focused tests. `rust-toolchain.toml`
tracks the `stable` channel with clippy/rustfmt (development used Rust 1.100.1
on 2026-12-27); the source must remain compatible with 1.85, and a 1.85 CI
check is required once that toolchain is available. Commit `Cargo.lock` for
reproducible dependency resolution. Initial crates are std-only; add
dependencies only with an explicit need and license/reproducibility review.

Do not infer a crate license or add package metadata from this ADR. The repo
currently has no `LICENSE` file; publishing is disabled (`publish = false`) and
license choice remains an owner/release decision.

## Consequences

- Protocol tests are deterministic, fast and valid without a device.
- Future BLE/SPP/mobile adapters implement their own wire framing rather than
  pretending to be USB HID.
- The core can be exercised with a mock transport in Phase 1/2.
- Additional crates require real responsibilities; empty scaffolding is
  avoided.

## Deferred decisions

- Concrete async/blocking bridge strategy is recorded in ADR-0002.
- Frontend framework/plugin versions are locked in Phase 3 after a toolchain
  check against official Tauri documentation.
