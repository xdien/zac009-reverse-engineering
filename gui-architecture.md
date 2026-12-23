# ZAC-009 GUI Architecture (Phase 2 — design only, no full GUI implementation)

**Trạng thái:** kiến trúc/API contract/state management; **chưa cài GUI hoàn
chỉnh**, không chạm thiết bị thật. Mục tiêu là tách hoàn toàn UI khỏi transport
để có thể chạy toàn bộ UI với `MockTransport`/`MockDsp` offline, và sau này cắm
`HidrawTransport` (bọc client đã được operator mở) mà không đổi UI.

Nguyên tắc xuyên suốt:
- UI **không bao giờ** gọi transport trực tiếp; mọi đọc/ghi đi qua service layer
  + `SafetyLayer`.
- Mặc định **read-only**; nút ghi bị disable cho tới khi Experimental Mode được
  mở tường minh + risk acknowledgement cho field unverified.
- **Confidence badge** hiển thị trên mọi field (`verified-static`,
  `unverified-peer`, `unverified-data`, `experimental`, `simulated`).
- **Không** hiển thị kết quả mock như dữ liệu thiết bị thật; mock luôn có banner
  "SIMULATION — not DSP evidence".
- Optimistic/preview chỉ là local; state "verified" chỉ sau ACK + readback +
  binary diff.

---

## 1. Phạm vi UI (feature scope)

| Feature | Nguồn dữ liệu / SDK | Ghi chú |
|---|---|---|
| 10 output channels (H1..H10) | Bank04 block 0..9 (`RoutingMatrix`, `PEQBlock`, `OutputControl`, `CrossoverControl`) | block index = output index |
| Routing matrix 8×10 | `routing.py` r33 (10 block × 8 lane) | lane L/R parity chỉ là hypothesis; badge unverified-data |
| Interactive EQ response graph | 31 band × block (`peq.py`) | graph là **dự đoán** từ params, không phải đo DSP |
| 31-band PEQ | `peq.py` freq/gain/Q raw | confidence từng field; Q scale unverified |
| HPF/LPF visualization | `crossover.py` r32 freq/type/slope | type/slope enum label unverified-peer |
| Output enable / polarity / EQ / gain / time | `output.py` r31 enable/polarity/level/time/eq_on/eq_preset | **polarity = byte1** (`0=Pol+`, `1=Pol-`); **byte6 = EQ on/off**, không phải polarity; byte7 = EQ preset index candidate; ZAC vẫn unverified-peer |
| Time alignment ms/cm | `time_alignment.py` | ms/cm hypothesis 343 m/s @20 °C; badge rõ |
| Preset management | `preset.py` backup/export/import/diff/rollback | không ghi trực tiếp; qua SafetyLayer |
| USB connection status | transport/session state | mock vs live, version verification |
| Protocol inspector | `MockDsp.log`/`log_jsonl`; live transport tap | read-only event stream |
| Experimental Mode | service gate + risk ack | tường minh, không ẩn trong settings sâu |

Không đưa Bank03 vào audio control. Có thể có màn "Diagnostic (unverified)" gọi
`diagnostic_read_bank03_raw`, badge đỏ/vàng `unverified-data`, không có nút ghi.

---

## 2. Layers

```
┌─────────────────────────────────────────────────────────────────────┐
│ UI / adapter (framework-agnostic: Qt/QML, TUI, web)                  │
│  Views, confidence badges, graph, inspector, modal risk ack         │
│  chỉ gọi AppService / StateStore; không biết transport              │
└───────────────▲───────────────────────────────────────┬─────────────┘
                │ events/state (read-only snapshots)     │ commands/queries
┌───────────────┴───────────────────────────────────────▼─────────────┐
│ Application services (services.py / api contract)                   │
│  QueryService: getSnapshot, getOutput, getRouting, getCrossover...  │
│  CommandService: setField, writeRecord, applyPreview, rollback,     │
│                  unlockExperimental, acknowledgeRisk, reconnect     │
│  wraps SafetyLayer; validates domain meta; emits events              │
└───────────────▲───────────────────────────────────────┬─────────────┘
                │ state updates                         │ enqueue
┌───────────────┴───────────────────────────────────────▼─────────────┐
│ Repository / State store (state.py)                                 │
│  DeviceSnapshot (verified), PreviewState (local candidate),         │
│  SessionState (connection/experimental/fault/recovery),             │
│  WriteJournal (backup SHA, diff, ack, rollback status),             │
│  Confidence/uncertainty metadata, event emitter                      │
└───────────────▲───────────────────────────────────────┬─────────────┘
                │ reads                                 │ serialized worker
┌───────────────┴───────────────────────────────────────▼─────────────┐
│ Session/Safety layer                                                │
│  SafetyLayer(transport, experimental, risk_acknowledged)            │
│  gate → backup → baseline verify → write → ACK → readback → diff    │
│  → rollback / RECOVERY_REQUIRED                                     │
└───────────────▲───────────────────────────────────────┬─────────────┘
                │                                       │
┌───────────────┴───────────────────────────────────────▼─────────────┐
│ Transport interface (transport.py)                                  │
│  HidrawTransport(adapter wrapping existing zac009 client)           │
│  MockTransport(device=MockDsp)   ← mặc định dev/test                │
└─────────────────────────────────────────────────────────────────────┘
```

