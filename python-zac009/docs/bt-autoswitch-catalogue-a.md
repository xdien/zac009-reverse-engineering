# BT Auto-Switch Static Investigation — Catalogue A (peer-facing / ISR / timer side)

- **Task:** kanban `t_8a86d8ca` (tenant `agora-zac009-bt-autoswitch`, motion `t_5f5e311a` action item 3/6)
- **Binding evidence rubric:** `python-zac009/docs/bt-autoswitch-evidence-rubric.md` (commit `6c4da12`, task `t_91fcd0ef`)
- **Records (source of truth for every claim):** `python-zac009/docs/bt-autoswitch-catalogue-a.jsonl` (44 records; records carry ids `CA-…`)
- **Mechanical verifier:** `python-zac009/tools/verify_bt_catalogue_a.py`
- **Method:** static only — no hardware touched, no firmware executed, no repository files modified other than the three committed catalogue artifacts.

This catalogue covers the peer-facing / ISR / timer side of the ZAC009 STM32 image: USART1/2/3 RX paths, the `FUN_08007d78` channel mapping, the `G0[2]` flag at `0x200019da` written at `0x08009c8c`, EXTI and GPIO poll-loop evidence, TIM2 / SysTick / RAM tick-delta candidates for a 15–30 s window, the AT+ workflow, and boot-vs-live vector disambiguation. It does **not** state the final arbitration-locus conclusion; that belongs to the synthesis task `t_ba014594`.

## 1. Label contract

Labels used in the JSONL (rubric §3–§5):

- **`VERIFIED_STATIC`** — every row carries `id, label, claim, scope, address, listing_ref, decompiled_ref, grep_command, pointer_resolution, supports` plus machine-checkable anchors (verbatim listing rows, decompiled line, flash literal, vector word, flash-string, closure set). No interpretation is allowed in this label.
- **`INFERRED`** — ≥2 distinct `VERIFIED_STATIC` supports, an explicit `assumption`, a `falsifier` and a `confidence`. No `INFERRED` row is used as a premise of another row's factual payload except where its own label is displayed.
- **`UNKNOWN`** — absent evidence; carries `search_scope`, `grep_command`, `unknown_note` (what artifact would resolve it and the falsifier). No mechanism is named as fact in an `UNKNOWN` record.

The verifier re-derives every anchor and also enforces the per-label field contract, the ≥2-`VERIFIED_STATIC` support rule for `INFERRED`, and the correction that unknown items are not named as mechanisms.

## 2. Pinned inputs and reproduction

From the rubric §1 pinned set (sha256 checked by the verifier):

| file | sha256 |
|---|---|
| `verified-run/input/flash_64k.bin` | `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386` |
| `verified-run/evidence/listing.tsv` | `1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819` |
| `verified-run/evidence/ghidra_functions.csv` | `3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297` |
| `verified-run/evidence/decompiled/` (341 files) | manifest `2b7c9395514b985e01d9f550d3324cb68cac7220f2afa76b8affe7a7d0845118` |
| `verified-run/evidence/app_init_ram.bin` (auxiliary, non-rubric, outside §1 pin set; CA-14A is `AUXILIARY_OBSERVATION`) | `1c133769bcfd41b77d097dd8124a4415c53936f8106e0f442eba404622882642` |

```bash
python3 python-zac009/tools/verify_bt_catalogue_a.py        # OK: 900 Catalogue A anchor/contract checks verified
python3 python-zac009/tools/verify_bt_catalogue_a.py --tokens
```

The JSONL pins mirror the rubric (§1) and the verifier re-checks them on every run; every row citation is `verified-run/evidence/listing.tsv:<line>` (line numbers from the pinned file) or `verified-run/evidence/decompiled/<file>:<line>`.

## 3. Vector tables, startup and VTOR (boot vs live disambiguation)

- The 64 KiB image contains **two 59-entry vector tables** (indices 0..58): the boot table at `0x08000000` and the app table at `0x08005000` (CA-01). Index 0 is the initial SP (`0x20001088` boot, `0x20001e10` app), index 1 the reset vector (`0x08000121` boot, `0x08005101` app), and the CMSIS stubs follow at `0x080000ec` and `0x080050ec`.
- App reset chain: `0x08005100` calls `SystemInit` `0x08009508` and jumps to the stub `0x080050ec`, which loads SP `0x20001e10`, calls `0x0800569c`, and branches to main `0x0800c1ec` (CA-02).
- **VTOR is written twice**: `SystemInit` stores `0x08000000` at `0x08009544`; main calls `FUN_08007a44(0x08000000, 0x5000)` at `0x0800c1f4`, which computes `(0x5000 & 0x1FFFFF80) | 0x08000000 = 0x08005000` and stores it at `0x08007a4c`; interrupts are enabled only after that at `0x0800c1f8` (CA-03).
- So **live IRQ vectors are the app table at `0x08005000`**, and the boot table is dead once main runs. Because the two tables contain different code pointers at every index (e.g. index 15 boot `0x080025d1` vs app `0x08007ff1`; index 53 boot `0x08002b2d` vs app `0x08009c05`), any statement that maps an interrupt without stating which table is ambiguous. All handler identities in this catalogue are from the app table (CA-05).
- Before the jump, boot routine `0x08001410` (called at `0x08003c6c`) clears NVIC ISER bits for IRQs 0..42 except 19, 20 and 42 (`0x08001434`), validates the app SP (`0x08005000` word masked `0x2FFE0000` must equal `0x20000000`), copies the app reset word into RAM and branches to `0x08005100` at `0x08001464` (CA-04).
- Each app interrupt handler pointer used below occurs **exactly once** in the whole 64 KiB flash — at its own app vector slot — and nowhere else (exhaustive 32-bit word scan; CA-06). That closes the "another pointer installs this handler" question.

