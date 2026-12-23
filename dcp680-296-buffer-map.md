# DCP680 parameter buffer 296 byte — offset / encoding / range / enum

Nguồn: CHS `DCP680.exe` (PE32, image base 0x400000, debug build, MFC tĩnh, ANSI),
đọc tĩnh qua Ghidra (`-noanalysis` + script `DcpRefs.java`) và listing
`out/full_disasm.txt`. **Không chạy app, không chạm thiết bị.**

Ký hiệu confidence: `verified-static` (đọc từ code/data + đúng địa chỉ), `unverified-data`
(chỉ suy từ default trong data/constructor, chưa có runtime), `unverified-peer`
(theo tài liệu ngoài).

## 0. Khu vực nhớ

| Bank | Base | Stride | Số block | Kích thước | Ghi chú |
|---|---|---|---|---|---|
| Bank 288B | `0x81D328` | `0x120` (288) | 8 | 2304 | 31 EQ band + r31..r35 (không phải r36) |
| Bank 296B | `0x81D9E8` | `0x128` (296) | 8 | 2368 | 9 EQ band + r31..r36 (đối tượng chính của file này) |
| Bank nhỏ 1 | `0x81D2B8` | `0x70` ×8 | – | – | dùng trong `FUN_0043fc80` case group 1 |
| Bank nhỏ 2 | `0x81D220` | `0x40` | – | – | dùng trong `FUN_0043fc80` case group 2 |

`FUN_0043fc80` (thunk `0x404A70`) sinh khung `A1` gửi DSP:
- `param_1` = group: 1→bank `0x81D2B8`, 2→`0x81D328`, 3→`0x81D9E8`, 6→A2...
- `param_2` = kênh 0..7
- `param_3` = **record index**; code đọc 8 byte tại `bank + param_3*8 + ch*stride`
  → khung gửi chứa 8 byte của record đó. (verified-static, `FUN_0043fc80`).

Nghĩa là: record `rN` nằm tại `base + N*8`. Bảng dưới đây dùng offset trong block.

## 1. Cấu trúc block 296B (`0x81D9E8 + ch*0x128`)

| Offset | Record | Kích thước | Nội dung | Trạng thái |
|---|---|---|---|---|
| `0x000–0x047` | r00–r08 | 9 × 8 B | 9 band EQ | verified-static |
| `0x048–0x0F7` | r09–r30 | 176 B | **không tìm thấy writer trong code app**; vùng nhớ zero khi khởi tạo | unverified-data (xem §6) |
| `0x0F8–0x0FF` | r31 | 8 B | gain / mute / time / flags | verified-static |
| `0x100–0x107` | r32 | 8 B | HPF + LPF (freq, type, slope) | verified-static |
| `0x108–0x10F` | r33 | 8 B | không có writer (luôn 0 trong DCP680) | verified-static (absence) |
| `0x110–0x117` | r34 | 8 B | 4×u16 (chưa rõ nghĩa) | verified-static (layout) / unverified-data (nghĩa) |
| `0x118–0x11F` | r35 | 8 B | 3×u16 + 2 byte (chưa rõ nghĩa) | verified-static (layout) / unverified-data (nghĩa) |
| `0x120–0x127` | r36 | 8 B | tên (text control, tối đa 8 ký tự) | verified-static |

Không có record r09..r30 nào bị ghi bởi các hàm save (`FUN_004b38e0`, `0x4b3a70`,
`0x4b3ec0`, `0x4b3f60`, `0x4b4050`, `0x4b4100`, `0x4b4320`). Vùng này được zero bởi
`FUN_0043eed0` (vòng lặp 9 band + các byte tail) và bởi BSS lúc nạp ảnh.

## 2. Record r00–r08 — 9 band EQ (8 byte/band)

Chuẩn `8 B` xác nhận từ init `FUN_0043eed0` (vòng `local_c < 9`, stride 8) và writer
`FUN_004b4050` (`param_1` = band index, chép 2 dword từ class EQ).