Quy tắc dependency: UI → services → state/safety → transport. Domain modules
(`metadata/peq/output/routing/crossover/time_alignment/globals/preset`) là pure,
không phụ thuộc UI/transport.

---

## 3. Domain model mapping

Mỗi field đưa lên UI là một `FieldViewModel` dựng từ `ParamMeta` + `ParamValue`:

```json
{
  "field_id": "eq.gain",
  "path": {"block": 7, "band": 18, "field": "gain"},
  "raw": 600,
  "physical": 0.0,
  "display": "0.0 dB",
  "unit": "dB",
  "confidence": "unverified-peer",
  "hypothesis": "DCP680 gain raw*0.1-60.0; not live-verified for ZAC",
  "evidence": ["parameter-map.json ..."],
  "writable": false,
  "write_reason_disabled": "unverified + experimental mode off",
  "experimental_required": true,
  "risk_ack_required": true
}
```

`writable` được service tính từ `meta` + `SessionState.experimental` +
`riskAck` + transport connected + không faulted/recovery. UI **không** tự suy ra
quyền ghi.

Graph EQ response: dựng từ danh sách band (freq/gain/Q) + crossover; hiển thị
nhãn "Predicted response from stored parameters (hypothesis), not measured DSP".
Không vẽ như đáp tuyến đo thực.

---

## 4. API contract (commands / queries / events)

Framework-agnostic, Python-style signatures (có thể map sang QML/JSON-RPC).
Tất cả trả về envelope:

```python
Result = {
  'ok': bool,
  'data': object | None,
  'error': {'code': str, 'message': str, 'recoverable': bool} | None,
  'warnings': [str],
}
```

### 4.1 Queries (không ghi thiết bị; luôn cho phép khi connected)

| Query | Trả về |
|---|---|
| `get_session_state() -> SessionState` | mode (mock/live), transport, version, verified, connected, experimental, riskAck, faulted, recoveryRequired, lastError |
| `get_snapshot(refresh=False)` | 10 block decoded (Bank04), globals G0/G1/G2 decoded, metadata/confidence; `refresh=True` đọc lại device (read-only) |
| `get_output(block)` | `OutputState` r31 (enable/polarity/level/time/eq_on/eq_preset) + level display/panel/gain candidate; labels `Pol+/Pol-`, `EQ On/Off`, preset index; confidence badges |
| `get_eq(block)` | 31 `PEQBand` (raw/physical/display/confidence) |
| `get_routing_matrix()` | `RoutingMatrix` 8×10 lanes + parity hypothesis note |
| `get_crossover(block)` | r32 HPF/LPF freq/type/slope + enum candidates |
| `get_time_alignment(block)` | raw + ms + cm hypothesis |
| `get_preset_diff(old_snapshot, new_snapshot)` | `preset.diff_banks` block/record/offset/bytes |
| `get_protocol_log(limit=200, filter=None)` | list log entries / JSONL stream (inspector) |
| `get_backup_list()` | metadata backups (path/SHA/time/mode); raw bytes không gửi lên UI trừ khi export |

### 4.2 Commands (đi qua SafetyLayer; serialized)