## 4. USART RX paths and `FUN_08007d78` channel map

### 4.1 Board-init wiring

`FUN_08009ab8` (called once from `0x08008e68`) configures pins and peripherals (CA-07):

| interface | base | pins (RX / TX) | vector idx → handler | event tag passed to `FUN_08007d78` |
|---|---|---|---|---|
| USART1 | `0x40013800` | PA10 / PA9 | 53 (`0x080050d4`) → `0x08009c04` | **2** |
| USART2 | `0x40004400` | PA3 / PA2 | 54 (`0x080050d8`) → `0x08009c30` | **no collector call** (own parser) |
| USART3 | `0x40004800` | PB11 / PB10 | 55 (`0x080050dc`) → `0x08009cd8` | **6** |

All three get the same stack config (baud argument 0xE100 = 57600 and zeros in the common init; `FUN_08009da0` computes BRR from PCLK: USART1 PCLK2 72 MHz → BRR 0x04E2; USART2/3 PCLK1 36 MHz → BRR 0x0271; 0x000c ORed into CR1 = TE|RE) via `FUN_08009da0` with its masks clearing CR1 M/PCE and CR2 STOP → 8 data bits, no parity, 1 stop bit; `FUN_08009d6a(base, 0x525, 1)` sets CR1 bit5 (`RXNEIE`), `FUN_08009d04(base, 1)` sets UE, and `FUN_080079cc` enables NVIC IRQ 37/38/39 (CA-07, CA-32).

### 4.2 RX handlers

- **USART1** (`0x08009c04`, CA-10): loads base `0x40013800` from literal `0x08009c2c`; calls `FUN_08009d2a(base, 0x525)` — mask decode rows `0x08009d32..0x08009d58`: `(mask>>5)&7 == 1` selects CR1 (`ldrh [base+0xc]` at `0x08009d5e`), bit `mask&0x1f` = 5 → 0x20, and `(mask>>8)&0xff` = 5 → 0x20 tested against SR (`ldrh [base]` at `0x08009d50`); the check is CR1 bit5 (RXNEIE) AND SR bit5 (RXNE); if set, reads `DR & 0x1FF` via `FUN_08009e5c`, `uxtb`, and tail-calls `FUN_08007d78(byte, 2)` at `0x08009c24`.
- **USART3** (`0x08009cd8`, CA-11): identical shape with base `0x40004800` (literal `0x08009d00`), event tag **6**, tail-call at `0x08009cf8`.
- **USART2** (`0x08009c30`, CA-12): base `0x40004400` (literal `0x08009cc8`); same `0x525` gate, reads `DR & 0x1FF`, then runs its **own** frame parser, not the collector: a 3×`0x7F` sync machine (state `0x200001bc`, counter `0x200001bd`, index `0x200001be`), appends bytes at `0x200007e2 + 8` (`0x200007ea`), processes a frame when the index reaches **`0x11` (17)** (`cmp r0,#0x11` at `0x08009c66`). It never calls `FUN_08007d78`.

### 4.3 `FUN_08007d78` channel map (exactly three call sites)

Closure over all 15,705 listing rows: `FUN_08007d78` is called from exactly three places (CA-13):

| call site | caller | tag | source |
|---|---|---|---|
| `0x080061b6` | `FUN_08006198` | 0 | USB EP1 packet buffer: `FUN_08007ba0` copies `0x40` bytes from USB PMA `0x40006000` (offset `0x98`) to `0x200002f9`, `FUN_08008b0c(1,0x3000)` pokes `USB_EP1R` at `0x40005c04`, then a 64-iteration loop calls `FUN_08007d78(buf[i], 0)` (CA-14; dispatch linkage via callback table `0x20000084` in auxiliary `app_init_ram.bin`, CA-14A) |
| `0x08009c24` | `FUN_08009c04` | 2 | USART1 RX byte |
| `0x08009cf8` | `FUN_08009cd8` | 6 | USART3 RX byte |

### 4.4 Collector state semantics

State base `0x2000015e` (literal `0x08007e68`), CA-15/CA-16:

- **Channel lock:** accepted only if `state[8]` (`0x20000166`) != 1, or the stored channel `state[0x12]` (`0x20000170`) equals the incoming tag; on entry the tag is stored in `0x20000170` (`0x08007d88`).
- **7-byte frame path** (channel-independent): 3× `0x55` increment `state[7]` (`0x20000165`); a `0xDD` with `state[7]==3` arms frame collection (`state[6]/0x20000164=1`); bytes go to `0x200007d2` (literal `0x08007e6c`) with count `state[0x10]` (`0x2000016e`); when `count==7` and byte 7 is `0xA5`, it sets `state[0x11]` = `0x2000016f` = 1 (`0x08007dc0`), and `state[9]` = `0x20000167` = 1, and clears `0x20000180` (CA-16). This path does **not** branch on tag.
- **Length-prefixed path:** when a complete frame whose byte `[base+5]` matches `*0x20000227` finishes, it sets `state[4]` (`0x20000162`)=1 and then tests `tag == 2`: tag 2 sets `state[9]` (`0x20000167`)=1; any other tag sets `state[8]` (`0x20000166`)=1 (CA-15).

