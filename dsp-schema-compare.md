# ZAC-009 (MLPH-EV1.03) — Đối chiếu schema record với CHS DCP680 (`DCP680.exe`)

Chỉ đọc file local. Nguồn:
`/home/xdien/zac-chs-re-ghidra/DCP680.exe` (39.510.065 byte, PE32, image base `0x400000`),
`out/full_disasm.txt`, `out/group1..16.txt`, `out/callers*.txt`; đối chiếu
`input/flash_64k.bin` (`97a5085c…b2386`), template `0x0800C58E` (Bank04),
`0x0800D23E`/`0x0800D11E` (Bank03), `paramap_dump.out`.

Quy ước: **verified (static)** / **unverified (data-based)** / **unverified (peer)**.

---

## 1. TL;DR

1. DCP680 (CHS, cùng họ sản phẩm) chứa **cùng khuôn record 8 byte** và **cùng stride
   block** với ZAC-009:
   * bank `0x81D328`: **6 block × `0x120` (288 B)** — trùng kích thước ZAC Bank03 (5×288).
   * bank `0x81D9E8`: **8 block × `0x128` (296 B)** — trùng kích thước ZAC Bank04 (10×296).
   * 2 bank nhỏ khác: `0x81D2B8` (1 block × `0x70`), `0x81D220` (8 record ×8 = `0x40`).
2. **Trường EQ 8 byte giống hệt**: `[u16 freq][u16 gain][u16 Q][u8 pad][u8 pad]`, mặc định
   gain `600` (`0x258`) — ZAC cũng `600`. Khác: DCP mặc định freq=1000, Q=0; ZAC freq
   theo dãy ISO, Q=52. **verified (static)**.
3. **Record r32 (HPF/LPF) giống hệt về layout và default**:
   `[u16 HPF_freq][u8 oct][u8 type][u16 LPF_freq][u8 oct][u8 type]`,
   default `20/0/1` + `20000/0/1` ở cả DCP (`0x81D428`, `0x4D5A6F…`) và ZAC template
   (`14 00 00 01 20 4E 00 01`). **verified (static)**.
4. **Cùng quy ước group gửi thiết bị**: DCP `FUN_0043FC80` (thunk `0x404A70`) dùng
   `param_1` = A1 group: `3` → bank 288B, `4` → bank 296B (`0x81D328 + ch*0x120`,
   `0x81D9E8 + ch*0x128`). ZAC dùng đúng `080098EC` group 3 = Bank03 (288B) và
   group 4 = Bank04 (296B). ⇒ **chung nguồn gốc protocol**. **verified (static)**.
5. DCP680 có UI các tham số **Mute, IN R, IN L, Gain, Delay, POL, LPF/HPF (Oct/Freq/Type),
   EQ1..EQ31** và chuỗi đơn vị delay `%0.0fCM`, `%0.1fms`, `%0.3fMS`, `%dms`; hộp thoại
   `Level_Delay_Dlg.cpp` có các hằng mặc định **420, 56, 100, 300, 600**.
   Đây là **bằng chứng gián tiếp (data-based)** cho việc `420/56` trong ZAC r34/r35 có
   thể thuộc nhóm tham số delay — nhưng **không chứng minh** vị trí/đơn vị.
6. Không tìm thấy bảng map "offset → tên tham số" tường minh trong DCP680; mã ghi
   r31..r35 lấy giá trị từ object dialog (`0x1E60…0x1E8C`), nên không thể gán chắc
   r34/r35 của ZAC cho Delay/Phase/Compressor. **unverified (peer)**.

---

## 2. DCP680 — các mảng tham số (verified static)

Từ `full_disasm.txt` (`0x43EED0` khởi tạo, `0x43EF0D/0x43EFE4/0x43F055/0x43F0F1/0x43F16C/0x43F2A3/0x43F34B`
và các vòng lặp):