| Command | Gate / hành vi |
|---|---|
| `connect(config)` | tạo transport: `{'kind':'mock','preset':...}` hoặc `{'kind':'hidraw','client':...}`; mở session, verify version, đọc snapshot; **không auto-write** |
| `disconnect()` | đóng session; clear preview; giữ state read-only |
| `reconnect()` | tạo session mới; bắt buộc verify version + read/compare snapshot; nếu trước đó faulted/recovery → giữ recovery state tới khi verify |
| `unlock_experimental()` | **tường minh**; trả về cảnh báo; cần confirm UI; set service experimental=True (chỉ khi user chủ động) |
| `lock_experimental()` | tắt ngay; clear preview; disable write |
| `acknowledge_risk(field_ids, token)` | ghi nhận risk ack cho lần ghi/unverified; có expiry/one-shot theo write |
| `preview(field_id, path, raw_value)` | local encode bằng `patch_record`; **không ghi thiết bị**; lưu PreviewState; kiểm range/confidence |
| `clear_preview()` | bỏ preview |
| `commit_preview()` | yêu cầu experimental + riskAck; chuyển preview thành 1 write record (hoặc nhiều write có backup chung) qua SafetyLayer |
| `write_field(block, record, payload, *, expected_old_record)` | low-level có kiểm soát: backup → baseline verify → write → readback/diff; trả `WriteResult` |
| `rollback(backup_ref)` | SafetyLayer.rollback; verify diff zero; cập nhật state |
| `save_backup(path/source)` | preset backup raw+manifest |
| `export_preset(path)` / `import_preset(path)` | pure preset validation 2960 B; không tự ghi device |
| `recover_from_fault(backup_ref)` | chỉ chạy recovery plan: reset session → verify version → read/diff → rollback nếu đúng dự kiến |
| `diagnostic_read_bank03(block)` | read-only diagnostic; trả metadata `audio_control=False`; UI không show như audio field |

`commit_preview`/`write_field` bắt buộc trả cả `verified`/`persisted_verified`
và `diff`; UI không tự tuyên bố thành công chỉ vì command không lỗi.

### 4.3 Events (StateStore → UI)

```
session.changed(SessionState)
snapshot.changed(DeviceSnapshot)          # sau readback verified
preview.changed(PreviewState)
write.started(WriteContext)               # backup sha, target
write.acknowledged(ack)
write.readback_verified(WriteResult)      # state chuyển verified
write.failed(error, faulted, recoveryRequired)
rollback.started/completed/failed
recovery.required(RecoveryPlan)
protocol.entry(direction, frame, note)    # inspector
confidence.updated(path, meta)
connection.status(...)
```

Events immutable snapshots; UI subscribe/unsubscribe. Inspector đọc event
`protocol.entry` (mock lấy từ `MockDsp.log`; live transport tap phải read-only,
không log secret/không sửa frame).

---

## 5. Session / async / threading model

- **Single session worker**: mọi lệnh I/O (query refresh, write, rollback,
  recovery) đưa vào một hàng đợi tuần tự; một worker thread duy nhất chạm
  transport. Tránh concurrent frame/echo trong protocol (client đã có lock).
- UI thread chỉ đọc state snapshot/emit; không block. Command trả handle/future
  hoặc event kết thúc (`write.readback_verified` / `write.failed`).
- Query cache: UI đọc từ `DeviceSnapshot`; `refresh=True` mới enqueue read mới.
- Một write đang chạy → disable write controls; cho phép cancel **trước khi**
  yêu cầu được gửi; sau khi đã gửi không cancel mù, chỉ chờ result/Timeout của
  transport rồi xử lý fault.
- **Không auto-retry** cho write/timeout; không background retry. Read lỗi →
  session `faulted`/`disconnected`; yêu cầu reconnect + re-read.
- Timeout/deadline theo transport (`zac009` mặc định 1 s/giao dịch, 0.05–10 s).

---

## 6. State management — optimistic vs verified vs uncertain

State cho mỗi field/record có thể ở:

```
device_verified  → đọc từ readback đã verify
device_uncertain → write đã gửi nhưng chưa readback/ACK lỗi (faulted)
preview_local    → user đang sửa, chưa gửi; hiển thị khác màu (dashed/italic)
stale            → snapshot cũ; cần refresh
unavailable      → chưa kết nối / lỗi đọc
```

Quy tắc:
- **Không optimistic mutate** `DeviceSnapshot` khi gửi write. Chỉ khi
  `write.readback_verified` mới cập nhật snapshot verified; trong lúc chờ hiển
  thị trạng thái "writing (pending)".
- Nếu ACK OK nhưng readback mismatch → state `uncertain/rollback`; không hiển thị
  giá trị mới như thành công. Hiển thị diff thực tế và kết quả rollback.