### 4.5 From `state[0x11]` to the command parser, and the channel-6 reachability result

Main calls `FUN_0800aaa4` every iteration (`0x0800c220`, CA-17). That function returns immediately unless `0x2000016f==1`; it clears the flag (`0x0800aab0`), reads the 7 bytes at `0x200007d2`, checks `byte[5] == XOR(byte[0..4])`, and dispatches on opcode `byte[0]`:

- `0xA1` → `FUN_0800b194` (switch on `byte[1]`)
  - **subcommand 2** writes `byte[3]` into `G0[0]` at `0x200019d8` (`0x0800b24c`), copies to `0x20000002`, calls `FUN_08006b48(0x390, 0x200019d8, 8)` (EEPROM write at `0x0800b25a`), then `FUN_0800a0c0(byte)` (`0x0800b260`), which toggles PB9 and sends USART2 group-9 frames (CA-18).
  - other G0-writing subcommands in the same switch also reach `FUN_08006b48`/`FUN_0800a0c0` (`0x0800b64c/0x0800b652`, `0x0800b6c0/0x0800b6c6`).
- `0xA2` → another branch; unknown opcodes get an error reply on **USART1** TX.

Consequences:

- **VERIFIED_STATIC:** all three collector channels share the same 7-byte framer, and the opcode/subcommand dispatch does not inspect the tag (CA-15/16/17/18).
- **INFERRED (medium, CA-19):** a device driving **USART3 RX** can send `55 55 55 DD A1 02 b2 b3 b4 XOR A5`, where the frame's byte 3 (`b3`, RAM `0x200007d5`; loaded at `0x0800b1c0`) becomes `G0[0]`, and cause an EEPROM-backed `G0[0]` change plus `FUN_0800a0c0` source actuation; replies go out USART1. Assumption and falsifier are recorded in CA-19 (requires PB11 wired to the external module and no persistent channel lock; the channel-6 stream is not tag-gated in the framer).
- Therefore the rubric's A2 premise that the external module is excluded from the *digital* control path **cannot be asserted**: the MCU exposes a digital source-change command path to whoever drives USART3 RX, and (if that is the external module) the external module is a viable locus. Conversely the MCU is at minimum an actuator for such commands.

## 5. `G0[2]` flag at `0x200019da` (written at `0x08009c8c`)

- G0 base `0x200019d8` (literal `0x08009cd4`). `G0[2]` = `0x200019da`.
- **Only the USART2 RX handler touches it directly**: at frame completion (index `0x11`), `FUN_08009c30` reads the 17th frame byte at `0x200007f8` (post-increment `ldrb.w r0,[r1,#0x16]!`), and if that byte differs from the cached `0x200001c2` (compare `0x08009c7a`), it tests `byte & 0x30` (`tst r0,#0x30` at `0x08009c82`):
  - nonzero → `ldrb r1,[0x200019da]`; `orr r1,r1,#0x2`; `strb r1,[0x200019da]` at **`0x08009c90`** (CA-20);
  - zero → `bic r1,r1,#0x2`; `strb r1,[0x200019da]` at `0x08009c9a`.
- The same frame handler also copies bytes `0x200007f8/9/a` into `0x20000802/3/4`, clears the sync state, and if byte `0x200007fa == 0x5A` sets peer-ready flags `0x200001bf=1` and `0x200001c0=1` (`0x08009ca0..0x08009ca6`, CA-21). `0x200001c0` is the flag the boot handshake waits on (CA-46).
- **Exact-byte closure** over all 15,705 rows: exactly six rows reference `0x200019da` — the four ISR read-modify-write rows (`0x08009c8a/8c/90` and `0x08009c94/96/9a`) plus two byte stores in the EEPROM-restore path `FUN_08006bc4` (`0x08006e90`, `0x08006f6c`) (CA-22).
- **Alias-aware closure (B1 correction):** G0 is read as an 8-byte block by the A2 reply copy `0x08008586..0x08008596` (`ldrb r2,[r1,r0]`, `r1=0x200019d8`, reply on USART1) and by the group-9 serializer `FUN_080098ec` at `0x0800999c..0x080099ca` (`r10=0x200019d8`, `p3=0`, `ldrb r7,[r0,r5]`, `r5=0..7`, sent on USART2 via `0x08009a4c`); writers add the indexed `A1/09/02` 8-byte store `0x0800a58e` to `G0[0..7]` (5 byte-level write sites). **No in-image decision/branch consumer uses bit1**; the byte is forwarded on USART2 group-9 and in an A2 reply on USART1 (CA-22).
- **UNKNOWN (CA-23):** the meaning and consumer of `G0[2]` bit1 are not established by the pinned image: there is no in-image decision consumer, but the byte is not unread — it is loaded as part of the 8-byte G0 block by `0x0800858c` (A2 reply copy) and `0x080099a0` (group-9 serializer indexed read). Its semantic meaning ("peer status") is a working label; resolving it needs a live read of `G0[2]` during playback/pause or external documentation.

