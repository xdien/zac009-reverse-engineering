# Audit parser I²C — vì sao chỉ thấy 15 byte thay vì 24 tại EEPROM 0x390

Phạm vi: `i2c-sr-extract/` (từ `i2c-boot.sr`, 8 channel, 30,000,000 sample @ 1 MHz,
`probe1=SDA=bit0`, `probe2=SCL=bit1`), `i2c-capture2-extract/`, và
`i2c-analysis/parse_i2c.py` + CSV annotation `doc_5b9387f79d81_i2c-boot.csv`.

## Kết luận ngắn

1. **Không phải parser cũ làm rơi 9 byte** của lần đọc 0x390: decode độc lập từ raw
   logic (`i2caudit_decode.py`) cũng chỉ thấy **15 byte data + STOP** tại sample
   ~1766941–1767311.
2. Nhưng **không nên tin số 15 là hành vi firmware**: capture chạy **1 MHz** trong khi
   SCL trên dây ~2.7–3.0 sample/bit (~333–370 kHz). Đây là undersampling; bằng chứng
   là decoder tạo ra **STOP/START giả, NACK sai vị trí**, và bản CSV sigrok cũ còn tệ
   hơn (Stop sau từng byte). Vì vậy 15 byte nhiều khả năng là **artifact của capture/
   decode**, không phải firmware chỉ đọc 15.
3. Firmware ZAC (static) **yêu cầu đọc 24 byte**: `08006BC4` gọi
   `FUN_08006a10(0x390, buffer, 0x18)` (và nhánh factory ghi 24 byte qua
   `FUN_08006b48(0x390, ..., 0x18)`).
4. Parser cũ `i2c-analysis/parse_i2c.py` có **bug thật** (không khớp dòng
   `Address write: XX` có giá trị cùng dòng; không xử lý `Start repeat`; reset bits
   sai; bỏ ACK/NACK theo byte) và CSV nguồn đã bị sigrok decode sai do 1 MHz. Đã thay
   bằng parser raw mới (`i2caudit_decode.py`) và script `i2c-analysis/parse_i2c.py`
   được sửa để parse CSV inline đúng + cảnh báo.

## 1. Decode độc lập từ raw

Script `i2caudit_decode.py`:
- Nạp ghép `logic-1-1..8` (byte/sample); bit0=SDA, bit1=SCL.
- State machine START/STOP trên SDA cạnh trong SCL cao; sample bit tại SCL cạnh lên;
  9 clock/byte, clock thứ 9 là ACK/NACK.
- Xuất `i2caudit_segments.json`.

Kết quả tại EEPROM 0x50, pointer 0x0390:
- trước đó: write 0x50 `03 90` (pointer = 0x0390), repeated-start
- read 0x50 (addr byte 0xA1), data 15 byte:
  `02 00 03 00 00 00 00 04 40 03 40 00 0C 00 80`
- STOP tại sample 1767311; tổng ~146 cạnh SCL lên (16 khung byte ×9 = 144 + 2 dư)
- sau đó sang giao dịch khác (addr 0x60 W).
- Tổng thể: 162 segment có byte (raw) / 193 segment raw; khớp cấu trúc số segment so
  với `i2c-sr-extract/transactions.json` (193 entry cũ: gồm cả segment rỗng/khác).

⇒ Về byte count lần đọc 0x390, cả hai decoder đều ra 15; không có byte 16..24 bị
"rơi" ở tầng parse dữ liệu đã decode.

## 2. Vì sao không tin được 15 byte

| Quan sát | Ý nghĩa |
|---|---|
| SCL cạnh lên cách nhau ~2–3 sample (mẫu 1766945→1766965: ~8 cạnh / 24 sample ⇒ ~3 sample/bit ≈ 333 kHz); có đoạn cạnh mỗi 1 sample | Tần số bit ~2.7–3 sample/bit ở 1 MHz ⇒ vi phạm khuyến nghị ≥4–10× |
| SCL high pulse chỉ 1 sample | Cạnh/glitch có thể bị lấy mẫu sai; SDA setup/hold không đo được |
| Raw decoder cho ACK/NACK không hợp lệ: byte 13 NACK rồi vẫn có byte 14,15 ACK; 2 cạnh SCL dư trước STOP | Dấu hiệu sampling skew/aliasing |
| CSV sigrok `doc_5b9387f79d81_i2c-boot.csv` bắt đầu: `Address write: 40` → `ACK` → `Stop` → `Start` | Sigrok decode cũng bị undersampling, tạo Stop giả; nguồn CSV không đáng tin |
| 15 byte đọc ra `02 00 03 00 00 00 00 04 40 03 40 00 0C 00 80` **không khớp** factory default G0/G1/G2 của firmware (`08006BC4`: G0 bắt đầu `04 00 ...`, G1/G2 `06 0C 0F 12 16 17 ...`) | Nội dung cũng bất thường → có thể do bit bị mất/đảo do sampling |
| `i2c-capture2-extract` không có truy cập 0x390 nào (chỉ có read pointer 0x1490 15B) | không có capture thứ hai để đối chứng |