| Off | Kiểu | Field | Default | Scaling / enum | Range/clamp | Evidence |
|---:|---|---|---:|---|---|---|
| +0 | u16 LE | `freq` | 1000 | Hz thô, không scale | chưa thấy clamp cho EQ band | init, writer `0x4b4050` |
| +2 | u16 LE | `gain` | 600 | 0.1 dB bước; hiển thị `raw*0.1 - 60.0` (`%0.1fdB`, default 0.0 dB) | chưa thấy clamp cho EQ band | init 600, formatter `FUN_00477ba0` (`0x7c2c78=0.1`, `0x7c66b0=60.0`) |
| +4 | u16 LE | `Q` | 0 (DCP) | raw (chưa xác định scale); ZAC template default 52 khác giá trị | chưa xác định | init 0, `FUN_00477cb0` hiển thị `%0.2fOct` cho field filter `+0x818` |
| +6 | u8 | reserved | 0 | – | – | init 0 |
| +7 | u8 | reserved | 0 | – | – | init 0 |

Ghi chú: `FUN_0043e5b0`/`FUN_0043e090` là helper text (không phải field EQ).
Thứ tự thực sự của band index do `byte[0x81CD62+i]` quyết định trong
`FUN_0043f8e0` (18 case); xem §5, mảng 8 byte này chưa dump.

## 3. Record r31 (`0x0F8`) — gain/mute/time/flags

Writer: `FUN_004b38e0(param_1,param_2=sendFlag)` ở `0x4b38e0`.
Nguồn: object field của kênh trong dialog object, channel `byte[+0x1eb0]`.

| Off (block) | Off trong r31 | Kiểu | Nguồn object | Default | Encoding / UI | Ghi chú |
|---:|---:|---|---|---:|---|---|
| `0x0F8` | +0 | u8 | `obj+0x1e61` | 1 | chưa rõ | có thể "enable/limiter on" — **unverified** |
| `0x0F9` | +1 | u8 | `obj+0x1e60` | 0 | chưa rõ | – |
| `0x0FA` | +2 | u16 LE | `obj+0x1e62` (nếu `FUN_004b16e0()==0`, ngược lại ghi 0) | 600 | **Gain**: `0.1 dB` bước, display = `raw*0.1 - 60.0` (600→0.0 dB); nếu `obj+0x1e64 != 0` formatter in `0.0dB` ⇒ **mute** | writer `0x4b38e0:24-30`; formatter `FUN_004b4510`; default constructor `0x4af390` |
| `0x0FC` | +4 | u16 LE | `obj+0x1e68` | 0 | **time**: `raw<100` → `raw*0.1 ms`; `raw>=100` → `raw-90.0 ms` (raw 100→10 ms); formatter `%0.1fms` | writer `0x4b38e0:18-19`, formatter `FUN_004b4830`, hằng `0x7be310=10.0`, `0x7c2c78=0.1` |
| `0x0FE` | +6 | u8 | `obj+0x1e6a` | 1 | chưa rõ | – |
| `0x0FF` | +7 | u8 | `obj+0x1e6b` | 0 | chưa rõ | – |

Mute flag `obj+0x1e64` (dword default 0) không được ghi trực tiếp vào r31; nó chỉ
điều khiển formatter gain (`0x4b4510`) và có thể điều khiển `FUN_004b16e0()` (chưa
decompile hết). Vì vậy quan hệ "mute → byte nào trong r31" là **unverified**.

## 4. Record r32 (`0x100`) — HPF/LPF

Writer: `FUN_004b3a70(param_1=sendFlag)` ở `0x4b3a70`.
Nguồn: 2 object filter (HPF = `FUN_004b2310()`, LPF = `FUN_004b23e0()`); getter:
- `FUN_004794b0` → `u16 [filter+0x7f8]` = **freq**
- `FUN_00478610` → `u8 [filter+0x820]` = **type** enum `0 Link_Ril, 1 Bessel, 2 Butter_W` (hoặc ngược 2/0 — xem dưới)
- `FUN_00478650` → `u8 [filter+0x824]` = **slope/order** enum: giá trị 7 bị clamp về 6.
  Formatter `FUN_00478080` map `0=6dB/Oct, 1=12dB/Oct` (khả năng class 1st-order);
  `FUN_00478180` map mode0 `0..6 = 12,18,24,30,36,42,48 dB/Oct`, mode1 `0=12,1=24 dB/Oct`.
  Chưa xác định formatter nào là của r32; **enum chính xác của r32+3 là unverified**, chỉ
  chắc chắn clamp `7→6`.