## 6. EXTI and GPIO poll loops

### 6.1 EXTI vectors and register closure

- App EXTI entries and handlers: EXTI0 idx22 `0x080061e1`→`0x080061e0`; EXTI1 idx23 `0x0800628d`→`0x0800628c`; EXTI2 idx24 `0x08006321`→`0x08006320`; EXTI4 idx26 `0x0800638d`→`0x0800638c`; EXTI9_5 idx39 `0x080063f9`→`0x080063f8`; EXTI15_10 idx56 `0x0800624d`→`0x0800624c` (CA-05, CA-30).
- `FUN_08006434(mask)` returns 1 iff `(EXTI->IMR & mask)` (read `0x40010400` at `0x0800643a`) and `(EXTI->PR & mask)` (read `0x40010414` at `0x08006442`) are both nonzero; `FUN_08006428(mask)` writes `mask` to `EXTI->PR` (literal `0x08006430` = `0x40010414`). Five handlers gate on `FUN_08006434` (masks 1, 4, 0x10, 0x20, and 0x2000/0x4000/0x8000); the EXTI1 handler `0x0800628c` has **no gate** and starts directly with the GPIOA/PA1 poll loop. All six end by clearing PR (CA-30).
- Register closure (CA-31): the image contains **no write** to EXTI `IMR`/`EMR`/`RTSR`/`FTSR`/`SWIER` (`0x40010400/04/08/0C/10`) and **no reference** to AFIO `EXTICR1..4` (`0x40010008/0C/10/14`). The only EXTI writes are PR clears at `0x080010da` (boot) and `0x0800642a`. AFIO writes touch only `0x40010004/0x4001001C` (MAPR/MAPR2) at boot `0x080012f8/0x0800130e` and app `0x08006670/0x08006682`.
- NVIC closure (CA-32): `FUN_080079cc` has exactly five app call sites: IRQ28 TIM2 (`0x0800979c`), IRQ37 USART1 (`0x08009bb6`), IRQ38 USART2 (`0x08009bce`), IRQ39 USART3 (`0x08009be6`), IRQ20 USB (`0x08009ef8`). No EXTI IRQ (6/7/8/10/23/40) is enabled, and the bootloader cleared all others before the jump (CA-04).
- `EXTI9_5` handler `0x080063f8` does read `G0[0]` and, when `G0[0] > 2`, writes `0x20000024 = 1` (`0x08006406..0x08006410`); it is listed here for completeness (its IRQ40 is not enabled).
- **INFERRED (high, CA-33):** the six EXTI handlers cannot execute as interrupts in this image (IMR never written and reset to 0, NVIC bits clear, handler pointers only in their vector slots).

### 6.2 Polled GPIO inputs (all IDR read sites)

`FUN_08006696(port, mask)` = `([port+8] & mask) != 0`; `FUN_08006690(port)` = `[port+8] & 0xFFFF` (CA-34):

| read | where | pins | what it does |
|---|---|---|---|
| `FUN_08006696(0x40010c00, 0x100)` | main `0x0800c32a` | **PB8** | held local mode override: while PB8=1 save `G0[0]`→`0x20000003`; if `G0[0]!=2`, set `G0[0]=2` (`0x0800c358`) and call `FUN_0800a0c0` (`0x0800c35c`); after release and >500 main loops restore saved `G0[0]` (`0x0800c372`) and call `FUN_0800a0c0` again (`0x0800c376`) — CA-36 |
| same PB8 | TIM2 ISR `0x080095f0`, `0x0800960e` | PB8 | debounce state machine over `0x20000044/0x20000046` (CA-42) |
| `FUN_08006690(0x40010c00)` | `FUN_0800720c` at `0x08007218`, `0x0800722c` | **PB14 / PB15** | returns 0 if `(IDR>>14)==3`, else returns `IDR & 0xC000`; `FUN_08007090` (main `0x0800c27c`) turns the `0x8000` event (after debounce state `0x20000217==2`) into a **toggle of `G0[0]` 1↔3**, `FUN_08006b48(0x390, G0, 8)` at `0x080071ba` and `FUN_0800a0c0` at `0x080071c0` — CA-38 |
| `FUN_08006690(0x40011000)` | main `0x0800c37e` | GPIOC 13-15 | only feeds the two saturating counters `0x2000000a/0x2000000c` (read only in main; no output) and helper `FUN_08007250` (CA-37/CA-43) |
| `FUN_08006696(0x40010800, 2)` | EXTI1 handler `0x080062a2` + `FUN_08007c58` `0x08007c72` | PA1 | unreachable handler (CA-33); blocking poll loop (CA-30, CA-34) |
| `FUN_08006696(...)` | `FUN_08006bc4` `0x08006e88` | — | EEPROM restore path; call-site closure only (CA-34) |
| direct `[0x40010c08]` byte reads | `0x08006a4e`, `0x08006ab8/6ac4`, `0x08006b2a` | GPIOB bit7 | I²C/EEPROM bit-bang helpers `FUN_08006a28/aa4/b08`, reached via `FUN_080067e0` (write) and `FUN_080069a0` (read) only (CA-35) |