| Mảng | Địa chỉ | Kích thước | Block | Nội dung init |
|---|---|---:|---:|---|
| bank A (giống Bank03) | `0x81D328` | `0x120` × 6 | 6 | 31× EQ (8B: freq=1000, gain=600, Q=0, 0, 0); tail tại `+0xF8` (`0x81D420=0`, `0x81D422=1`), `+0x108` (`0x81D431=0`), `+0x110..+0x117` (`0x81D432/434/436=0`, `0x81D43C..3F=0`) |
| bank B (giống Bank04) | `0x81D9E8` | `0x128` × 8 | 8 | 9× EQ (9 band, cùng khuôn 8B: 1000/600/0), tail `+0xFE` (`0x81DAE6=1`?), `+0x108` (`0x81DAF0=0`), `+0x110` (`0x81DAF8=0`, `0x81DAFC=0`, `0x81DAFE=0`), `+0x11E/11F` (`0x81DB06/07`), `+0x120/121` (`0x81DB08/09`) |
| bank C | `0x81D2B8` | `0x70` | 1 | 9× EQ (1000/600/0) + tail |
| bank D | `0x81D220` | `0x40` (8×8) | 8 rec | 8 record 8B (không rõ nghĩa) |

Gửi/nhận qua `FUN_0043FC80` (0x43FC80; thunk `0x404A70`): tham số `param_1` chọn bank:

| `param_1` | Bank | Frame dựng (A1) | Ghi chú |
|---:|---|---|---|
| 1 | `0x81D2B8` (`0x70`) | `51 01 01 <grp=1> <ch> <rec>` | |
| 2 | `0x81D220` (`0x40`) | `51 01 02 …` | |
| 3 | `0x81D328` (`0x120`×6) | `51 01 03 <ch> <rec> 08 …` | **group 3 = 288B bank** |
| 4 | `0x81D9E8` (`0x128`×8) | `51 01 04 <ch> <rec> …` | **group 4 = 296B bank** |
| 5 | — | `A2 05 00` | |
| 6 | — | `A2 09 04` | |
| 7 | — | `A2 09 03` | ZAC cũng dùng `09 03` (trả status DSP) |

(`0x43FC80` switch: case 0..6; trong mỗi case copy 8 byte từ bank vào frame; `DAT_0081CE07=param_1`,
`0x81CE08=param_2`, `0x81CE09=param_3`.) **verified (static)**.

---

## 3. DCP680 — mã ghi record 288B (r31..r35)

Các hàm trong `out/full_disasm.txt` (PC Ghidra `0x4D5xxx`):

| Hàm | Ghi vào | Nguồn giá trị | Sau đó |
|---|---|---|---|
| `0x4D5740` | `0x81D420+ch*0x120` (r31): `+3`←`[obj+0x1E60]`, `+1`←`[obj+0x1E64]`, `+6:8`←`[obj+0x1E68]` (nếu `[obj+0x1E70]==0`), `+4:6`←`[obj+0x1E74]`, `+2`←`[obj+0x1E6C]` | object app | `0x404A70(3, ch, [obj+0x1E78])` |
| `0x4D58A0` | `0x81D430+ch*0x120` (r33 byte0) ← `[obj+0x1E7C]` | object | `0x404A70(3, ch, [obj+0x1E80])` |
| `0x4D5940` | `0x81D438+ch*0x120` (r34): `+0:2`←`u16 [obj+0x1E84]`, `+2`←`[obj+0x1E88]`, `+3`←`[obj+0x1E8C]`; `+4..7` giữ 0 | object | `0x404A70(3, ch, …)` |
| `0x4D5250` | 31 EQ band từ DB; `0x405466(memcpy, dest=0x81D440+ch*0x120, src=DB field, n=8)` → **r35 = blob 8B từ DB** | database preset | `0x402423(3, ch, 1, 1)`, `0x404A70` |

Default của object dialog (`0x4AF4xx`, "Level_Delay" data block) — đáng chú ý:

| Offset obj | Default | Ghi chú |
|---|---:|---|
| `0x1E60` | 0 | |
| `0x1E62` | **600** (`0x258`) | trùng gain 0.1 dB của EQ |
| `0x1E64` | 0 | |
| `0x1E68` | 0 | |
| `0x1E6A` | 1 | |
| `0x1E6C` | **31** (`0x1F`) | = chỉ số record r31 |
| `0x1E6E` | **420** (`0x1A4`) | trùng r35[0:2] của ZAC |
| `0x1E70` | **56** (`0x38`) | trùng 56 của ZAC r34/r35 |
| `0x1E72` | 100 (`0x64`) | |
| `0x1E74` | 100? **35** (`0x23`) | = chỉ số record r35 (=0x23) |
| `0x1E76` | 300 (`0x12C`) | |
| `0x1E78` | **56** (`0x38`) | |
| `0x1E7A` | 100 (`0x64`) | |
| `0x1E7C` | 1 | |
| `0x1E7E` | 34 (`0x22`) | = chỉ số record r34 |
| `0x1E7F` | 50 (`0x32`) | |
| `0x1E80` | 50 (`0x32`), `0x1E81`=50, `0x1E82`=0x28 | |
| `0x1E84` | 0x50 (80), `0x1E85`=0x32 (50), `0x1E86`=0x10 (16) | |
| `0x1E88` | 1 | |
| `0x1E8C` | 1 | |
| `0x1E90..0x1EAC` | 0 | |