| Off (block) | Off trong r32 | Kiểu | Field | Default (sau clamp) | Enum/scale | Evidence |
|---:|---:|---|---|---:|---|---|
| `0x100` | +0 | u16 LE | HPF freq | ≥1000 | Hz thô | formatter/getter `0x4794b0`; clamp `0x43f8e0` set 1000 nếu <1000 |
| `0x102` | +2 | u8 | HPF type | chưa xác định (filter default) | `0=Linkwitz-Riley, 1=Bessel, 2=Butterworth` | `0x478610` + format `FUN_00477ee0` (chuỗi `Link_Ril`/`Bessel`/`Butter_W`) |
| `0x103` | +3 | u8 | HPF slope | chưa xác định | enum phụ thuộc filter mode: mode0 `0..6→12..48 dB/Oct`; mode1 `0=12,1=24 dB/Oct` (formatter `0x478180`); formatter `0x478080` cho 6/12 dB/Oct; 7→6 | `0x478650` + `FUN_00478180`/`FUN_00478080`; clamp `0x43f942` |
| `0x104` | +4 | u16 LE | LPF freq | 20000 nếu ≤ HPF freq (set bởi clamp) | Hz thô | getter `0x4794b0`; clamp `0x43f925` ghi `0x4E20` |
| `0x106` | +6 | u8 | LPF type | như HPF | như HPF | `0x478610` |
| `0x107` | +7 | u8 | LPF slope | như HPF | như HPF | `0x478650` |

**Quan trọng — sửa nhận định cũ "oct, type":** byte +2 là **filter type** (enum 3 giá
trị), byte +3 là **slope/order** (enum ≥2 mức, 7 invalid→6). Không phải "oct rồi type".
Bằng chứng: getter `0x478610` đọc `[obj+0x820]` được `FUN_00477ee0` format thành chuỗi
`Link_Ril/Bessel/Butter_W`; getter `0x478650` đọc `[obj+0x824]` được formatter
`FUN_00478080` (`6/12 dB/Oct`) hoặc `FUN_00478180` (mode0 `12..48 dB/Oct`, mode1
`12/24 dB/Oct`) format; và clamp `0x43f942` so `[0x81daeb]` (r32+3) với 7 → 6. Chưa
xác định chính xác formatter nào dùng cho r32 nên nhãn enum slope cụ thể là
**unverified**; giá trị 0..6 và clamp 7→6 là verified-static.

"Oct" trong UI (`FUN_00477cb0`, `%0.2fOct`) đọc `[filter+0x818]` — đây là field khác
(chưa thấy được chép vào r32; có thể là Q của EQ/HPF dùng chung object).

## 5. Record r33 (`0x108`)

Không có hàm nào ghi vào `0x81DAF0..0x81DAF7` (296B r33). Init `FUN_0043eed0` zero vùng
này. Trong DCP680 record r33 vì vậy luôn `00×8` với đường code đã phân tích.
Bên ZAC-009 record cùng vị trí (r33) là 8 byte routing `0x00/0x64` — **schema tương
đồng, ngữ nghĩa chưa chứng minh** (xem `dcp680-zac-r31-r35-compare.md`).

## 6. Record r34 (`0x110`)

Writer: `FUN_004b3ec0(param_1, param_2=sendFlag)`:
```
*(u32*)(0x81DAF8 + ch*0x128) = *(u32*)(obj+0x1e76);   // r34 +0..3
*(u32*)(0x81DAFC + ch*0x128) = *(u32*)(obj+0x1e7a);   // r34 +4..7
```
Object defaults (constructor `0x4AF390`, verified-static):
`obj+0x1e76 = 300 (0x12C)`, `0x1e78 = 56 (0x38)`, `0x1e7a = 100 (0x64)`,
`0x1e7c = 1` (byte; byte 0x1e7d = 0).