- **INFERRED (medium, CA-37):** no polled GPIO input is driven by BT playback state in the pinned image. Two polled paths perform source actuation: PB8 (held key → `G0[0]=2`) and PB14/PB15 (event → `G0[0]` toggles 1↔3). Neither is a timer; both require a physical pin transition. Whether any of PB8/PB14/PB15 is wired to the external module (a sideband) is **UNKNOWN** (CA-91).

## 7. TIM2, SysTick and the 15–30 s window

### 7.1 Clock and TIM2

- **Clock (INFERRED high, CA-40):** `SystemInit` → `0x08007fec` → `0x08008c14` programs `RCC_CFGR` (`0x40021004`) PLL source=HSE, PLLMUL=×9 (`0x08008c86/8a/8e`), PPRE1=/2 (`0x08008c7e`), SW=PLL (`0x08008ca4/ac`). With HSE=8 MHz this gives SYSCLK/HCLK/PCLK2=72 MHz, PCLK1=36 MHz, and TIM2 (APB1) clock 72 MHz (×2 rule). HSE=8 MHz is the assumption.
- **TIM2 init (CA-41):** `FUN_08009744` (from `0x08008e58`) sets PSC=`0xE0F` (3599) at PSC reg `0x40000028`, ARR=`0x14` (20) at `0x4000002C`, enables CR1.CEN, DIER UIE (bit1), clears UIF, enables NVIC IRQ28 (`0x0800979c`).
- **Tick period:** `(3599+1)*(20+1)/72e6 = 1.05 ms`. 15–30 s = 14,286–28,571 ticks; the 5-tick prescaler unit `0x2000002c` = 5.25 ms, so 15–30 s = 2,857–5,714 counts.
- **TIM2 ISR `0x08009558` (CA-42):** 5-tick prescaler `0x20000034` → sets `0x20000035=1` when wrapping; increments `u16 0x2000002c` (wrap 60000), increments `u16 0x20000182` (saturates at `0xEA60`=60000), updates `0x20000040/0x20000042/0x2000003a`, debounces PB8, computes `0x20000026 = G0[10]*5 + 10`, clears UIF.

### 7.2 RAM tick consumers and thresholds

Enumerated by closure (CA-43):

| cell | writer/reader scope | threshold | ticks → time |
|---|---|---|---|
| `0x20000184` | written in app only at `FUN_08007f20` entry (`0x08007f4e`); read only at `0x08007f6c` | loaded at `FUN_080087fc` call sites ≤ `0x2710` (10000) | ≤ **10.5 s** |
| `0x20000182` | incremented by TIM2 ISR, zeroed at `FUN_08007f20` entry (`0x08007f52/54`); read by `FUN_08007f20` | saturates 0xEA60 | ≈ 315 s cap |
| `0x2000002c` | incremented only by TIM2 ISR (5-tick); read by boot-init handshake and ISR | compared to `0x0DAC` = 3500 | **≈18.4 s** (boot-only, CA-46) |
| `0x20000040/0x42/0x3a` | read in app only by TIM2 ISR (`0x20000042` also written by parser at `0x0800a7ec`) | 300 / 60000 / toggle | internal bookkeeping |
| `0x20000026` | written by ISR; read only by boot code | — | — |
| `0x20000004` | main only | saturates 4000 | iterations |
| `0x20000008` | main only | 500 | iterations |
| `0x2000017e/0x180/0x1c4/0x1ba` | main only | 500 | iterations |
| `0x200001f4` / `0x200001f6` | main only | 20 / 3 | iterations |
| `0x2000000a/0x2000000c` | main only, read only in main | 0x4E20 = 20000 | iterations (no output) |

Main-loop counters are workload-dependent, not tick-calibrated; no static derivation of seconds is possible from them.

### 7.3 The only 15–30 s tick threshold is boot-only (CA-46)

Board init `FUN_08008cc4` (called once from main before the loop, `0x0800c1fe`) has a **USART2 peer handshake**:

- sets `r7 = 0x0DAC` (3500) at `0x08008e88`; clears `0x2000002c`, clears `0x200001c0`;
- sends USART2 group-4 record `0x1f` (`FUN_080098ec(4,0,0x1f)` at `0x08008e9a`), waits 10 delay units;
- compares TIM2 5-tick counter `0x2000002c` (`0x08008ea4`) to 3500 (`0x08008ea6`): 3500 × 5.25 ms ≈ **18.4 s**;
- on timeout toggles PC15 (GPIOC `0x40011000`) and PB4 (GPIOB `0x40010c00`) via `FUN_080066a4/a8`, increments attempt counter `0x2000002e` up to 5 (`0x08008ee4`), and after 5 attempts writes `0x20000018=1`, calls `0x0800907c(0x08004c00)`, writes `SCB->AIRCR` (`0x08008f04`) and spins (`0x08008f0a`);
- exits early only if the USART2-handler peer-ready flag `0x200001c0` becomes 1 (`0x08008f0c..0x08008f10`) — the same flag set by CA-21 when a USART2 frame byte is `0x5A`.

This is a real 15–30 s timer candidate but it is **boot-only, one-shot, before the main loop, and never re-armed**: `0x2000002c` is read at runtime only by the TIM2 ISR itself.

### 7.4 Runtime timeouts, SysTick, main loop

