# Audit baud USART2 — ZAC-009 (MLPH-EV1.03)

Chỉ đọc file local (`input/flash_64k.bin`, `verified-run/evidence/listing.tsv`,
`verified-run/evidence/decompiled/*`). Không gửi UART/USB tới phần cứng.

Kết luận: **báo cáo cũ ghi sai USART2**. Trên STM32F103 USART2 nằm **APB1**; firmware
tính BRR từ **PCLK1 = 36 MHz**, và giá trị BRR thực tế firmware sinh ra cho USART2 là
**0x0271**, không phải 0x04E2. Vì vậy baud thực tế của USART2 vẫn là **57600 8N1**.
Con số 28800 chỉ đúng nếu BRR=0x04E2 (của USART1) bị ghi nhầm vào USART2; điều đó
không xảy ra trong code.

Trạng thái: **verified (static)** cho toàn bộ chuỗi clock/BRR; chưa có capture USART2
thật để xác nhận bằng đo (**unverified (peer)** cho timing/baud đo được).

---

## 1. Clock tree

Nguồn: `FUN_08008C14` (app) và `FUN_08001FE8` (boot), `FUN_08008CC4` (bật clock
ngoại vi), `FUN_08007CC0` (tính clock), `FUN_08009DA0` (tính BRR).

| Bước | Giá trị | Ý nghĩa | Trạng thái |
|---|---|---|---|
| HSE | 8 MHz (`0x08007d60 = 0x7a1200`) | HSEON, chờ HSERDY | verified static |
| FLASH_ACR | latency=2, PRFTBE=1 | 48–72 MHz | verified static |
| RCC_CFGR (HPRE) | bits 7:4 = 0 | HCLK = SYSCLK | verified static |
| RCC_CFGR (PPRE1) | bits 10:8 = 4 (`\|= 0x400`) | **PCLK1 = HCLK/2 = 36 MHz** | verified static |
| RCC_CFGR (PPRE2) | bits 13:11 = 0 | **PCLK2 = 72 MHz** | verified static |
| RCC_CFGR (PLL) | `&~0x3F0000; \|=0x1D0000` | PLLSRC=HSE, PLLMUL=7 (×9) → SYSCLK=72 MHz | verified static |
| RCC_CFGR (SW) | SW=2, chờ SWS=2 | SYSCLK = PLL = 72 MHz | verified static |
| RCC_APB1ENR | `0x20000`, `0x40000`, `1` | USART2EN(bit17), USART3EN(bit18), TIM2EN(bit0) | verified static |
| RCC_APB2ENR | `0x3D`, `0x4000` | AFIO/GPIOA-D, USART1EN(bit14) | verified static |

Ghi chú: `FUN_08008CC4` gọi `FUN_08007CA4(0x3D,1)`, `FUN_08007CA4(0x4000,1)` (các hàm
RMW `RCC+0x18` = APB2ENR) và `FUN_08007C88(0x20000)`, `FUN_08007C88(0x40000)`,
`FUN_08007C88(1)` (`RCC+0x1C` = APB1ENR). Không có chỗ nào sau đó sửa PPRE1.

## 2. Chọn PCLK trong `FUN_08009DA0`

Assembly `08009DDA–08009DEA`:

```
mov  r0, sp
bl   08007cc0        ; ghi 5 word: [sp+0]=SYSCLK, [sp+4]=HCLK, [sp+8]=PCLK1, [sp+0xC]=PCLK2, [sp+0x10]=ADC clk
ldr  r0, [0x08009e58]   ; = 0x40013800 = USART1_BASE
cmp  r4, r0             ; r4 = USART base
bne  08009dea
ldr  r0, [sp, #0xC]     ; USART1 -> PCLK2
b    08009dec
08009dea:
ldr  r0, [sp, #0x8]     ; mọi USART khác -> PCLK1
```

Sau đó `08009DF2–08009E10`: `uVar2 = 25*PCLK / (4*baud)` (OVER8=0; CR1 bit15 = 0 vì
CR1 mới = `(old & 0xE9F3) | cfg[4] | cfg[8] | cfg[0xA]`, bit15=0).
`mantissa = uVar2/100`, `frac = ((uVar2%100)*16+50)/100`, `BRR = (mantissa<<4)|frac`.

Không có `write` trực tiếp tới `0x40004408/40013808/40004808` trong listing vì
firmware ghi qua con trỏ `r4+8`; base lấy từ các hằng `0x08009BF8=0x40013800`,
`0x08009BFC=0x40004400`, `0x08009C00=0x40004800` (đã đọc từ flash).

## 3. Kết quả tính (chạy `python3 baud_calc.py --check`)

```
SYSCLK=72000000 HCLK=72000000 PCLK1=36000000 PCLK2=72000000
USART1 0x40013800 PCLK=72000000 -> BRR=0x04E2 -> 57600.000
USART2 0x40004400 PCLK=36000000 -> BRR=0x0271 -> 57600.000
USART3 0x40004800 PCLK=36000000 -> BRR=0x0271 -> 57600.000
Counterfactual:
  0x04E2 @ PCLK1=36MHz -> 28800.0
  0x04E2 @ PCLK2=72MHz -> 57600.0
  0x0271 @ PCLK1=36MHz -> 57600.0
CHECK PASS
```

| USART | Bus | PCLK | BRR firmware | Baud |
|---|---|---:|---:|---:|
| USART1 (panel) | APB2 | 72 MHz | `0x04E2` | 57600 |
| USART2 (DSP) | **APB1** | **36 MHz** | **`0x0271`** | **57600** |
| USART3 | APB1 | 36 MHz | `0x0271` | 57600 |

## 4. Vì sao báo cáo cũ sai

- Báo cáo cũ ghi "USART2 (`0x40004400`, APB2 72 MHz) BRR 0x04E2". Trên STM32F103
  `0x40004400` là USART2 thuộc APB1; `FUN_08009DA0` chỉ dùng PCLK2 cho base
  `0x40013800` (USART1), còn USART2 dùng PCLK1 → 0x0271. Giá trị 0x04E2 chỉ được ghi
  vào USART1-BRR (`0x40013808`).
- Nếu firmware có bug tính BRR theo 72 MHz cho USART2 thì BRR sẽ là 0x04E2 và baud
  thực tại PCLK1=36 MHz sẽ là 28800 — nhưng bằng chứng static cho thấy firmware không
  làm vậy: hệ số nhân `25*PCLK` lấy từ `[sp+8]` (36 MHz).
- Không có bằng chứng `USART2EN` bị tắt: APB1ENR bit17 được bật (`0x20000`).

## 5. Cập nhật decoder

`usart2-decoder/u2dec.py` giữ default `--baud 57600` (đúng cho cả USART1 panel và
USART2 DSP). README/docstring đã sửa để không còn nói "BRR 0x04E2 cho USART2".
Thêm `python3 baud_calc.py --check` làm kiểm tra số học offline. Sample self-test
`57600` vẫn hợp lệ; nếu sau này capture thực tế cho thấy khác, decoder có thể chạy
`--baud 28800` mà không cần sửa code.

## 6. Điều chưa xác minh

- Chưa có capture USART2 thật (chỉ I²C) ⇒ chưa kiểm chứng bằng đo tần số bit.
- Ý nghĩa các bit còn lại của `RCC_CFGR` (PLLXTPRE, ADCPRE...) chỉ suy theo datasheet
  F10x, chưa đối chiếu PDF có trong workspace (**unverified (peer)** về datasheet).

Script: `baud_audit.py` (`baud_audit.out`), `baud_calc.py`.
