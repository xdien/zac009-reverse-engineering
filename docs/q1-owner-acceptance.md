# Q1 owner acceptance record (GATE-Q1-OWNER)

Date: 2026-12-30 21:21 +07. Source: owner message on Discord:
> "Tôi đã chạy thử xác nhận app chạy tốt bao gồm kết nối đến thiết bị thật và đọc các thông số chưa ghi"

Owner-reported evidence on the Gentoo workstation:
- The Q1 Qt/QML AppImage ran successfully on Gentoo.
- It connected to the real ZAC-009 device over USB HID.
- It read/displayed the device parameters; the owner confirms **no write**
  ("chưa ghi") was performed.

Artifact: `ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage`, 34,748,920 B, SHA-256
`f72109cb0dbfe790d51424ed7fe3e6571f47c29ecdc108a798838dfe1fa81bf4`
(independent offline re-review Q1-15 PASS: `docs/architecture/q1-review-r5.md`).

**Recorded gate state:** **GATE-Q1-OWNER PASS (owner-reported)** for app
launch, real USB HID connection and read-only parameter display on Gentoo.

Scope/limitations of this record:
- Owner-reported evidence, not independently instrumented by Hermes; no
  Hermes hardware/USB/HID access was performed.
- The owner's message confirms launch, real-device connection and reading
  parameters without writing, but did not enumerate every line of
  `docs/q1-gentoo-acceptance.md` §3 (e.g. every preset/import/export leg,
  Auto EQ, demo measurement, unplug/replug, FUSE/GPU/Wayland paths). Those
  are NOT separately confirmed — not failed, and not claimed PASS here.
- **H1:** real connection/firmware and read-only interrogation are
  owner-indicated; the formal full **15-block H1 export comparison**
  (group 0x03 blocks 0–4 + group 0x04 blocks 0–9, slot 0) has **not**
  been recorded/captured as an artifact here — still `PENDING_OWNER (0/15)`
  unless/until the owner runs and records the H1 export guide.
- **H2: NOT_REQUESTED.** No write path was used or authorized; the owner
  explicitly confirms no write ("chưa ghi"). Rust continues to refuse
  every physical-commit command with `E_H2_NOT_REQUESTED`.
- This record does not authorize merge, public release, tag, signing or
  new license decisions; those remain separate owner decisions.