Diễn giải **unverified (data-based)**:
* `0x1E6C=31`, `0x1E74=35`, `0x1E7E=34` rất giống **chỉ số record** mà ZAC cũng dùng
  (r31 level, r34/r35 delay/phase?) ⇒ họ CHS dùng cùng bố cục record index.
* `0x1E6E=420` và `0x1E70/0x1E78=56` nằm cùng dialog `Level_Delay` ⇒ 420/56 nhiều khả năng
  thuộc nhóm tham số **Delay** (DCP683/680 hiển thị delay theo cm/ms: `%0.0fCM`, `%0.1fms`, `%0.3fMS`, `%dms`).
* Nhưng DCP ghi r34 từ `0x1E84` (80/50/16) + `0x1E88`/`0x1E8C` (1/1), **không** phải 56/500;
  và r35 lấy blob 8B từ DB ⇒ không suy trực tiếp ZAC r34/r35 được.

### 3.1 Bảng cột in báo cáo của DCP680

Chuỗi trong exe (file offset `0x3BFE40..`, VA `0x7BFE40..`, tham chiếu tại `0x4453D0–0x4456B5`):
`EQ1..EQ31, HPF_Type, HPF_Freq, HPF_Oct, LPF_Type, LPF_Freq, LPF_Oct, POL, Delay, Gain,
IN L, IN R, Mute` (per-output) và `Report, Args, Release, Attach, Threshold, Name 1..6,
W_Rel, W_Att` (global). Tên file nguồn: `Level_Delay_Dlg.cpp`, `ThresholdDlg.cpp`,
`NameDlg.cpp`, `Noise_Rel.cpp`, `MuteStatic.cpp`, `MIdiConfig.cpp`, `frmDB.cpp`, …
⇒ họ CHS có cả **Delay, POL (polarity), Threshold, Attack/Release** (limiter/compressor),
nên các giả thuyết trong `r34-r35-hypotheses.md` là **có cơ sở từ họ sản phẩm**, nhưng
chưa map được vào byte của ZAC.

---

## 4. So sánh trực tiếp ZAC-009 ↔ DCP680

| Record / khái niệm | ZAC-009 (MLPH-EV1.03) | DCP680 (CHS) | Kết luận |
|---|---|---|---|
| Block 288B (stride `0x120`) | Bank03: 5 block; template `0x0800D23E` (b0)/`0x0800D11E` (b1..4) | `0x81D328`: 6 block | **cùng khuôn** (khác số block) verified |
| Block 296B (stride `0x128`) | Bank04: 10 block; template `0x0800C58E` | `0x81D9E8`: 8 block | **cùng khuôn** (khác số block) verified |
| EQ record 8B | `[u16 freq][u16 gain][u16 Q][u8 0][u8 0]`, gain mặc định 600, freq ISO, Q=52 | `[u16 freq][u16 gain][u16 Q][u8 0][u8 0]`, mặc định 1000/600/0 | **layout giống hệt**, default khác verified |
| r31 | 8B: `[0]=enable, [2:4]=level(600), [4:6]=0, [6]=0, [7]=6` | 8B ghi từ 5 field object (`+1,+2,+3,+4:6,+6:8`), byte0=0 | cùng container, **layout khác** verified |
| r32 | `[u16 HPF][u8 oct][u8 type][u16 LPF][u8 oct][u8 type]` = `20,0,1,20000,0,1` | same layout/default `20,0,0,20,0,1`? (init `0x81D428=20`, `0x81D42B=1`, `0x81D42C=20000`, `0x81D42F=1`) | **giống hệt** verified |
| r33 | 8 byte routing (0x00/0x64) | 8B; byte0 từ `0x1E7C` (=1), gửi group 3 | cùng kích thước; DCP chỉ thấy ghi byte0 |
| r34 | 8B `[u16 id][u16 56][u16 500][u8 1][u8 0]` | 8B: `u16 [0x1E84]` + byte `[0x1E88]` + byte `[0x1E8C]` | **khác layout**; DCP không thấy 56/500 |
| r35 | 8B `[420, 56, 500, 0, dd]` / form B / Bank03 `[800,56,500,0,0]` | 8B blob từ DB (copy 8B) | cùng kích thước; DCP có 420 & 56 trong dialog Level_Delay (**circumstantial**) |
| r36 | 8B tên (spaces) ở template Bank04/Bank03 | 296B bank có ghi `+0x120/+0x121` | khác vai trò |
| G0/G1/G2 (group 9) | group 9 rec 0/1/2 = G0/G1/G2 8B | `FUN_0043FC80` case 6 (`param_1=7`) → `A2 09 03`; group 9 không có trong switch | **ZAC mở rộng** group 9 verified |
| Group 3 = 288B | ZAC `080098EC` return ngay (no-op), nhưng handler Bank03/A1/A2 còn | DCP dùng group 3 để gửi/nhận `0x81D328` | ZAC kế thừa handler CHS nhưng **tắt** group 3 verified |
| Group 4 = 296B | ZAC hoạt động (Bank04) | DCP dùng group 4 cho `0x81D9E8` | giống verified |
| Panel UART1 A1/A2 | có (`55 55 55 DD` / `A1`/`A2`) | không thấy (DCP dùng USB HID `7F 7F 7F` / `68 68 68`?) | khác vai trò |