⇒ r34 default = `2C 01 38 00 64 00 01 00` = u16 LE `[300, 56, 100, 1]`.

| Byte | Kiểu | Default | Nghĩa | Confidence |
|---|---:|---:|---|---|
| +0..+1 | u16 | 300 | chưa xác định (có thể delay/phase) | unverified-data |
| +2..+3 | u16 | 56 | chưa xác định | unverified-data |
| +4..+5 | u16 | 100 | chưa xác định | unverified-data |
| +6..+7 | u16 | 1 | chưa xác định | unverified-data |

## 7. Record r35 (`0x118`)

Writer: `FUN_004b3f60(param_1, param_2=sendFlag)`:
```
*(u16*)(0x81DB00 + ch*0x128) = *(u16*)(obj+0x1e6e);  // 420
*(u16*)(0x81DB02 + ch*0x128) = *(u16*)(obj+0x1e70);  // 56
*(u16*)(0x81DB04 + ch*0x128) = *(u16*)(obj+0x1e72);  // 100
```
Byte +6,+7 (`0x81DB06/07`) không được writer ghi; init `FUN_0043eed0` zero.

⇒ r35 default = `A4 01 38 00 64 00 00 00` = u16 LE `[420, 56, 100, 0]`.

## 8. Record r36 (`0x120`) — tên

