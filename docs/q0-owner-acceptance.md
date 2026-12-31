# Q0 owner acceptance record (GATE-Q0-OWNER)

Date: 2026-12-30 06:23 +07. Source: owner message on Discord:
> "Xác nhận đã chạy được app và kết nối thành công đến amply hiển thị đúng fw"

Owner-reported evidence on the Gentoo workstation:
- ZAC Studio Qt/QML AppImage ran on Gentoo.
- Real USB HID connection to the ZAC-009 amplifier succeeded in the app.
- The app displayed the correct firmware (`MLPH-EV1.03`).

**Recorded gate state:** **GATE-Q0-OWNER PASS (owner-reported)** for
app launch + real USB HID connection + firmware display on Gentoo.
Artifact: `ZAC-Studio-Qt-x86_64.AppImage`, 33,761,784 B, SHA-256
`83d25d657d916d6f195075727fe4cfa1deecf3c4f216edb2606338e3a7ebda5f`.

Scope/limitations of this record:
- This is owner-reported evidence, not independently instrumented by Hermes; no Hermes
  hardware/USB/HID access was performed.
- The owner's message confirms launch, successful real connection and correct firmware display;
  it did not enumerate every line of `docs/q0-gentoo-acceptance.md` §3 (e.g. all read-only block
  values, reconnect, explicit preset preservation). Record those as not separately confirmed, not
  as failed.
- **H1:** real device discovery/connection and firmware `MLPH-EV1.03` read-only identification are
  now **owner-confirmed**; the full H1 evidence export/checklist completion is not separately
  recorded here. **H2 remains NOT_REQUESTED**; no hardware write path exists or was tested.
- No Q1 work is authorized by this record; Q1 requires separate owner approval.