- `FUN_08007f20` emits a command string on USART1 (`FUN_08009a24`, base `0x40013800`), zeroes `0x20000182` (`0x08007f52/54`) and busy-waits while `0x20000182 <= 0x20000184` (CA-52). All 11 call sites in `FUN_080087fc` load timeouts ≤ `0x2710` = 10000 ticks (10.5 s) (CA-43): 0x64, 0x1f4, 0xfa0, 0x1770, 0x1b58, 0x2710.
- **SysTick (CA-44):** all 14 references to `SYST_CSR` (`0xE000E010`) are one-shot blocking delay helpers (`0x0800c194/0x0800c1c4/0x08003bc4` and boot); writes load 0 or 1 (ENABLE) or clear bit0/bit1; **no write ever sets TICKINT (bit1)**. The SysTick handler `0x08007ff0` disables SysTick and clears CVR. SysTick is never an interrupt/tick source.
- **Main loop:** calls `FUN_080097a4` then `FUN_0800aaa4`, tests `0x20000035`, services counters and polled inputs (PB8, PB14/15, GPIOC, pair/keys), calls `FUN_08007090/FUN_08007250`, `FUN_080073f8`, `FUN_080098ec`, `FUN_08006690`. None of its iteration counters produce a fixed 15–30 s delay.

### 7.5 Result

- **INFERRED (high, CA-43):** no runtime timer/loop counter in the pinned image produces a 15–30 s delayed source change; the only 15–30 s tick threshold is the boot-only handshake of CA-46.
- **INFERRED (high, CA-45):** the 15–30 s pause-restore behaviour has no matching runtime carrier in the STM32 timer/loop inventory; any such state must live outside this MCU's timer logic (an external module command arriving after pause, or external state), or be an unmeasured effect.

## 8. AT+ workflow on USART1

- Strings in flash: `0x08008978` "AT+RELD\n", `0x08008990` "AT+FASSID\n", `0x0800899c` "AT+ENTM\n", `0x080089c0` "AT+FTCPTO=300\n", `0x080089d0` "AT+FMAXSK=1\n" (CA-50).
- `FUN_080087fc` drives them through `FUN_08007f20` → `FUN_08009a24` → USART1 base `0x40013800` (literal `0x08009a48`); sibling senders: `FUN_08009a4c` → `0x40004400` (USART2, literal `0x08009a6c`), `FUN_08009a90` → `0x40004800` (USART3, literal `0x08009ab4`).
- `FUN_080087fc` has exactly three callers: `0x0800864e` (`FUN_0800802c`), `0x0800a75a` and `0x0800a7a0` (`FUN_0800a1a0`) — i.e. host/peer command handlers. No autonomous timer calls it (CA-51).

## 9. UNKNOWN register

| id | what is not established | what would resolve it |
|---|---|---|
| CA-90 | Interface role names: `ATS2825`, `ATS282`, `Bluetooth`, `BT`, `panel` occur **0** times in flash, decompiled C and listing (token scan); `DSP` occurs 2× in raw flash inside ASCII `DSP Audio` (`0x08008015`) and `DSP Processer` (`0x0800d446`), 0× in decompiled C/listing. No pinned code or data names the USART peers. | schematic / board photo / module marking |
| CA-91 | Electrical wiring: whether PB10/PB11 (USART3) is the external module, whether it can emit the `55 55 55 DD` + 7-byte `A1` frame, and what drives PB8 and PB14/PB15 (user switch vs module sideband). | schematic / board trace or logic capture |
| CA-92 | Origin of the 15–30 s pause-restore delay (no STM32 timer carrier; no external-module firmware, DSP runtime image, ROM/register map, or capture in the pinned set). | external firmware dump or bench/UART/logic capture over the pause window |
| CA-23 | Meaning/consumer of `G0[2]` bit1 (`0x200019da`): no in-image decision consumer; byte forwarded on USART2 group-9 and A2 reply on USART1 | live `G0[2]` read during playback/pause; external docs |

No `UNKNOWN` record names a mechanism as fact; each carries `search_scope`, `grep_command` and a falsifier.

## 10. Record index

All rows live in `python-zac009/docs/bt-autoswitch-catalogue-a.jsonl`; `anchors` = machine-checked anchors, and the verifier re-derives each one.

