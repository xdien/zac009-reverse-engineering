# ADR-0005 — ZAC Studio application stack and platform boundary

- Status: Accepted (Phase 0), with Phase 3 implementation gates
- Date: 2026-12-27
- Owners: Lead / frontend / transport

## Context

The owner wants a usable local-first desktop application first, with a
maintainable Rust core and a TypeScript/React UI, and a later path to mobile
and possible Bluetooth control. The current environment is Linux; other
platforms are not yet verified. No store publication is authorized by the
roadmap.

## Decision

- **Application shell:** Tauri 2.
- **Frontend:** React + TypeScript, built with Vite and served as a static
  frontend inside the desktop app; no Next.js/SSR server runtime.
- **Core:** the Rust workspace from ADR-0001, exposed through narrow typed
  Tauri commands/events. Never expose arbitrary shell, raw HID or unrestricted
  filesystem commands to the frontend.
- **Local-first:** core tuning, presets, demo/simulator mode and analysis work
  without accounts, cloud backend or required internet.
- **Platform support:** implement and test on the available Linux environment
  first. Document Windows/macOS and mobile targets as untested until actually
  built/smoke-tested; do not claim cross-platform validation from compile-only
  checks.
- **Simulator:** Phase 2 adds a pure-Rust stateful mock transport/device distinct
  from the existing Python Unicorn MCU emulator. Modeled audio response curves
  are labeled nominal, not measured.
- **Dependencies:** pin/lock versions after checking current official docs during
  Phase 3; keep capabilities/permissions minimal; avoid native dependencies
  unless needed and license-reviewed.
- **Mobile/Bluetooth:** reuse Rust domain logic and responsive UI, but only add
  an actual transport after a separately discovered protocol satisfies
  read-only, security and validation gates. ATS2825 advertising "dsp play"
  proves Bluetooth audio only, not a control interface.
- **Release:** no installer publication, account/cloud deployment, signing or
  store submission without explicit owner approval.

## Consequences

- Phase 0/1/2 offline core and CLI can proceed without Tauri or hardware.
- Frontend work starts in Phase 3 against simulator/mock contracts and does not
  block on hardware or Bluetooth discovery.
- Cross-platform claims require explicit build/test evidence.
