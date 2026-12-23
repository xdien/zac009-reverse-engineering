# Đối chiếu DCP680 (CHS) ↔ ZAC-009 r31–r35

Hai phía: CHS `DCP680.exe` (phân tích tĩnh, `dcp680-296-buffer-map.md`) và firmware
ZAC-009 MLPH-EV1.03 (`parameter-map.json`, `r31..r35-analysis.md`). Mục tiêu: **phân
biệt "cùng schema/kích thước" với "cùng ngữ nghĩa đã chứng minh"**.

Quy ước:
- `schema match` = cùng kích thước record, cùng vị trí/schema field, **chưa** chứng
  minh nghĩa giống nhau.
- `semantic match` = có bằng chứng cả hai phía về cùng một đại lượng (hiếm).
- `unverified` = chỉ suy đoán.

## 0. Hai cặp bank tương ứng kích thước

| DCP680 bank | Size/stride/records | ZAC bank |
|---|---|---|
| `0x81D328` stride `0x120` (288B), 8 block, 36 record (31 EQ + r31..r35) | 288 B | Bank03 (`0x20000806`, stride `0x120`, 36 rec) |
| `0x81D9E8` stride `0x128` (296B), 8 block, **37 record** (9 EQ dùng + r09..r30 trống + r31..r36) | 296 B | Bank04 (`0x20000DA6`, stride `0x128`, 37 rec) |

⇒ DCP680 có đúng hai dạng bank 288/296 giống ZAC. **Đây là schema similarity, không
phải bằng chứng ngữ nghĩa.** Khác biệt quan trọng: DCP680 296B chỉ dùng **9 band EQ**
(r00–r08) và để trống r09–r30; ZAC Bank04 dùng đủ **31 band** EQ.

## 1. DCP680 296B ↔ ZAC Bank04 (r31..r36)

| Rec | DCP680 (verified-static, default từ constructor `0x4AF390`) | ZAC template (verified-static, `parameter-map.json`) | Kết luận |
|---|---|---|---|
| r31 | `01 00 58 02 00 00 01 00`<br>+0=1, +1=0, +2..3=u16 600 (Gain, display ×0.1−60 dB), +4..5=u16 0 (time), +6=1, +7=0 | `01 00 58 02 00 00 00 06`<br>enable=1, pad=0, level=600, pad=0, flag6=0, ver7=6 | **schema match mạnh** ở byte 0–5 (cùng `01 00 58 02 00 00`); khác byte 6–7. Nghĩa "level/gain" ở DCP chứng minh scaling `raw*0.1−60` (formatter `0x4b4510`); ZAC level là `value/10` (unverified-peer) ⇒ **chưa chứng minh semantic match**; có thể là cùng vùng dữ liệu nhưng ý nghĩa hiển thị khác. |
| r32 | layout `[u16 freq][u8 type][u8 slope][u16 freq][u8 type][u8 slope]`; HPF freq ≥1000 (clamp), LPF freq=20000 nếu ≤HPF; type enum 0/1/2 (Linkwitz-Riley/Bessel/Butterworth); slope 7→6 (formatter `0x478080`: 6/12dB/Oct; `0x478180`: mode0 0..6→12..48dB/Oct, mode1 0/1→12/24) | `14 00 00 01 20 4E 00 01` = HPF 20, byte2=0, byte3=1; LPF 20000, byte2=0, byte3=1; ZAC label cũ `oct/type` | **schema 8B tương đồng**; DCP chứng minh byte+2 = **filter type**, byte+3 = **slope/order**, không phải oct/type. Nếu ZAC cùng schema thì template là (type=0, slope=1=12dB/Oct) — **gợi ý mạnh nhưng chưa xác minh từ handler ZAC** (ZAC hiện ghi `unverified-peer`). |
| r33 | không có writer trong DCP680; luôn `00×8` | `64 00 00 00 00 00 00 00` (routing/level 100, ý nghĩa unverified) | cùng 8B; DCP không dùng → **schema tương đồng mức kích thước, nghĩa khác/không dùng**. |
| r34 | `2C 01 38 00 64 00 01 00` = u16 `[300, 56, 100, 1]` | `01 00 38 00 F4 01 01 00` = `[id=1.., 56, 500, 1]` | cùng layout 4×u16; **+2=56, +6=1 giống nhau**; +0 (300 vs id) và +4 (100 vs 500) khác. **schema match**; semantic **unverified** cả hai. |
| r35 | `A4 01 38 00 64 00 00 00` = u16 `[420, 56, 100, 0]` | `A4 01 38 00 F4 01 00 00` = `[420, 56, 500, 0]` | cùng layout 3×u16+2B; **+0=420, +2=56 trùng**; +4 100 vs 500; +6=0. **schema match rất mạnh**, nghĩa **unverified** cả hai (ZAC "delay/phase" chỉ là hypothesis). |
| r36 | `char[8]` tên (GetWindowText qua `FUN_0043e090`) | `20 20 20 20 20 20 20 00` (7 space + NUL) | **schema + semantic match** (cùng là chuỗi tên 8B) — DCP tên control; ZAC name string. |