| id | label | anchors | topic |
|---|---|---|---|
| `CA-01` | VERIFIED_STATIC | 25 | two 59-entry vector tables + startup stubs + first SP/reset words |
| `CA-02` | VERIFIED_STATIC | 13 | app reset → SystemInit → stub → main chain |
| `CA-03` | VERIFIED_STATIC | 15 | VTOR writes 0x08000000 then 0x08005000; enable IRQ timing |
| `CA-04` | VERIFIED_STATIC | 18 | boot pre-jump NVIC clear + SP validation + branch to app reset |
| `CA-05` | VERIFIED_STATIC | 23 | app (and boot contrast) vector entries for listed handlers |
| `CA-06` | VERIFIED_STATIC | 11 | handler pointer uniqueness closure (flash word scan) |
| `CA-07` | VERIFIED_STATIC | 70 | board-init USART pins, baud argument 0xE100 (=57600), BRR computed from PCLK (0x04E2/0x0271), 8-N1 setup, RXNEIE, UE, NVIC |
| `CA-10` | VERIFIED_STATIC | 27 | USART1 RX handler → `FUN_08007d78(byte, 2)` |
| `CA-11` | VERIFIED_STATIC | 11 | USART3 RX handler → `FUN_08007d78(byte, 6)` |
| `CA-12` | VERIFIED_STATIC | 25 | USART2 RX handler + own 3×0x7F/17-byte parser |
| `CA-13` | VERIFIED_STATIC | 7 | `FUN_08007d78` exact 3 call sites and tags |
| `CA-14` | VERIFIED_STATIC | 23 | tag 0 USB EP1 64-byte feed |
| `CA-14A` | AUXILIARY_OBSERVATION | 5 | auxiliary (non-rubric, outside §1 pin set): callback table `0x20000084` → `0x08006199` |
| `CA-15` | VERIFIED_STATIC | 24 | collector state, channel lock, tag 2 special case |
| `CA-16` | VERIFIED_STATIC | 22 | 7-byte frame (`55 55 55 DD … A5`) path, channel-independent |
| `CA-17` | VERIFIED_STATIC | 26 | parser trigger, XOR checksum, opcode dispatch |
| `CA-18` | VERIFIED_STATIC | 20 | A1/sub2 → `G0[0]` write (frame byte 3), EEPROM 0x390, `FUN_0800a0c0` |
| `CA-19` | INFERRED | 13 | channel-6 stream reaches A1 source-change path (medium) |
| `CA-20` | VERIFIED_STATIC | 16 | `G0[2]` bit1 set/clear at `0x08009c8c/0x08009c96` |
| `CA-21` | VERIFIED_STATIC | 12 | USART2 frame → `0x20000802..4`, peer-ready flags `0x200001bf/c0` |
| `CA-22` | VERIFIED_STATIC | 3 | exact-byte closure of `0x200019da` (6 rows) plus alias-aware block readers/writer (`0x0800858c`, `0x080099a0`, `0x0800a58e`) |
| `CA-23` | UNKNOWN | 2 | semantics/consumer of `G0[2]` bit1 |
| `CA-30` | VERIFIED_STATIC | 46 | EXTI handler gates/masks; EXTI1 ungated; EXTI9_5 reads `G0[0]` |
| `CA-31` | VERIFIED_STATIC | 12 | no EXTI IMR/EMR/RTSR/FTSR/SWIER or EXTICR writes |
| `CA-32` | VERIFIED_STATIC | 14 | `FUN_080079cc` five app call sites (20/28/37/38/39) |
| `CA-33` | INFERRED | 7 | EXTI handlers cannot execute as interrupts (high) |
| `CA-34` | VERIFIED_STATIC | 29 | all GPIO IDR poll sites and helpers |
| `CA-35` | VERIFIED_STATIC | 13 | GPIOB bit-bang IDR reads in EEPROM helpers |
| `CA-36` | VERIFIED_STATIC | 24 | main PB8 held-key mode override (`G0[0]=2` / restore) |
| `CA-37` | INFERRED | 9 | polled source-actuation paths (PB8, PB14/PB15); no BT-driven pin |
| `CA-38` | VERIFIED_STATIC | 41 | PB14/PB15 poll → `G0[0]` toggle 1↔3 + `FUN_0800a0c0` |
| `CA-40` | INFERRED | 17 | clock tree 72 MHz / PCLK1 36 MHz / TIM2 72 MHz (high) |
| `CA-41` | VERIFIED_STATIC | 21 | TIM2 init PSC 0xE0F, ARR 0x14, UIE, IRQ28 |
| `CA-42` | VERIFIED_STATIC | 46 | TIM2 ISR counters/bookkeeping and PB8 debounce |
| `CA-43` | INFERRED | 36 | no runtime 15–30 s tick carrier; all tick consumers bounded (high) |
| `CA-44` | VERIFIED_STATIC | 24 | SysTick never interrupt-enabled; one-shot delays only |
| `CA-45` | INFERRED | 9 | 15–30 s pause-restore has no STM32 runtime timer carrier (high) |
| `CA-46` | VERIFIED_STATIC | 43 | boot-only USART2 handshake 0x2000002c > 3500 (~18.4 s) |
| `CA-50` | VERIFIED_STATIC | 15 | AT+ strings and USART1 TX path |
| `CA-51` | VERIFIED_STATIC | 4 | `FUN_080087fc` callers (host/peer command handlers) |
| `CA-52` | VERIFIED_STATIC | 18 | `FUN_08007f20` USART1 emit + tick timeout semantics |
| `CA-90` | UNKNOWN | 4 | interface role names / token scan |
| `CA-91` | UNKNOWN | 0 | electrical wiring and external inputs |
| `CA-92` | UNKNOWN | 0 | origin of the 15–30 s pause-restore delay |

## 11. Notes for the synthesis (`t_ba014594`) and reviewer (`t_95c9da2b`)

These are evidence-level implications from Catalogue A only; the final locus conclusion belongs to synthesis.