`FUN_0043e090`/`FUN_0043e5b0` đọc text từ control (độ dài ≤8, báo lỗi "Char len
error!" nếu quá) và chép vào `0x81DB08 + ch*0x128` (8 byte). Trong save-all
`FUN_004ada40` gọi `FUN_004b37b0` khi `FUN_004b1de0()` báo dirty để ghi r36.

- Kiểu: `char[8]`, **không guaranteed NUL** nếu đúng 8 ký tự.
- Encoding: ANSI (MFC ANSI build, text control), byte thô.
- Default: 8 byte zero.

## 9. Vòng clamp / khởi tạo (đã đọc disasm)

- `FUN_0043eed0` (vùng `0x43ee..`): init 9 EQ band của 296B (cho từng ch trong 8):
  `freq=1000`, `gain=600`, `Q=0`, `+6/+7=0`; zero `0x81dae6`, `0x81daf0..f7` (r33),
  `0x81daf8..fd` (r34 low), `0x81dafe` (r35+6), `0x81db06/07` (r35+6/7), `0x81db08/09`
  (r36 đầu).
- `FUN_0043f8e0` (clamp, chạy qua 8 kênh, chỉ số band gián tiếp qua `byte[0x81CD62+i]`):
  - HPF freq `[block+0x100]` `< 1000` → `1000`
  - nếu HPF freq > LPF freq `[block+0x104]` → LPF freq = `20000 (0x4E20)`
  - slope `[block+0x103]` `== 7` → `6` (48 dB/Oct)
- Giá trị clamp không chứng minh range cho gain/time/Q; chưa thấy clamp cho chúng trong
  đoạn đã đọc (`FUN_004b3a70` không clamp).

## 10. Đường lưu (verified-static)

Chuỗi gọi trong `FUN_004ada40` (save-all 8 kênh):
1. nếu dirty name → `FUN_004b37b0()` (r36 text)
2. nếu dirty r31 → `FUN_004b38e0(obj, ...)`
3. nếu dirty r32 → `FUN_004b3a70(obj)` (các tham số thứ 2/`send` khác nhau tùy wrapper)
4. nếu dirty r34 → `FUN_004b3ec0(obj,...)`
5. nếu dirty r35 → `FUN_004b3f60(obj,...)`
6. 9 band EQ: `FUN_004b4050(band, ...)` với band lấy từ dirty (`FUN_004b2540`)
7. gửi `FUN_0043fc80(4, ch, record)`; record hard-code:
   r31 = `0x1F` (31), r32 = `0x20` (32), r34 = `0x22` (34), r35 = `0x23` (35),
   EQ band = `param_2` (0..8).
8. cuối cùng `FUN_0043fc80(7, 0)` (group 7, không phải record normalize).

Class chứa các field này: assert string `KTV_OutData.cpp` (trong `FUN_004b2310` filter
getter, `0x4b2e29`). Object layout liên quan đã xác nhận ở constructor `0x4AF390`
(`local_14` offset 0x1e60..0x1e8c).

## 11. Trả lời trực tiếp câu hỏi "offset/encoding/scaling/range/enum"

- Offset trong buffer 296B **tính theo record ×8**; r31..r36 như §2–§8.
- Encoding: little-endian u8/u16/u32.
- Scaling đã chứng minh: gain `×0.1 dB - 60` (hiển thị); time `×0.1 ms` dưới 100,
  còn lại `-90 ms` (hiển thị `%0.1fms`); HPF/LPF freq thô Hz.
- Enum đã chứng minh: filter type `0..2` (`Linkwitz-Riley/Bessel/Butterworth`);
  slope có clamp `7→6` và ít nhất 2 dải formatter (`6/12 dB/Oct` hoặc `12..48 dB/Oct`
  tùy mode) — nhãn enum chính xác của r32 để **unverified**.
- Range/clamp đã chứng minh: HPF freq ≥1000, LPF ≤20000 nếu HPF>LPF, slope ≤6.
- Field chưa rõ nghĩa: r31 flags, r34, r35; range của gain/time/Q; vùng r09..r30.

---

## 12. Addendum sau Task5 (đính chính từ `dcp680-task5-report.md`)

Phần §3/§4/§6/§7/§9 phía trên được giữ nguyên làm lịch sử; các đính chính sau
thay thế chỗ mâu thuẫn. Nguồn: `dcp680-task5-report.md` (verified-static trên
DCP680, không live-verify ZAC).

### 12.1 r31 (`0x0F8`) — layout đầy đủ

| Off | r31 byte | Kiểu | Field | DCP semantics | Evidence |
|---|---:|---|---|---|---|
| `0x0F8` | +0 | u8 | enable | On/Off: 1=`On`, 0=`OFF` | getter `0x4b1760`, setter `0x4afa30`, formatter `0x4b4750`; UI `0xbf4+ch` handler `0x4c4aa0` |
| `0x0F9` | +1 | u8 | **polarity** | `0=Pol+`, `1=Pol-` | getter `0x4b17a0`, setter `0x4afa80`, formatter `0x4b4620`; UI `0xbfe+ch` handler `0x4c4e30` |
| `0x0FA` | +2..3 | u16 | gain | `raw*0.1 - 60.0 dB` (candidate) | previous formatter `0x4b4510` |
| `0x0FC` | +4..5 | u16 | time | `raw<100 → raw*0.1 ms`; `raw>=100 → (raw-100)+10.0 ms`; 99→9.9, 100→10.0, 101→11.0, 420→330.0; UI clamp `[0, 0x3c0]`=`[0,960]`; setter no clamp; no ms→raw parser | getter `0x4b1720`, setter `0x4af9d0`, formatter `0x4b4830`, UI `0x4f1cd0` |
| `0x0FE` | +6 | u8 | **eq_on** | EQ on/off (1=On, 0=OFF); propagates 31 EQ band objects | getter `0x4afbb0`, setter `0x4afaf0` |
| `0x0FF` | +7 | u8 | **eq_preset** | EQ preset index (0..; table `0x4afe70`); DCP default 0, writable; NOT a constant | getter `0x4b17e0`, setters `0x4afcc0`/`0x4afe20` |

Đính chính: **byte6 KHÔNG phải polarity**; **polarity là byte1**. ZAC mode04
`01 00 58 02 00 00 00 06` (byte6=0, byte7=6) khác DCP defaults
`01 00 58 02 00 00 01 00` (byte6=1, byte7=0) ⇒ chỉ schema-similar candidate cho
ZAC, ZAC vẫn unverified-peer.

### 12.2 r32 (`0x100`) — enum + sanitize

- Getter/setter: freq `0x4794b0`/path `0x479770`, type `0x478610` + setter
  `0x479fe0`, slope `0x478650` + setter `0x479b80` (setter store 32-bit,
  **không validate/clamp**).
- Type enum `FUN_00477ee0`: `0=Link_Ril` (Linkwitz-Riley), `1=Bessel`,
  `2=Butter_W` (Butterworth); khác → label rỗng.
- HPF slope `FUN_00478080`: `0=6dB/Oct`, `1=12dB/Oct`; khác rỗng.
- LPF slope `FUN_00478180` (mode field `obj+0x840`): mode0 `0..6 = 12/18/24/
  30/36/42/48 dB/Oct`, `7=OFF`; mode1 `0/1 = 12/24 dB/Oct`; khác rỗng.
  Field mode **không có trong record 8B** ⇒ không xác định nhãn LPF slope cho ZAC.
- Sanitize `FUN_0043f870` (chỉ active channels): `hpf_freq<1000 → 1000`;
  `if lpf_freq < hpf_freq` (**strict `<`**, không phải `<=`) → `lpf_freq=20000`;
  **chỉ HPF slope `7→6`**; **không clamp type**, **không clamp LPF slope 7
  (OFF hợp lệ)**, **không clamp LPF freq khi bằng HPF**.
- SDK thêm `dcp_sanitize_candidate()` (pure helper, không auto-apply) và nhãn
  `Link_Ril/Bessel/Butter_W`, `6dB/Oct`, `12dB/Oct`; LPF slope label `None`
  (mode unknown). ZAC labels vẫn unverified-peer.

### 12.3 r34/r35 (`0x110`/`0x118`) — dialog 108 mapping

- r34 8B = `[u16 Threshold/Level][u16 Ratio][u16 At.Time][u16 Re.Time]`; DCP
  defaults `[300,56,100,1]`; writer `0x4b41f0` (notify `0x22`); handlers
  `0x43b8c0` (threshold, clamp ≤ r35 Level, obj `+0x1e76`, setter `0x4b0370`),
  `0x43be40` (ratio, `+0x1e78`, `0x4b03f0`), `0x43c2e0` (`+0x1e7a`,
  `0x4b0460(ctrl-50)`), `0x43c790` (byte `+0x1e7c`, `0x4b04d0`). **Không có
  formatter/scale** cho r34; tên Threshold/Ratio/At.Time/Re.Time là **medium
  confidence** (suy từ row layout + ratio chỉ có ở cột 4 giá trị + clamp
  threshold≤Level).
- r35 8B = `[u16 Level][u16 At.Time][u16 Re.Time][u16 pad]`; DCP defaults
  `[420,56,100,0]`; writer `0x4b3f60`; handlers `0x43a500` (Level `+0x1e6e`,
  `0x4b0540`), `0x43a910` (`+0x1e70`, `0x4b05c0`), `0x43ac80` (`+0x1e72`,
  `0x4b0640(ctrl-50)`). Formatters: Level `0x4b4990` `raw*0.1 - 30.0 dBu`
  (420→12.0 dBu); At.Time `0x4b4a80` `raw<7 → (raw+3)*0.1 ms`, `raw≥7 →
  raw-6 ms` (56→50 ms); Re.Time `0x4b4bc0` raw 0..5 → `Atk*N`, >5 blank
  (default 100 blank) ⇒ **mâu thuẫn nhãn Re.Time, unresolved**.
- r34/r35 writers exist; **không tìm thấy reader 296-bank→object** (output-only
  likely); consumer UI chỉ dialog 108 (medium confidence cho "no other").
- Source control 2063 (`0x80f`) handler `0x43a420` **no-op**, không storage.
  NoiseGate 2059/2060 handler `0x43a450` → `FUN_004d3d60` → InData `+0x1e7c`
  → 288B bank block `+0x108` (`r33[0]`, block from `obj+0x1ea4`), chỉ phần tử
  0; chưa rõ có propagate ra block khác. Không thuộc ZAC Bank04.
- **ZAC mismatch:** r34 mode04 H8 `04 00 38 00 f4 01 01 00` = `[4,56,500,1,0]`
  vs DCP `[300,56,100,1]`; r35 `a4 01 38 00 f4 01 00 01` = `[420,56,500,0,1]`
  vs DCP `[420,56,100,0]`. Chỉ Level 420/56 khớp ⇒ **không map ZAC r34/r35 sang
  Threshold/Ratio/At.Time/Re.Time**; giữ `unverified-data`.