- EEPROM async: badge riêng "RAM verified; EEPROM persistence not verified"
  (`persisted_verified=False`); không hiển thị "saved" tuyệt đối.
- Preview local được phép hiển thị trên graph (badge "preview") nhưng commit
  phải qua gate; nếu user đổi output/block, preview giữ theo path và có thể
  discard.
- State transitions:

```
DISCONNECTED → CONNECTING → VERIFYING_VERSION → READY_READ_ONLY
READY_READ_ONLY --unlock_experimental--> READY_EXPERIMENTAL
READY_* --write_started--> WRITING → VERIFYING
VERIFYING --ok--> READY_* (snapshot updated)
VERIFYING --unexpected_diff+rollback_ok--> READY_* + event warn
VERIFYING --rollback_fail--> RECOVERY_REQUIRED
ANY --transport_error/timeout--> FAULTED (no retry)
FAULTED --reconnect+verify--> READY_*  (hoặc RECOVERY_REQUIRED nếu diff lạ)
```

`RECOVERY_REQUIRED` khóa mọi write; UI chỉ cho phép
`recover_from_fault`/read/export/rollback theo plan.

---

## 7. Error / uncertainty UX

| Tình huống | Error code | UI |
|---|---|---|
| Field unverified, chưa unlock | `EXPERIMENTAL_LOCKED` | badge "Read-only"; tooltip confidence + hypothesis |
| Thiếu risk ack | `RISK_ACK_REQUIRED` | modal checklist + checkbox; one-shot token |
| Range/validation fail | `VALIDATION_ERROR` | inline highlight; không gửi |
| Group 3/Bank03 | `BANK03_NOT_AUDIO_CONTROL` | không hiển thị write; diagnostic riêng |
| Baseline mismatch | `BASELINE_MISMATCH` | modal "live state changed; refresh snapshot"; không gửi |
| ACK/echo/checksum fail | `PROTOCOL_ERROR` | banner lỗi; session `FAULTED`; nút reconnect |
| Timeout/disconnect | `TRANSPORT_TIMEOUT` / `TRANSPORT_DISCONNECTED` | banner; disable writes; không retry tự động |
| Unexpected diff | `UNEXPECTED_DIFF` | hiển thị diff bảng offset cũ/mới; trạng thái rolled-back hay recovery |
| Rollback fail | `RECOVERY_REQUIRED` | màn recovery plan; khóa write; hướng dẫn reset/read/diff |
| Mock transport | `SIMULATION_MODE` | banner đỏ/vàng cố định "SIMULATION — not real device / not DSP evidence" |

Confidence badge component (framework-agnostic): input `meta.confidence`,
`layout_confidence`, `hypothesis`, `evidence`; render màu + tooltip; không cho
phép UI tự nâng badge khi user edit.

---

## 8. Backup / rollback UX

1. Trước khi commit bất kỳ write nào, service hiển thị "Backup snapshot" (SHA,
   mode, time) và yêu cầu user xác nhận; `SafetyLayer` tự backup nếu chưa có.
2. Diff preview: bảng `block / record / offset / old→new / byte diff`; highlight
   byte nằm ngoài record dự kiến (không cho commit nếu khác dự kiến trừ khi user
   chọn lại target? — policy: chỉ target một record; multi-record dùng plan rõ).
3. Commit → progress (backup → baseline verify → write → ACK → readback → diff).
4. Nếu unexpected diff → hiển thị kết quả rollback; nếu rollback fail →
   `RecoveryRequired` screen.
5. Rollback thủ công: chọn backup, xem diff hiện tại, confirm; service gọi
   `SafetyLayer.rollback`; hiển thị `writes` + `diff_zero` + nhắc persistence.
6. Export/import preset: validate 2960 B, show SHA; import chỉ tạo preview/local
   file, không tự ghi device.
7. Không bao giờ che giấu EEPROM async: mọi màn thành công ghi chú
   "RAM verified; EEPROM flush pending/unverified".

---

## 9. Protocol inspector

- Nguồn: `MockDsp.log` (mock), hoặc tap read-only ở transport wrapper (live,
  khi được bật rõ ràng) — hiển thị seq/time/direction/hex/decoded frame fields/
  note/fault.
- Chức năng: filter theo direction/frame kind/group/block/record, pause (UI
  buffer, không dừng device), export JSONL (dùng `log_jsonl` cho mock).