### Bảng phân loại DCP 296B ↔ ZAC Bank04

| Rec | Schema match | Semantic match đã chứng minh? |
|---|---|---|
| r31 | có (byte 0–5) | **không** (gain scaling khác/lệch offset; tail khác) |
| r32 | có (8B 2 filter) | **không** (nhãn byte 2/3 ZAC chưa xác minh; DCP đã chứng minh type/slope) |
| r33 | kích thước | **không** (DCP trống) |
| r34 | có (4×u16) | **không** (chỉ trùng 56 và 1) |
| r35 | có (3×u16+2B) | **không** (trùng 420, 56; 100 vs 500) |
| r36 | có | **có** (tên 8B) |

## 2. DCP680 288B ↔ ZAC Bank03 (r31..r35)

DCP 288B dùng object class khác (channel index `+0x1ea4`, không phải `+0x1eb0`); default
object không chép ở đây (chưa xác minh default class này). Layout writer verified-static:

| Rec | DCP680 288B layout | ZAC Bank03 | Kết luận |
|---|---|---|---|
| r31 | `FUN_004d5740`: byte+1=obj+0x1e64, byte+2=obj+0x1e6c, byte+3=obj+0x1e60, u16+4=obj+0x1e74, u16+6= (dword(0x1e70)==0 ? u16(0x1e68) : 0), byte+0 init 0 | `[b0=0,b1=0,b2=1,b3=1, pad45=u16 0, level=u16 at +6]` (450/600) | cùng 8B nhưng **khác layout field**: DCP không đặt level tại +6; không schema match ngoài kích thước. |
| r32 | chưa cô lập writer 288B | `[20,0,0,20000,0,0]` | chưa kết luận |
| r33 | `FUN_004d58a0`: byte+0 = obj+0x1e7c (default 1) | `00×8` | khác |
| r34 | `FUN_004d5940`: u16+0 = obj+0x1e84 (default 80), byte+2 = obj+0x1e88 (1), byte+3 = obj+0x1e8c (1), +4..7=0 | u16 `[800, 56, 500]` + 2B | **khác layout** (ZAC 3×u16; DCP chỉ 1 u16 + 2B; 80 vs 800 gấp 10 lần — có thể scaling, unverified) |
| r35 | `FUN_004d5250`: 8-char string (text control) → `0x81D440` | `char[8]` 7 space + NUL | **schema + semantic match** (tên) |

## 3. Kết luận cho r31–r35

1. **Schema similarity đã xác lập (verified-static một/two phía)**:
   - Cặp 296B: DCP r31 (byte 0–5), r32 (8B HPF/LPF), r34 (4×u16), r35 (3×u16+2B),
     r36 (name) trùng khung/kích thước ZAC Bank04; đặc biệt template r31
     `01 00 58 02 00 00` và r35 `A4 01 38 00` trùng từng byte.
   - Cặp 288B: chỉ r35 name string trùng schema; r31/r34 khác layout field.
2. **Ngữ nghĩa đã chứng minh**: duy nhất **r36 / r35 name string 8B**. Ngoài ra DCP
   chứng minh được **ngữ nghĩa phía DCP** của r31+2 (Gain 0.1 dB, −60 offset) và r32
   (type enum 3 giá trị, slope enum 7 mức) — những điều này **chưa** được chứng minh cho
   ZAC. Vì vậy không được gán nhãn "ZAC r32 oct/type" hay "ZAC r31 level" như đã xác
   minh; nên ghi rõ là **unverified-peer/unverified-data** cho đến khi có handler ZAC
   hoặc capture A2 từ thiết bị.
3. **Giả thuyết cần kiểm chứng tiếp (không đưa vào kết luận cứng)**: ZAC r32 byte+2/3
   có thể là type/slope (giống DCP); ZAC r34/r35 các hằng 56/420 có thể cùng nguồn
   nghĩa với DCP (56,420); 500 ở ZAC vs 100 ở DCP có thể là scale ×5 hoặc khác field.
4. Điều chỉnh `r34-r35-hypotheses.md` (nếu dùng): coi các tương đồng 56/420/1 là
   **schema/value evidence**, không phải proof.

## 4. Điểm chưa xác minh