⇒ **Kết luận có điều kiện**: lần đọc 0x390 trong capture này chỉ hiện 15 byte vì
capture 1 MHz decode không đủ tin cậy (khả năng cao) — **không đủ cơ sở** kết luận
firmware chỉ đọc 15 byte. Cần recapture ≥8–10 MHz (hoặc giảm tốc I²C nếu có thể) và
decode lại. Không loại trừ hoàn toàn giả thuyết thiết bị chạy firmware khác bản flash
đang phân tích (MLPH-EV1.03) hoặc EEPROM nội dung khác — nhưng cả hai đều cần capture
tốt hơn để xác nhận.

## 3. Firmware ZAC (static) — nhánh restore 0x390

`verified-run/evidence/decompiled/08006bc4.c`:

```c
[53]  FUN_08006b48(0x390, DAT_08006f74, 0x18);   // nhánh factory: GHI 24 byte
[117] FUN_08006a10(0x390, DAT_08006f74, 0x18);   // nhánh hợp lệ: ĐỌC 24 byte
```

- `FUN_08006a10(addr, buf, count)` → `FUN_080069a0(buf, count, addr)`:
  với mỗi byte `count` lần: count==1 → NACK, ngược lại ACK; kết thúc STOP.
- `FUN_08006b48` ghi có xử lý page 64 byte (AT24C256).
- Vùng `DAT_08006f74` = `0x200019D8` = G0(8)+G1(8)+G2(8) = đúng 24 byte (khớp với
  audit I²C cũ `startup-clock-dsp.md`).
- Không còn lời gọi đọc `0x390` nào khác trong các file decompile hiện có.

⇒ Firmware yêu cầu **24 byte**, không phải 15.

## 4. Lỗi parser cũ (`i2c-analysis/parse_i2c.py`)

Đã đọc source 170 dòng:
1. `if line == 'i2c-1: Address write'` — CSV thực tế là `i2c-1: Address write: 40`
   (giá trị cùng dòng) ⇒ nhánh này **không bao giờ khớp**.
2. Tương tự `Data write/read` — không khớp inline `: XX`, nên hầu hết data bị bỏ.
3. `Start repeat` được xử lý như Start (flush current) nhưng không reset đúng bit
   counter; `bits` reset ở `ACK`/annotation.
4. Chỉ lấy 7 bit cuối trước `Write/Read` làm address; khi bit bị lệch/skew sẽ ra address
   sai (CSV cũ có `Address write: 40` ⇒ 7-bit 0x20 không phải 0x50 — đúng vì decode
   của sigrok bị sai nhịp).
5. Không lưu `sample` timestamp; chỉ đếm ACK rời rạc không gắn với byte.

⇒ Parser cũ vừa sai format vừa dùng nguồn CSV đã decode sai; không dùng cho kết luận
"15 byte".

## 5. Việc đã làm

- Thêm `i2caudit_decode.py` (raw decoder, đã chạy; output `i2caudit_decode.out`,
  `i2caudit_segments.json`, `i2caudit_i2c-sr-extract.json`,
  `i2caudit_i2c-capture2-extract.json`).
- `i2caudit_decode_all.py` decode cả hai capture.
- Sửa `i2c-analysis/parse_i2c.py`: parse inline `Address write: XX` / `Data read: XX`,
  xử lý `Start repeat` = repeated_start, reset bit buffer đúng, lưu sample? và in cảnh
  báo "CSV from sigrok at 1 MHz may be misdecoded; use raw parser". (Xem file.)
- Kết quả vẫn ghi nhận 15 byte tại 0x390 (raw), nhưng đánh dấu **unverified** về mặt
  firmware semantics.

## 6. Khuyến nghị

1. Recapture I²C ở **≥8–10 MHz** (hoặc 5–10× bit rate; nếu SCL ~350 kHz chọn 5 MHz
   là tối thiểu, 10–20 MHz an toàn), dùng threshold đúng (1.8V/3.3V), probe GND gần.
2. Chạy `python3 i2caudit_decode.py` (cần sửa đường dẫn dir nếu capture mới) hoặc
   port state machine; kiểm tra `0x390` read = **24 byte** và so với default G0/G1/G2.
3. Không dùng `transactions.json` cũ (từ CSV/1 MHz) làm bằng chứng.