- Không cho phép sửa/replay frame từ inspector; replay chỉ trong test offline
  với MockDsp.
- Badge "SIMULATION" nếu nguồn là mock.

---

## 10. Connection / mock injection / reconnect

- `connect({'kind':'mock', 'preset_path': ..., 'faults': ...})` tạo `MockDsp` +
  `MockTransport` (in-memory). GUI dev/test mặc định dùng mock; không có nhánh
  nào tự mở `/dev/hidraw`.
- `connect({'kind':'hidraw', 'client': existing_client})` nhận client đã được
  operator tạo sẵn (`HidrawTransport` không tự mở thiết bị). Việc mở live là
  quyết định riêng ngoài phạm vi Phase 2.
- Status: `disconnected / connecting / verifying_version / ready_read_only /
  ready_experimental / faulted / recovery_required` + version string + mock flag.
- Reconnect: tạo session mới, bắt buộc `read_version` = `MLPH-EV1.03`, đọc lại
  snapshot; nếu trước đó faulted: so snapshot hiện tại với backup gần nhất; nếu
  diff lạ → `RECOVERY_REQUIRED`; nếu ổn → ready read-only (experimental phải
  unlock lại, risk ack không tự carry qua session mới).
- Mất kết nối giữa write: UI hiển thị outcome unknown → recovery plan; không
  reconnect-and-retry mù.

---

## 11. Testing strategy cho GUI layer (chưa code GUI đầy đủ)

- Service/state tests offline với `MockTransport`/`MockDsp`, không GUI toolkit.
- Golden scenarios: read snapshot; unlock experimental; preview→commit→verified;
  baseline mismatch; unexpected diff→rollback; timeout→faulted→reconnect→recovery;
  mock banner; Bank03 diagnostic no write; confidence badge mapping.
- UI adapter tests (nếu thêm Qt/QML sau) chỉ mock service; không gọi transport.
- Mọi screenshot/demo dùng mock phải ghi "SIMULATION".

---

## 12. Ghi chú giới hạn

- Không có implementation GUI hoàn chỉnh trong Phase 2 (đúng yêu cầu); tài liệu
  này là contract cho phase sau.
- Không có bất kỳ kết nối thiết bị thật nào; HidrawTransport chỉ là wrapper.
- Các nhãn ngữ nghĩa (dB, %, ms, Q, polarity, L/R, EQ on/off, preset) vẫn mang
  confidence badge; GUI không được trình bày như đã xác minh.

### 12.1 Task-5 integration modifiers (DCP680 static vs ZAC)

- **r31 labels:** polarity byte1 hiển thị `Pol+` (raw 0) / `Pol-` (raw 1) với
  badge `unverified-peer` (DCP680 static `0x4b4620` candidate). Byte6 hiển thị
  `EQ Off`/`EQ On` (không bao giờ gắn nhãn polarity). Byte7 hiển thị preset
  index (ZAC observed 6) badge `unverified-peer`.
- **r31 mismatch warning:** ZAC mode04 tail `byte6=0, byte7=6` khác DCP defaults
  `byte6=1, byte7=0` ⇒ UI hiển thị cảnh báo "DCP schema-similar candidate only;
  ZAC semantics unverified-peer" cạnh nhóm r31, không disable read nhưng luôn
  badge.
- **Time alignment:** hiển thị ms theo DCP formatter (99→9.9, 100→10.0,
  101→11.0, 420→330.0 ms) + ghi chú UI clamp candidate `[0, 960]` (max 870.0 ms);
  không có parser ms→raw nên input ms chỉ là preview candidate (không auto
  convert thành write nếu chưa qua Experimental + risk ack).
- **Crossover labels:** type `Link_Ril/Bessel/Butter_W`; HPF slope
  `6dB/Oct`/`12dB/Oct`; LPF slope **không hiển thị nhãn dB/oct** cố định vì mode
  `obj+0x840` không có trong record — hiển thị raw + "LPF mode unknown" badge.
  DCP sanitize (`dcp_sanitize_candidate`) chỉ là nút/preview tường minh, không
  tự động áp khi sửa field.
- **r34/r35:** vẫn read-only/diagnostic `unverified-data`; nếu hiển thị DCP
  candidate labels (Threshold/Ratio/At.Time/Re.Time, Level/At.Time) phải gắn
  nhãn "DCP candidate only — ZAC values mismatch" và không cho map ZAC values
  sang các nhãn này.