1. **Channel-6 command reachability (CA-19, medium):** the STM32 does not treat USART3 as read-only telemetry. If PB11 is driven by the external module, that module has a digital command path to `G0[0]` + source actuation (A1/sub2). This contradicts any "ATS2825/external module is excluded from the digital control path" premise (rubric §7.4 A2). Conversely, no autonomous STM32 playback→source rule was found: every source-changing path in this catalogue is trigger-driven — USART2 frame (`G0[2]` + ready flags), host/USB/USART1/USART3 7-byte frame (`FUN_0800aaa4`), PB8 held key, PB14/PB15 event, or AT+ commands invoked by host/peer handlers.
2. **No STM32 timer carrier for 15–30 s (CA-43/45, high):** the only 15–30 s threshold is the boot-only USART2 handshake (18.4 s, CA-46); runtime timeouts cap at 10.5 s (CA-52/43). SysTick is never periodic. Main-loop counters are workload-dependent.
3. **EXTI is dead in this image (CA-33, high):** GPIO edge inputs are not delivered by EXTI; all GPIO handling is polled (CA-34/36/38). `EXTI9_5` contains a G0[0] check but its IRQ is never enabled.
4. **`G0[2]` bit1 has no in-image decision consumer (CA-23):** written only by USART2 ISR and EEPROM restore; no branch tests bit1. It is not unread: the 8-byte G0 block is forwarded in the USART2 group-9 payload (`0x080099a0`, `p3=0`) and in an A2 reply on USART1 (`0x0800858c`), so it is observable over those links, not usable as an in-code readback of "peer status".
5. **AT+ is USART1 outbound, host-triggered (CA-50/51/52):** token scan finds no `ATS2825`/`Bluetooth` string; `DSP` only as UI strings `DSP Audio` / `DSP Processer`. Role naming remains UNKNOWN (CA-90).
6. **Points where a plausible reading of earlier notes would be wrong**: (a) "USART3 RX has no consumer" — false (CA-11, CA-16, CA-19); (b) "EXTI handlers participate in source logic" — they cannot execute (CA-33); (c) "SysTick provides a 1 ms tick" — only one-shot busy delays, TICKINT never set (CA-44); (d) "G0[2] is a peer-status flag read by logic" — bit1 is written and forwarded, never tested by a branch (CA-22/23); (e) "AT+ strings imply the BT module" — AT+ goes out USART1 while USART3 is an independent RX channel (CA-07/50), so device naming is unresolved.
7. **Hotspot warning:** `FUN_08006bc4` (`0x08006bc4..0x08006fa8`) writes G0 bytes (incl. `0x200019da` at `0x08006e90/0x08006f6c`) and `0x200001bf/c0`; it overlaps Catalogue B's EEPROM-restore territory. Treat its G0 writes as Catalogue B's evidence and only the `0x200019da` closure as shared boundary (CA-22).
8. **Cross-catalogue conflict — resolved (report §3 A1):** Catalogue B `CB-I03` (tag-6 frames do not actuate G0/PB9/USART2) was adjudicated against CA-19; the synthesis report §3 adopts the collector channel-independence finding (both `55/DD` and `77/EE` frame forms reach the `A1` handlers regardless of tag), marks `CB-I03` superseded with the corrected record text, and amends `CB-E03..E06`/`CB-I02`/`md §5.1/§12`. `verify_bt_catalogue_b.py` now asserts the corrected record claims.

## 12. Proposed hardware verification (UNEXECUTED — for synthesis/bench)

No hardware was used. If a bench test is approved, the following observation points follow directly from the verified loci:

- Logic analyzer / UART decode at **57600 8-N1** (baud argument `0xE100` = 57600, BRR computed from PCLK; framing = 8 data bits, no parity, 1 stop bit; CA-07) on:
  - USART3 PB10/PB11 — capture during BT playback → pause → 15–30 s restore; check for `55 55 55 DD A1 02 b2 b3 b4 XOR A5` (CA-19) or any frame at the pause edge;
  - USART1 PA9/PA10 — outbound AT+ strings (CA-50) and replies; correlate AT+ bursts with host commands (CA-51);
  - USART2 PA2/PA3 — group-4/group-9 frames and the 17-byte `0x7F` frames (CA-12, CA-18);
- GPIO channels: **PB9** (mode indicator driven by `FUN_0800a0c0`, CA-18), **PB8** (CA-36), **PB14/PB15** (CA-38), **PB4/PC15** (boot handshake toggles, CA-46), **PA1** (unreachable EXTI1 loop, CA-30);
- Capture from power-on: expect the boot handshake burst on USART2 and the 3×`0x7F`/peer-ready `0x5A` exchange (CA-12, CA-46) before main starts;
- A trigger on the `PB9` change during pause would indicate the MCU executed a source actuation (`FUN_0800a0c0`), and the same capture shows which input preceded it (USART3 frame, PB8, PB14/PB15, or USART2 frame).
- Falsifiers recorded per record: e.g. CA-19 (no `55 55 55 DD A1 02` frame on PB11 during playback), CA-38 (PB14/PB15 not transitioning near pause), CA-45/CA-46 (no external frame and no MCU timer activity in the 15–30 s window), CA-33 (no EXTI ISR breakpoint hit, e.g. `0x080061e0`).

## 13. Re-run the verification

```bash
cd <repo root>
python3 python-zac009/tools/verify_bt_catalogue_a.py
python3 python-zac009/tools/verify_bt_catalogue_a.py --tokens
```

Expected (current pinned inputs): `records: 44  verified anchors: 900  listing anchors: 593` then `OK: 900 Catalogue A anchor/contract checks verified`. Any change in the pinned sha256s, listing rows, literals, vectors or closure sets fails the run with the exact mismatching anchor.