- Chưa có dữ liệu runtime từ thiết bị (không kết nối) để so giá trị ZAC thực tế.
- ZAC Bank04 r34/r35 semantics vẫn `unverified-data`; DCP r34/r35 semantics cũng vậy.
- Chưa chứng minh ZAC r32 byte+2/+3 = type/slope; chỉ có bằng chứng phía DCP.
- DCP 288B r32 writer chưa xác định; default object của class 288B chưa xác minh.

---

## 5. Addendum Task-5 — schema vs semantic (DCP680 ↔ ZAC-009)

Nguồn: `dcp680-task5-report.md` (static DCP680, offline). Không có live verify
ZAC; mọi kết luận ZAC vẫn `unverified-peer`/`unverified-data`.

### 5.1 r31 byte1/6/7 mismatch

- DCP680 layout (Task-5 verified-static): `[0]=enable, [1]=POL polarity
  (0=Pol+/1=Pol-, getter 0x4b17a0/setter 0x4afa80/formatter 0x4b4620),
  [2:4]=gain, [4:6]=time (0x4b4830), [6]=EQ on/off (0x4afbb0/0x4afaf0),
  [7]=EQ preset index (0x4b17e0/0x4afcc0/0x4afe20)]`.
- DCP defaults: `01 00 58 02 00 00 01 00` (byte6=1, byte7=0).
- ZAC mode02/04: `01 00 58 02 00 00 00 06` (byte1=0, byte6=0, byte7=6).
- Byte0-5 schema-similar; **tail byte6/7 mismatch** (0/6 vs 1/0) ⇒ DCP semantics
  (polarity byte1, EQ on/off byte6, preset index byte7) chỉ là **schema-similar
  candidate** cho ZAC, chưa chứng minh ZAC. Đặc biệt: **byte6 không phải polarity**
  trên DCP; ZAC byte7=6 là preset index candidate (không phải hằng số).
- Time `r31[4:6]`: DCP formatter verified-static `raw<100 → raw*0.1 ms`;
  `raw>=100 → (raw-100)+10.0 ms`; 99→9.9/100→10.0/101→11.0/420→330.0; UI clamp
  `[0,960]` candidate; no ms→raw parser.

### 5.2 r32 labels (DCP only)

- Type: `0=Link_Ril`, `1=Bessel`, `2=Butter_W`; HPF slope: `0=6dB/Oct`,
  `1=12dB/Oct`; LPF slope mode-dependent (`mode0 0..6=12..48dB/Oct, 7=OFF`;
  `mode1 0/1=12/24dB/Oct`), mode `obj+0x840` không có trong record 8B ⇒
  **không xác định nhãn LPF slope cho ZAC**.
- Sanitize `FUN_0043f870` sửa lại: `lpf_freq < hpf_freq` **strict** → 20000
  (không phải `<=`); chỉ **HPF slope 7→6**; không clamp type/LPF slope 7.
- ZAC baseline `3c 00 00 01 80 3e 00 01` / template `14 00 00 01 20 4e 00 01`:
  nếu áp DCP labels → type0=Link_Ril, HPF slope1=12dB/Oct; LPF slope không xác
  định. Chỉ candidate; ZAC vẫn unverified-peer.

### 5.3 r34/r35 values mismatch

- DCP680 dialog 108 mapping (Task-5): r34 (4×u16 + byte) candidate
  `[Threshold, Ratio, At.Time, Re.Time]` defaults `[300,56,100,1]` (no scale,
  names medium confidence); r35 (3×u16 + pad) candidate `[Level, At.Time,
  Re.Time]` defaults `[420,56,100,0]` (Level `raw*0.1-30 dBu`, 420→12.0 dBu;
  At.Time 56→50 ms; Re.Time formatter `0x4b4bc0` unresolved).
- ZAC mode04 H8: r34 `04 00 38 00 f4 01 01 00` = `[4,56,500,1,0]`; r35
  `a4 01 38 00 f4 01 00 01` = `[420,56,500,0,1]`.
- Mismatch: r34[0] 4 vs 300, r34[2] 500 vs 100; r35[2] 500 vs 100, r35[7] 1 vs 0.
  Chỉ 56/420/1 khớp lẻ tẻ ⇒ **schema similarity only**; **không được map ZAC
  r34/r35 sang Threshold/Ratio/At.Time/Re.Time**; giữ `unverified-data`/unverified.
- Source id 2063 no-op/no storage; NoiseGate 2059/2060 → 288B bank block0
  `+0x108` (`r33[0]`) only element 0 (không thuộc ZAC Bank04).

### 5.4 Kết luận cập nhật

- Semantic match đã chứng minh vẫn chỉ r36/r35 name string 8B.
- DCP680 static cung cấp **candidate semantics/labels** cho r31/r32/r34/r35
  nhưng mismatch ở ZAC values/tail ⇒ không nâng confidence ZAC.
- Dynamic differential vẫn **not performed** (không Wine, không preset sample).