Ghi chú nhỏ: parse bytes r32 trong DCP init cần đối chiếu lại từng instruction
(`0x4D5A6F`, `0x4D5A8D`, `0x4D5AAA`, `0x4D5AD2`, `0x4D5AF0`, `0x4D5B0D`) — giá trị
`0x81D428=20`, `0x81D42B=1`, `0x81D42C=20000`, `0x81D42F=1` khớp layout ZAC; oct
(byte 2/6) DCP để 0, ZAC template để 0 (`14 00 00 01 20 4E 00 01`).

---

## 5. Điều suy ra cho ZAC (và điều KHÔNG suy ra được)

**Suy ra (verified static):**
* ZAC-009 và CHS DCP680 dùng chung **khuôn record 8 byte**, stride block 0x120/0x128,
  record index r31..r35 giống nhau; r32 (HPF/LPF) và record EQ giống hệt byte-layout.
* ZAC kế thừa **cùng bộ lệnh group 3/4** của DCP; group 3 bị vô hiệu ở serializer
  (xem `bank03-condition-g0.md`).
* Số `600`, `420`, `56` xuất hiện cùng ngữ cảnh ở cả hai (600 = gain mặc định; 420/56
  trong dialog Level_Delay của DCP).

**KHÔNG suy ra được:**
* Ngữ nghĩa byte cụ thể của r31/r33/r34/r35 ở ZAC (DCP layout khác cho r31/r34, r35 là
  blob DB, không có bảng map tên↔offset).
* r34/r35 có phải delay/phase/limiter hay không (xem `r34-r35-hypotheses.md` — kết
  luận: chưa chứng minh; giả thuyết delay chỉ được ủng hộ yếu bởi DCP).
* Đơn vị/scale của `56`, `500`, `420`, `800` (DCP có cm/ms, ZAC MCU không có hằng
  chuyển đổi nào).

---

## 6. Việc nên làm tiếp (offline vẫn được)

1. Trong DCP680, tìm hàm **đọc/parse** 288B bank từ thiết bị về UI (ngược với các hàm
  `0x4D5xxx` đã đọc) — có thể có bảng gán offset → control; từ đó suy r34/r35.
2. Xem `Level_Delay_Dlg.cpp` handlers (tham chiếu `0x1E60..0x1E8C`) để xác định chính
  xác field nào là Delay/POL/Gain — nếu map được thì đối chiếu công thức với ZAC.
3. Capture USART2 (khi có thiết bị) trong lúc đổi preset trên app CHS/DCP680 và ZAC để
  xác nhận group 3/4, block/record và giá trị 8 byte (dùng `usart2-decoder/`).

Script: `schemacmp_refs.py`, `paramap_dump.py`; dữ liệu dump `paramap_dump.out`.
