# ZAC-009 input-source analysis — Track B evidence (static-only)

Kanban: `t_38abbd70` (motion `t_05b803df`, action item 2/4).
Scope: classify and cite the **remaining** input-source candidates — USART3
(`FUN_08009ab8`, `FUN_08009a90`, `FUN_08009e64`, `FUN_08009d1c`), corrected
caller edges, `DAT_` resolution, dead-code/closure checks, and the
bad-instruction decompilation flags — using only the committed static
evidence. No hardware was connected, no USB/UART/HID command was issued, no
firmware/EEPROM write, no fuzzing, no reset/preset action.

Track A (`python-zac009/docs/input-source-track-a-evidence.md`) owns the G0/G1/G2,
50-byte blob, A1/A2 dispatch and USART1 handler citations. This file does not
re-derive those; it cites USART1/USART2 only where needed to bound the USART3
or collector claim. Synthesis is task `t_c9ea2422`.

## Evidence pins and citation schema

Every row in `python-zac009/docs/input-source-track-b-citations.csv` is checked
by `python-zac009/tools/verify_track_b_citations.py` (`--check`):

- `listing` rows are pinned by `sha256(verified-run/evidence/listing.tsv) = 1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819` [P-01], 15,706 lines, md5 `6d06a791b563bf010f8f73779cb587e0`.
- `flash` values are pinned by `sha256(verified-run/input/flash_64k.bin) = 97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386` [P-02].
- function table is pinned by `sha256(verified-run/evidence/ghidra_functions.csv) = 3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297` [P-03].
- decompiled files cited below are pinned individually in the tool (`sha256` per file); the two critical ones are [P-04] `0800569c.c` and [P-05] `08007d78.c`.
- Every claim row carries `VERIFIED_STATIC`, `HYPOTHESIS` or `UNKNOWN` in its `label` column. All rows in this file are `VERIFIED_STATIC` observations; the ranked interpretations below are explicitly `HYPOTHESIS` and their component source names are `UNKNOWN-name`.
- Every instruction citation gives the exact `listing.tsv` line and address, the enclosing function (with a separate `corrected enclosing` note where the listing function column is stale), the exact instruction text, and the symbol/ref expectation checked against the listing.
- Every `DAT_` citation is resolved to a flash literal address/value read from `flash_64k.bin`; strings are cited by flash offsets; vectors are cited as raw 4-byte little-endian words.
- Evidence tree used: `verified-run/evidence` only. `report/evidence/listing.tsv` and `report/evidence2/listing.tsv` differ in line count/md5 (15,652 and 15,706 lines; md5 `ee9a8038da61c8bd6438f321363982ac` and `4258be42bbbe3f490d52a1a36403f59e`) and are not used as the primary source.

Result label: every source-name below is **UNKNOWN-name** unless explicitly
marked as a verified register address. `G0[0]=0x02` is **not** called
Bluetooth and `G0[0]=0x04` is **not** called RCA — the backlog forbids promoting
the bench correlation to an official mapping, and nothing in the static
evidence verifies those names.

---

## 1. USART3 functional slice (statically verified)

### 1.1 Initialization chain

`FUN_08009ab8` is the peripheral bring-up function invoked from
`FUN_08008cc4` (app init) at address `08008e68` [I-01]; it is not an orphan.
Its opening sequence is the peripheral clock/GPIO setup for USART1, USART2,
USART3 and the GPIO ports used by them [I-02]–[I-10], using the literals
`0x40010800` (GPIOA) [L-02], `0x40010C00` (GPIOB) [L-03], `0x40013800`
(USART1) [L-04], `0x40004400` (USART2) [L-05] and `0x40004800` (USART3)
[L-06] loaded into registers at `08009acc`/`08009aea`/`08009b46`/`08009b52`/
`08009b5e`.

The shared init helper `FUN_08009da0(base, cfg)` writes:

- `+0x10` preserved 0xcfff, `+0x0c` with mask `0xe9f3`, `+0x14` preserved 0xfcff
  [D-01]–[D-05];
- the special case `base == DAT_08009e58` where the literal resolves to
  `0x40013800` (USART1) [L-08], which selects the USART1 clock path [D-06];
- integer/fractional divider math `(clock * 0x19) / (div << 1 or << 2)` and the
  fractional term `( (div % 100) * 8 + 0x32 ) / 100 & 7` [D-07]–[D-09],
  stored into `+8` as `uVar1 | (uVar2 / 100 << 4)` [D-10];
- call sites pass `0x40013800`/`0x40004400`/`0x40004800` [I-16], [I-18], [I-20].
  One config word in the caller is `0xe100` (decimal 57600) [I-13] and the bit mask is `0x0009`/
  `0x000c`-style control; do not turn that into a proven baud on a physical pin without the
  clock tree, but it is a static configuration constant for all three USARTs [I-11]–[I-14].

The caller then enables each USART receiver interrupt with the 0x525 flag
descriptor (register selector bits 5..7 = 1 → CR1, low five bits = 5 → bit 5
RXNEIE) [I-21]–[I-24]; `FUN_08009d6a` selects `+0xc` (CR1) for selector 1,
`+0x10` (CR2) for selector 2, else `+0x14` (CR3), and masks the bit as
`1 << (sel & 0x1f)` [I-97]–[I-101]; `FUN_08009d04`
sets `UE` bit `0x2000` [I-95]–[I-96]; three `FUN_080079cc` calls enable NVIC
IRQ 37, 38, 39 [I-28]–[I-33]. The vector table independently confirms the IRQ
assignments: IRQ37 `0x080050d4` → `0x08009c05`, IRQ38 `0x080050d8` →
`0x08009c31`, IRQ39 `0x080050dc` → `0x08009cd9` (Thumb bit set) [V-01]–[V-03].

**Conclusion:** `0x40004800` is statically proven to be a third USART
instance (USART3) parallel to USART1/USART2; its RX vector is the function at
`0x08009cd8` and its interrupt is NVIC IRQ39. No external device name is
implied by the initialization itself (UNKNOWN-name).

### 1.2 USART3 receive handler (tag 6)

The IRQ39 handler is `FUN_08009cd8` [I-40]. Listing and decompilation agree:

- base literal `0x08009d00 = 0x40004800` [L-07], loaded at `08009cda` [I-41];
- it probes flag descriptor `0x525` through `FUN_08009d2a` [I-42], [I-43];
- when no RXNE it returns [I-44]–[I-49];
- when RXNE it reads DR through `FUN_08009e5c`, then calls the shared frame
  collector `FUN_08007d78(byte, 6)` [I-45]–[I-48]; decompiled line evidence
  [D-17]–[D-19].

`FUN_08009c04` is the same shape for USART1 with tag `2` [D-20], and the
handler at `08009cd8` is the only statically present USART3 RX path. So the
byte stream arriving on `0x40004800` is tagged **6** when it reaches the
collector.

### 1.3 USART3 transmit primitive and its callers (corrected edges)

`FUN_08009a90(byte)` is the byte transmit helper:

1. loads `DAT_08009ab4` → literal `0x08009ab4 = 0x40004800` [L-01], [I-57];
2. writes the byte to `+4` (DR) via `FUN_08009e64`, whose decompiled expression
   masks to the low 9 bits `(param_2 << 0x17) >> 0x17` [D-11], [D-12], [D-15],
   [I-58], [I-59];
3. polls status bit `0x40` (TC) by calling `FUN_08009d1c(base, 0x40)` until
   nonzero [D-13], [D-16], [I-60]–[I-62];
4. performs a nested delay (100 outer iterations, inner count 10) [D-14],
   [I-63], then tail-jumps `b.w 0x08006168` [I-64]. `08006168` has no
   decompiled file in `verified-run/evidence/decompiled/` and is only a delay
   tail; this is an evidence gap, not a blocker for the USART3 identity.

The important correction is **caller edges and enclosing functions**. The
listing's function column misattributes several rows to `0800569c` or leaves
it blank; the actual functions are:

| call / row | enclosing function (corrected) | evidence |
|---|---|---|
| `08009a90` called at `08005792`, `080057d0` | **08005750** (entry `08005750 push {r4..r10,lr}`), not `0800569c` | [I-70], [I-71], [I-72] |
| delay tail at `080057e2` (`0x6e`) | **08005750** | [I-73] |
| `080058c4` called at `08005836`, `08005892` | **080057f0** (unlisted function; listing function col blank), not `0800569c` | [I-74], [I-75], [I-76] |
| `08009a90` called inside real function `080058c4` at `080058e2`, `08005954` | **080058c4** | [I-77]–[I-80] |

`ghidra_functions.csv` corroborates the boundary problem: row
`0800569c,FUN_0800569c,152,...` has a 152-byte body and calls `080056e0`
(an interior address), while `08005750` and `080057f0` have **no rows**; row
`080058c4,FUN_080058c4,158,...` lists callers `08005836 08005892` that are
inside the unlisted `080057f0` block. Therefore any citation of the
`0800569c`/`08005750`/`080057f0` region must use the corrected enclosing
functions above, never the bare listing label.

**Dead branch discovered by closure:** the `08007d78` collector state byte
`state+0x12` (`0x20000170`) is written only at `08007d88` [I-52], [X-01], from
the `param_2` tag of the three call sites. Those three call sites pass exactly:

- tag `0` at `080061b6` [I-201], [D-52] — but `08006198` has **zero** callers
  (no `bl`/`b` target in `listing.tsv`, no ghidra callers, no flash pointer)
  [I-200], [I-202], [I-203];
- tag `2` at `08009c24` (USART1 handler) [D-20];
- tag `6` at `08009cf8` (USART3 handler) [D-19].

Consequently source tags `3`, `4`, `5` are never written; the response
branch at `080098b0` → `b.w 080057f0` [I-84]–[I-85] is **statically dead**
for reachable inputs, and `state+0x12` can only hold `2` or `6` (or `0` if
the unreachable PMA feeder were invoked). This is the key new result from the
closure check; it rules out the unlisted `080057f0` block as a live source
path.

### 1.4 Response dispatch selects USART3 for tag 6

The response-builder `FUN_0800982c` reads the collector tag at `08009888`
[I-81], [D-37] and branches:

- tag `0` → USB sender via `08009fdc` [I-82], [I-83];
- tags `3`, `4`, `5` → `080057f0` (dead branch) [I-85], [I-88B]–[I-88D];
- tag `6` → `08005750`, the USART3 chunk sender [I-86], [I-87], [I-88E];
- all other tags (including `2`) → default path through `08009a04` at
  `080098d2`, which is the USART1 TX helper because its literal is
  `0x08009a20 = 0x40013800` [I-88], [I-88F], [I-89], [I-90], [L-09].

Thus USART3 is not just an unconnected UART: its receive bytes feed the same
frame collector as USART1, and when the collected source tag is 6 the
response path explicitly transmits the reply back out of USART3 via
`08005750`/`080058c4` → `FUN_08009a90`. The response frame construction
includes header bytes `0x77 ... 0xee` in `FUN_0800982c` [D-35], [D-36]; the
same buffer geometry feeds the base pointers `0x20000592` [L-18] and
`0x2000015e` [L-19]. The tag-6 sender calls `FUN_08009a90` in the 0x30-byte
loop [D-33], [D-34]; note that this function's decompilation is unreliable
(see §5).

---

## 2. Shared frame collector and source lock

`FUN_08007d78(byte, tag)` operates on the collector state at `0x2000015e`
[L-13], [L-17]. Its relevant state fields are:

| field | address | meaning (static observation) | citations |
|---|---|---|---|
| lock / complete flag | `state+8 = 0x20000166` | gate: if `==1` and new tag differs, drop byte; set by non-USART1 tag after valid frame | [D-21], [D-29], [I-50], [I-54], [X-01] |
| current source tag | `state+0x12 = 0x20000170` | written from call tag; only writer `08007d88` | [D-22], [I-51], [I-52], [X-01] |
| ready / complete flag | `state+9 = 0x20000167` | set on USART1 valid frame / after DD-type sequence | [D-28], [I-53], [I-55] |
| sync counters | `state+7`, `state+0x1c` | 0x77/0x55/0xee/0xdd frame-sync counters | [D-23]–[D-26] |
| payload buffers | `DAT_08007e6c→0x200007d2` (DD 7-byte), `DAT_08007e70→0x200003f2` (EE request) | [L-14], [L-15] |

Behavior verified from decompiled lines 15–96: when `state+8 == 1` and the
incoming tag differs, the function returns immediately (`return;`) before
reaching the tag write [D-21]; otherwise it writes the tag [D-22]. When a
complete frame is assembled and the tag is **not** 2 it sets `state+8=1`
(lock) [D-29]/[I-54]; when tag is 2 it sets `state+9=1` instead [D-28]/[I-55].
The 0xdd path with a 7-byte buffer ending `0xa5` sets `state+0x11=1` and
`state+9=1` [D-27], [D-28]. This means:

- USART3 traffic is the only reachable **non-USART1** tag (`6`) that can set
  the collector lock;
- once locked by tag 6, a different tag is dropped until unlock, and all
  subsequent responses use the tag-6 path → USART3.

This is a statically verified **channel arbitration/lock mechanism**. It is
not yet a proof of audio source selection; the protocol role of USART3
(service port, expansion, wireless module, or debug) is UNKNOWN-name.

Frame sync bytes appear in the collector as `0x77`, `0x55`, `0xee`, `0xdd`
and the 0xa5 terminator check [D-23]–[D-27]. No full USART3 request payload
can be derived from this function alone; the only statically established
synchronization bytes are those listed here. Do not fuzz them on hardware.

---

## 3. Other candidates checked and classified

### 3.1 Local keys PB15/PB14 → G0[0] (write path) and PB9 (mode output)

- `FUN_0800720c` scans GPIOB IDR twice 20 ms apart [I-130]–[I-133], reading
  `0x40010C00` [L-22], and masks the raw value `& 0xc000` (PB15/PB14)
  [I-134], [D-54].
- `FUN_08007090` decodes keys; state base literal `0x080071e8 = 0x20000202`
  [L-21] loaded at `0800709a` [I-136]; the value `0x8000` branch toggles
  G0[0] between `1` and `3` depending on the current value read at
  `0x200019d8` [I-137]–[I-140].
- The same handler immediately persists `G0` to EEPROM offset `0x390`, length
  `8` (`strh` path) [I-141], [I-142], [D-55], calls the mode apply helper
  `FUN_0800a0c0` [I-143], [D-56], and stores the applied shadow at
  `0x20000003` [I-144].
- Key `0x4000` writes the preset index `0x2000020c` [I-145], [L-28] and reads
  it [I-146].
- `FUN_0800a0c0` uses GPIOB base `0x40010C00` [L-24], mask `0x200` (PB9)
  [I-181], compares mode with 6 [I-182], and dispatches via a TBB table
  [I-183]; mode 2 calls `FUN_080066a8` (BSRR, set PB9) [I-184], [I-186],
  [I-188]; other reachable modes call `FUN_080066a4` (BRR, clear PB9)
  [I-185], [I-187]. So **PB9 is a mode/drive-only output** in the static
  evidence; whether PB9 also gates an audio path is unknown.

Classification: this is a **local control-state writer to G0[0]**, not a
proof of audio input selection. It is a candidate for a "source/mode" byte
because it writes the same byte the panel A1/09/02 writes and persists, but
the source-name semantics of values 1 and 3 are UNKNOWN-name.

### 3.2 Local preset/index path — not source selection

The main loop (`FUN_0800c1ec`) reads the key shadow and state via its
branches; the cited evidence is: main reads `0x2000020c` and `0x2000022f`
[I-157], [I-158], [I-159], calls the preset loader `FUN_08007370` at
`0800c3dc` [I-147], [D-60], and resets the preset index to 0 after loading
[I-158]. The preset index literal is `0x2000020c` [L-28]. The preset loader
`FUN_08007250` also reads `0x2000020c` and G0[0] for display/LED state
(cited indirectly by [I-153]); the literal `0x08007340` is the key/LED
shadow `0x200001b9` [L-29], and `0x08007344` is the mix/preset field
`0x2000022f` [L-30]. No write to G0[0] exists in this path; it is
**preset/EQ selection**, not input source.

### 3.3 PC13 polling input — excluded

The main loop reads GPIOC via literal `0x40011000` [L-23], [I-148], calls
`FUN_08006690` [I-149], then maintains two counters at `0x2000000c` and
`0x2000000a`: high branch `0800c386` reads `0x2000000c`, increments/clamps
[I-150], [I-151], [I-151B], clears the other [I-152]; low branch clears
`0x2000000c` [I-154], reads/increments/clamps `0x2000000a` [I-155], [I-156],
[I-156B]. Its only action is calling `FUN_08007250` [I-153]. Full closure of
`0x2000000a`/`0x2000000c` shows app references only inside `FUN_0800c1ec`
plus bootloader addresses (see [X-03], [X-04]) even though the bootloader
also contains the same code. **Conclusion:** PC13 is a debounced GPIO
input driving LED/preset function only; it does not write G0/G1/G2 or the
collector, and is not an input-source selector.

### 3.4 External interrupt handlers (EXTI)

Vector words confirm handlers at IRQ6→`080061e0`, IRQ7→`0800628c`,
IRQ8→`08006320`, IRQ10→`0800638c`, IRQ23→`080063f8`,
IRQ40→`0800624c` [V-04]–[V-10]. The handler bodies update shared RAM
counters/status (`0x20000036`, `0x2000003c`, `0x2000003e`) and call the
pending-clear helper `08006428`; closure shows no G0/G1/G2 writes and no
calls to `0800a0c0`/`080098ec`/`08009a90`/`0800a1a0` from handlers
`080061e0`, `0800628c`, `08006320`, `0800638c`, `0800624c`
[I-160]–[I-170], [I-172], [I-173], [X-05]–[X-07].

**Exception — EXTI9_5 (`080063f8`, IRQ23):** this is the only EXTI handler that
reads G0[0] (`0x200019d8`) [I-174], [I-175], [D-61], compares it to 2
[I-176], skips if `<= 2` [I-177], and if `> 2` writes `1` to `0x20000024`
[I-178], [D-62], then clears the line [I-179]. The full xref for `0x20000024`
shows writes/reads only in the bootloader region (`08003018`–`0800311a`) and
this app handler write at `08006410` [X-08]; **no application consumer** was
found. Interpretation: a PA5/EXTI9_5 edge performs a bootloader-shared
action conditioned on G0[0] > 2; it is a weak, indirect input-source/mode
candidate, not a source selector by itself.

### 3.5 I2C bit-bang — EEPROM only (excluded)

Static evidence for the only I2C-like bit-bang path in this region:

- `FUN_080067e0` sends byte `0xa0` [I-190], [D-63], invoking
  `FUN_08006a68` [I-191]; `FUN_080069a0` sends `0xa1` [I-192], [D-64],
  invoking `FUN_08006a68` [I-193]. `0xa0`/`0xa1` are the 8-bit write/read
  address forms of the 7-bit `0x50` target (standard EEPROM pair).
- The bit-bang helper `FUN_08006aa4` works on GPIOB: literal at `0x08006ad8`
  resolves to `0x40010C10` (ODR) [I-196], and the routine toggles bits 0x80
  and 0x40 (PB7/PB6 mask pattern) [I-195]; it also reads IDR via
  `0x40010C08` [I-194].
- Reads/writes of `0x40010C08`/`0x40010C10`/`0x40010C14` are all in this
  GPIO bit-bang path; the EEPROM offset constants elsewhere are the known
  G0/G1/G2/50-byte blob (`0x355`/`0x390`/`0x398`/`0x3A0`).
- No static reference to an I2C controller peripheral (`0x40005400` etc.)
  was found in the scanned listing (the helper is software GPIO, not the
  MCU I2C block), and no device address other than the EEPROM `0x50` pair
  appears in this path.

Conclusion: the I2C path is EEPROM storage access (`G0/G1/G2` and the 50-byte
blob), not an audio input/source control path (HYPOTHESIS: EEPROM is the
only I2C target in this firmware region; UNKNOWN whether another target is
bit-banged elsewhere).

### 3.6 A1 field3 0x41/0x42 → AT command helper (USART1 TX; statically fails)

The panel command parser `FUN_0800a1a0` handles field3 `0x41` and `0x42` by
calling `FUN_080087fc` [I-110], [I-112], with argument pointers [I-111],
[I-120], [I-121]. The helper transmits byte strings on **USART1** via
`FUN_08009a24`, whose base literal `0x08009a48 = 0x40013800` [L-10], [I-115],
[I-119]; the AT driver core `FUN_08007f20` sends bytes through that helper
[D-40] and uses the echo compare `FUN_08005192` [D-41], [I-118].

The literal strings in flash are:

- `0x08008015`: `"DSP Audio\0"` [S-13], referenced by `0x0800aa3c = 0x08008015` [L-26]
- `0x08008964`: `"AT+\n"`, `0x0800896c`: `"a"`? [S-01], [S-02], `0x08008970`: `"+++"` [S-03], `0x08008974`: `"+ok\0"` [S-04]
- `0x08008978`: `"AT+RELD\n"` [S-05]
- `0x08008990`: `"AT+FASSID\n"` [S-06]
- `0x0800899c`: `"AT+ENTM\n"` [S-07]
- `0x080089ac`: `"AT+FASSID=\0"` [S-08]; `0x080089b8`: `"-"` [S-09]; `0x080089bc`: `"\n"` [S-10]
- `0x080089c0`: `"AT+FTCPTO=300\n"` [S-11]
- `0x080089d0`: `"AT+FMAXSK=1\n"` [S-12]

`FUN_080087fc` calls `FUN_08007f20` for each of these strings [D-45]–[D-51];
`FUN_08007f20` starts with `FUN_08005156(DAT_08007fd4, 0x50)` i.e.
`memset(0x20000732, 0, 0x50)` [I-116], [D-39], [L-16]. The pointer
`DAT_08007fd4` is the only flash word resolving to `0x20000732` [L-16], and
its only listing xrefs are the memset and the comparison SCRATCH read inside
`FUN_08007f20` [X-02]:

- `08007f36` loads the buffer address [I-117], [D-43];
- `08007f8c` performs `memcmp` at `buf + running_index` [I-118], [D-41];
- no instruction anywhere writes a response byte into `0x20000732`.

Therefore the AT echo comparison can never match: `state+0xf` (the AT/M
success flag, same struct field used by `0800a75e` [I-113]) is only set by
the inline `FUN_08007f20` success path that compares this zero-filled
buffer; the A1 0x41 branch will not reach an "AT ready" outcome statically.
The helper does however **transmit** the literal sequences on USART1 when
called (bytes written before comparison), and the same helper sends
`AT+FASSID=...`/`AT+ENTM` strings [D-47]–[D-51]. This is evidence of a
command-config attempt for an external serial device (candidate name
"ESP/AT module" would be **UNKNOWN-name** — `AT+RELD`, `AT+FASSID`,
`AT+ENTM`, `AT+FTCPTO`, `AT+FMAXSK` are consistent with a Wi-Fi/network
module, but no device identity is statically proven). It is **not** an audio
input-source selector and is statically dead as a successful handshake due
to the unwritten echo buffer.

### 3.7 Unreachable USB PMA feeder (tag 0)

`FUN_08006198` reads 0x40 bytes from USB PMA `0x40006000` via `FUN_08007ba0`
[I-202], [D-53], calls USB helper `FUN_08008b0c` [I-203], and feeds those
bytes to the collector with tag `0` [I-201], [D-52]. It has no callers in
`ghidra_functions.csv` and no `bl`/`b` reference anywhere in `listing.tsv`
[I-200]; likewise no flash literal points to `08006198`. Since the response
dispatch tag-0 path [I-83] tail-calls a USB sender, this is a complete but
**statically unreachable** USB-source branch. It is not a reachable input
source unless the missing caller is supplied by an unmapped path (no such
path found statically).

---

## 4. Bad-instruction decompilation and evidence corrections

`decompiled/0800569c.c` is flagged unreliable:

- line 2: `/* WARNING: Control flow encountered bad instruction data */` [D-30]
- line 60: `/* WARNING: Bad instruction - Truncating control flow here */` [D-31]
- line 61: `halt_baddata();` [D-32]

The same file contains code that actually belongs to the unlisted function
`08005750`: the loop `FUN_08009a90(*(undefined *)(unaff_r6 + uVar5))` and
`while (uVar5 < 0x30)` [D-33], [D-34]. Ghidra's boundary table has a
152-byte body for `0800569c` and no entries for `08005750`/`080057f0`; the
`0800569c` row even lists `080056e0` as a callee although that address is
interior. Parsing the decompiled control flow of `0800569c.c` across the
`08005750`/`080057f0` boundary is unsound. The report must cite the listing
addresses for those blocks and mark any decompiled-only inference as
HYPOTHESIS.

`decompiled/0800982c.c` shows the same merge: its line 147 contains
`FUN_080058c4(0x14, DAT_080058bc)` [D-38], which belongs to the tail-call
targets `08005750`/`080057f0`, although the listing dispatch at `080098bc`
and `080098cc` uses `b.w` tail branches [I-85], [I-87]. Use only the
header/response-size/tag-read parts of `0800982c.c` for claims; do not rely
on its inlined branch body.

Additional conformance notes:

- `08006168` is the tail delay target of `08009a90` [I-64] with no
  decompiled file; treated as an unresolved helper, not a source.
- `0800982c` has a `ghidra_functions.csv` row (400-byte body, 15 callers,
  callees including `08009a04`); the merge defect above is confined to its
  inlined tail-call bodies for `08005750`/`080057f0`, not to its entry row.
- `08009a04`/`08009a24`/`08009a70` are all `FUN_08009e64`-based TX helpers
  for USART1; `08009a4c` is the USART2 analog. The base literals for
  `08009a04`, `08009a24`, `08009a4c`, `08009a70` are `0x40013800`,
  `0x40013800`, `0x40004400`, `0x40013800` [L-09]–[L-12], verified at
  `08009a06`, `08009a26`, `08009a4e`, `08009a72` [I-89], [I-91], [I-92],
  [I-119].

---

## 5. Ranked hypotheses (with rank and rationale)

Bench correlations are **not** promoted here. Every name below is UNKNOWN.

| rank | hypothesis | supporting static evidence | why this rank | label |
|---|---|---|---|---|
| 1 | **USART3 (`0x40004800`) is a second serial request/control input channel (source tag 6) that participates in the shared collector and can lock the current source; when it does, replies are sent back on USART3.** | Init [I-01]–[I-33], TX primitive [I-56]–[I-69], RX handler [I-40]–[I-49], tag writer [I-52], dispatch [I-81]–[I-88F], response sender [I-71]–[I-80]; tag closure [X-01]; vector IRQ39 [V-03]; only reachable non-USART1 tag | Strongest static chain of a real input path that can influence collector lock and response routing; does **not** prove audio-source selection or any commercial name | HYPOTHESIS (mechanism VERIFIED_STATIC; name UNKNOWN-name) |
| 2 | **G0[0] (`0x200019D8`, persisted at EEPROM `0x390`) is the user-facing mode/source selector byte, writable by panel `A1/09/02` and by local key `08007090` (PB15/PB14), applied through `FUN_0800a0c0` with PB9 as mode 2 indicator.** | G0 key write/persist [I-137]–[I-146], [D-55]–[D-58], [L-28], [L-21]; PB9 dispatch [I-180]–[I-188]; Track A covers panel write/read; preset path is separate [I-147]–[I-159] | Very strong static storage/control chain, but semantics (mode vs source) and all value names remain UNKNOWN; PB9 indicates output/mode path, not input name | HYPOTHESIS (control byte VERIFIED_STATIC; semantics UNKNOWN-name) |
| 3 | **EXTI9_5 on PA5 is an external event input that, when G0[0] > 2, sets a bootloader-shared flag `0x20000024`; possible factory/test/mode escape, not a source switch.** | [I-174]–[I-179], [D-61], [D-62], xref [X-08] | Only EXTI handler touching G0; no app consumer of the flag; bootloader-only consumers; narrow `>2` condition | HYPOTHESIS (weak) |
| 4 | **A1 field3 `0x41`/`0x42` attempts AT configuration of an external serial device on USART1 (`DSP Audio`, AT commands); statically cannot succeed because its echo buffer `0x20000732` is memset but never written.** | [I-110]–[I-121], [S-01]–[S-13], [D-39]–[D-51], [X-02] | Real code path and strings, but provably dead handshake; no source-selection link | HYPOTHESIS (device identity UNKNOWN-name; dead-hole VERIFIED_STATIC) |
| 5 | **I2C bit-bang is EEPROM (`0x50`) only; PC13 poll is LED/preset only; tags 3/4/5 and USB tag 0 are unreachable.** | [I-190]–[I-203], [D-63]–[D-66], [D-52]–[D-53], [I-148]–[I-156], [X-03], [X-04] | Excluded by address/xref closure; negative evidence is strong | HYPOTHESIS / excluded candidate |

### Candidate commands / payloads (static-derived, **not sent**)

No complete USART3 request frame is statically demonstrable beyond the
collector synchronization bytes and the USART3 channel tag semantics:

- Frame sync/collector bytes observed in `FUN_08007d78`: `0x77` (counted),
  `0x55` (counted), `0xee` (transition after 3×0x77), `0xdd` (transition
  after 3×0x55), 7-byte DD payload check `0xa5` [D-23]–[D-27]; response
  header literal bytes `0x77`, `0xee` in `FUN_0800982c` [D-35], [D-36].
  These are **parser constants**, not a tested command.
- AT strings are **USART1 transmit-only** literals [S-01]–[S-13]; they are not
  candidate USART3 payloads and must not be transmitted to the amp in this
  track.
- Do **not** run blind fuzzing or connect a USB/UART adapter. There is no
  static basis for a candidate source-selection write payload; the only
  write paths found are G0[0] via local key/panel A1/09/02 (Track A) and
  EEPROM persistence (`0x390`), both forbidden for this evidence task.

### Safe hardware verification procedure (proposal only; no hardware used)

1. Stop all writes: do not send A1/09/02, do not press keys, do not write
   EEPROM. Take a full EEPROM backup according to the backlog protocol before
   any later step.
2. Passive logic-analyzer capture only: attach high-impedance probes to
   USART3 base device pins (TX/RX/ground), USART1 TX/RX, USART2 TX/RX, PB9,
   PB14/PB15, PC13, PA5 (EXTI9_5), and I2C PB6/PB7. Do not drive any line.
3. Power-cycle and capture boot traffic on USART3 (IRQ39 handler `08009cd8`
   path) and USART1; correlate first bytes with collector sync `0x77`/`0x55`/
   `0xee`/`0xdd` and with `state+0x12` tag 2 vs 6 behavior. A valid USART3
   frame should be the only reachable non-USART1 input that sets collector
   lock `state+8`.
4. Read-only status: use `dsp.source.read_raw()` / `dsp.source.get_status()`
   per backlog; do not expose a source write API while HV-IS-02/HV-IS-03
   are open.
5. One write per step only after separate approval, with ACK/echo/XOR/
   readback/diff, prepared rollback, no retry, no factory reset, no firmware
   flash, no direct EEPROM write. Bluetooth/RCA source names are forbidden
   without separate proof; do not assert any source-name mapping.

### Logic analyzer capture points (static signal list)

- USART3: base `0x40004800` (DR at +4, SR at +0, BRR at +8), IRQ39 vector
  `0x080050dc` → `08009cd9`; capture during `FUN_08009cd8` (RX) and
  `FUN_08009a90`/`08005750`/`080058c4` (TX).
- USART1: base `0x40013800`, IRQ37 vector `0x080050d4` → `0x08009c05`;
  AT TX path `08007f20`/`08009a24`.
- USART2: base `0x40004400`, IRQ38 vector `0x080050d8` → `0x08009c31`;
  helper `08009a4c` (USART2 peer transmit).
- PB9: GPIOB `0x40010C00` bit 9 (`0x200`), set/clear helpers `080066a8`
  (BSRR +0x10) and `080066a4` (BRR +0x14) called from `0800a0c0` mode 2 vs
  others.
- PB15/PB14: GPIOB IDR `0x40010C08`, mask `0xc000` in `0800720c`.
- PC13: GPIOC `0x40011000` poll in `0800c1ec` (`0800c37c`) — LED/preset only.
- PA5/EXTI9_5: vector `0x0800509c` → `080063f9`, handler `080063f8` reads
  G0[0] and writes `0x20000024`.
- EEPROM I2C: GPIOB bit-bang, address byte `0xa0`/`0xa1`, bits `0x80`/`0x40`
  on ODR `0x40010C10`; offset points `0x390` (G0/G1/G2) and `0x355` (50-byte
  blob, Track A).

If a logic-analyzer probe point is inaccessible, record that as a bench
constraint; do not substitute destructive probing.

---

## 6. Unknown-name / open questions (must remain UNKNOWN)

1. Commercial/function name of the device on USART3 (UNKNOWN-name); only its
   MCU port base, IRQ, tag 6, and shared collector behavior are VERIFIED_STATIC.
2. Official meaning of G0[0] values (1, 2, 3, 4) — `0x02`/`0x04` bench
   correlation must not be written as Bluetooth/RCA or any name.
3. Whether tag 6 USART3 is an audio input at all, or a control/service port;
   the collector lock mechanism is verified, audio routing is not.
4. Meaning of EXTI9_5 flag `0x20000024`; only bootloader consumers are cited;
   if the bootloader invokes the app handler differently, re-check vectoring.
5. Identity of the AT-target device on USART1; AT strings exist but no device
   name is proven and the handshake is statically failing on the app side due
   to unwritten echo buffer.
6. Missing decompilation for `08006168`; missing `ghidra_functions.csv` rows
   for `08005750`/`080057f0`; decompiler boundary corruption in `0800569c.c`
   and `0800982c.c` are documented defects of the evidence tools, not code
   behavior.

---

## 7. Reproduction

```bash
cd /home/xdien/workspaces/zac009-core-sdk
python3 python-zac009/tools/verify_track_b_citations.py --check
python3 python-zac009/tools/verify_track_b_citations.py --write
```

`--check` validates pins, every citation row, xref closures, bad-decomp
substrings and that this document cites every CSV row. `--write` regenerates
`python-zac009/docs/input-source-track-b-citations.csv`. `--sync-register`
rewrites the appendix below. No command in this workflow touches hardware,
firmware, EEPROM, USB/UART/HID, or any reset/preset state.

## Appendix A — full citation register

<!-- BEGIN CITATION REGISTER -->
| cite | claim | kind | source | locator | enclosing | expected | refs/note | label |
|---|---|---|---|---|---|---|---|---|
| [P-01] | PROV | sha | verified-run/evidence/listing.tsv | sha256 |  | 1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819 | primary listing; 15706 lines; md5 6d06a791b563bf010f8f73779cb587e0 | VERIFIED_STATIC |
| [P-02] | PROV | sha | verified-run/input/flash_64k.bin | sha256 |  | 97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386 | flash image | VERIFIED_STATIC |
| [P-03] | PROV | sha | verified-run/evidence/ghidra_functions.csv | sha256 |  | 3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297 | function table | VERIFIED_STATIC |
| [P-04] | PROV | sha | verified-run/evidence/decompiled/0800569c.c | sha256 |  | aaf4f1ea6aa08e4fddb92ffc98938906b136a56e8e328512ea5c224a39241c36 | bad-instruction decompilation file pinned for warning citations | VERIFIED_STATIC |
| [P-05] | PROV | sha | verified-run/evidence/decompiled/08007d78.c | sha256 |  | 437d52aa57fe1783d089cc938cd70fc4ebcdac18d3d81680c4d8a89704af91a5 | shared frame collector pinned for tag/lock citations | VERIFIED_STATIC |
| [I-01] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 10818; addr 08008e68 | 08008cc4 | bl 0x08009ab8 | app_init calls USART3/peripheral init; refs=08009ab8:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-02] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11940; addr 08009ab8 | 08009ab8 | push {r4,r5,r6,r7,r8,lr} | init entry | VERIFIED_STATIC |
| [I-03] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11946; addr 08009acc | 08009ab8 | ldr r7,[0x08009bf0] | GPIOA base; refs=08009bf0:READ | VERIFIED_STATIC |
| [I-04] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11949; addr 08009ad2 | 08009ab8 | bl 0x0800658c | GPIO config; refs=0800658c:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-05] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11954; addr 08009ae0 | 08009ab8 | bl 0x0800658c | GPIO config; refs=0800658c:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-06] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11957; addr 08009aea | 08009ab8 | ldr r6,[0x08009bf4] | GPIOB base; refs=08009bf4:READ | VERIFIED_STATIC |
| [I-07] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11960; addr 08009af0 | 08009ab8 | bl 0x0800658c | GPIO config; refs=0800658c:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-08] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11969; addr 08009b0a | 08009ab8 | bl 0x0800658c | GPIO config; refs=0800658c:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-09] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11974; addr 08009b18 | 08009ab8 | bl 0x0800658c | GPIO config; refs=0800658c:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-10] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11978; addr 08009b24 | 08009ab8 | bl 0x0800658c | GPIO config; refs=0800658c:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-11] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11984; addr 08009b3a | 08009ab8 | movs r0,#0xc | control bits 0x000c (RE\|TE) into CR1 OR | VERIFIED_STATIC |
| [I-12] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11985; addr 08009b3c | 08009ab8 | strh.w r0,[sp,#0xe] | store 0x000c at param_2+0xa; refs=Stack[-0x22]:WRITE | VERIFIED_STATIC |
| [I-13] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11986; addr 08009b40 | 08009ab8 | mov.w r5,#0xe100 | baud 57600 = 0xE100 | VERIFIED_STATIC |
| [I-14] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11987; addr 08009b44 | 08009ab8 | str r5,[sp,#0x4] | store baud in init struct; refs=Stack[-0x2c]:WRITE | VERIFIED_STATIC |
| [I-15] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11988; addr 08009b46 | 08009ab8 | ldr r6,[0x08009bf8] | USART1 base 0x40013800; refs=08009bf8:READ | VERIFIED_STATIC |
| [I-16] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11991; addr 08009b4c | 08009ab8 | bl 0x08009da0 | init USART1; refs=08009da0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-17] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11993; addr 08009b52 | 08009ab8 | ldr r7,[0x08009bfc] | USART2 base 0x40004400; refs=08009bfc:READ | VERIFIED_STATIC |
| [I-18] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11996; addr 08009b58 | 08009ab8 | bl 0x08009da0 | init USART2; refs=08009da0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-19] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 11998; addr 08009b5e | 08009ab8 | ldr r5,[0x08009c00] | USART3 base 0x40004800; refs=08009c00:READ | VERIFIED_STATIC |
| [I-20] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12001; addr 08009b64 | 08009ab8 | bl 0x08009da0 | init USART3; refs=08009da0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-21] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12002; addr 08009b68 | 08009ab8 | movw r8,#0x525 | flag descriptor 0x525 = CR1 bit5 (RXNEIE) + SR bit5 (RXNE) | VERIFIED_STATIC |
| [I-22] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12006; addr 08009b72 | 08009ab8 | bl 0x08009d6a | set RXNEIE USART1; refs=08009d6a:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-23] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12010; addr 08009b7c | 08009ab8 | bl 0x08009d6a | set RXNEIE USART2; refs=08009d6a:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-24] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12014; addr 08009b86 | 08009ab8 | bl 0x08009d6a | set RXNEIE USART3; refs=08009d6a:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-25] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12017; addr 08009b8e | 08009ab8 | bl 0x08009d04 | enable UE USART1; refs=08009d04:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-26] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12020; addr 08009b96 | 08009ab8 | bl 0x08009d04 | enable UE USART2; refs=08009d04:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-27] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12023; addr 08009b9e | 08009ab8 | bl 0x08009d04 | enable UE USART3; refs=08009d04:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-28] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12024; addr 08009ba2 | 08009ab8 | movs r0,#0x25 | IRQ number 0x25 = 37 (USART1) | VERIFIED_STATIC |
| [I-29] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12030; addr 08009bb6 | 08009ab8 | bl 0x080079cc | NVIC enable IRQ37; refs=080079cc:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-30] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12031; addr 08009bba | 08009ab8 | movs r0,#0x26 | IRQ number 0x26 = 38 (USART2) | VERIFIED_STATIC |
| [I-31] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12037; addr 08009bce | 08009ab8 | bl 0x080079cc | NVIC enable IRQ38; refs=080079cc:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-32] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12038; addr 08009bd2 | 08009ab8 | movs r0,#0x27 | IRQ number 0x27 = 39 (USART3) | VERIFIED_STATIC |
| [I-33] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12044; addr 08009be6 | 08009ab8 | bl 0x080079cc | NVIC enable IRQ39; refs=080079cc:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-40] | US3-RX | instr | verified-run/evidence/listing.tsv | line 12130; addr 08009cd8 | 08009cd8 | push {r4,lr} | USART3 handler entry | VERIFIED_STATIC |
| [I-41] | US3-RX | instr | verified-run/evidence/listing.tsv | line 12131; addr 08009cda | 08009cd8 | ldr r4,[0x08009d00] | USART3 base 0x40004800; refs=08009d00:READ | VERIFIED_STATIC |
| [I-42] | US3-RX | instr | verified-run/evidence/listing.tsv | line 12132; addr 08009cdc | 08009cd8 | movw r1,#0x525 | 0x525 flag descriptor | VERIFIED_STATIC |
| [I-43] | US3-RX | instr | verified-run/evidence/listing.tsv | line 12134; addr 08009ce2 | 08009cd8 | bl 0x08009d2a | probe RXNE; refs=08009d2a:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-44] | US3-RX | instr | verified-run/evidence/listing.tsv | line 12135; addr 08009ce6 | 08009cd8 | cmp r0,#0x0 | branch if no RXNE | VERIFIED_STATIC |
| [I-45] | US3-RX | instr | verified-run/evidence/listing.tsv | line 12138; addr 08009cec | 08009cd8 | bl 0x08009e5c | read DR; refs=08009e5c:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-46] | US3-RX | instr | verified-run/evidence/listing.tsv | line 12139; addr 08009cf0 | 08009cd8 | uxtb r0,r0 | mask byte | VERIFIED_STATIC |
| [I-47] | US3-RX | instr | verified-run/evidence/listing.tsv | line 12141; addr 08009cf6 | 08009cd8 | movs r1,#0x6 | source tag = 6 | VERIFIED_STATIC |
| [I-48] | US3-RX | instr | verified-run/evidence/listing.tsv | line 12142; addr 08009cf8 | 08009cd8 | b.w 0x08007d78 | feed shared collector; refs=08007d78:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-49] | US3-RX | instr | verified-run/evidence/listing.tsv | line 12143; addr 08009cfc | 08009cd8 | pop {r4,pc} | return when no RXNE | VERIFIED_STATIC |
| [I-50] | US3-RX | instr | verified-run/evidence/listing.tsv | line 9319; addr 08007d7c | 08007d78 | ldrb r5,[r2,#0x8] | read lock flag state+8; refs=20000166:READ | VERIFIED_STATIC |
| [I-51] | US3-RX | instr | verified-run/evidence/listing.tsv | line 9322; addr 08007d82 | 08007d78 | ldrb r3,[r2,#0x12] | read current source tag state+0x12; refs=20000170:READ | VERIFIED_STATIC |
| [I-52] | US3-RX | instr | verified-run/evidence/listing.tsv | line 9325; addr 08007d88 | 08007d78 | strb r1,[r2,#0x12] | only writer of source tag state+0x12; refs=20000170:WRITE | VERIFIED_STATIC |
| [I-53] | US3-RX | instr | verified-run/evidence/listing.tsv | line 9351; addr 08007dc2 | 08007d78 | strb r6,[r2,#0x9] | sets ready flag state+9; refs=20000167:WRITE | VERIFIED_STATIC |
| [I-54] | US3-RX | instr | verified-run/evidence/listing.tsv | line 9423; addr 08007e5c | 08007d78 | strb r6,[r2,#0x8] | sets state+8 for non-USART1 tags; refs=20000166:WRITE | VERIFIED_STATIC |
| [I-55] | US3-RX | instr | verified-run/evidence/listing.tsv | line 9426; addr 08007e62 | 08007d78 | strb r6,[r2,#0x9] | sets state+9 for USART1 tag; refs=20000167:WRITE | VERIFIED_STATIC |
| [I-56] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11927; addr 08009a90 | 08009a90 | push {r4,lr} | USART3 TX entry | VERIFIED_STATIC |
| [I-57] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11928; addr 08009a92 | 08009a90 | ldr r4,[0x08009ab4] | USART3 base from literal 0x08009ab4; refs=08009ab4:READ | VERIFIED_STATIC |
| [I-58] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11930; addr 08009a96 | 08009a90 | mov r0,r4 | base passed as USART3; refs=40004800:PARAM | VERIFIED_STATIC |
| [I-59] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11931; addr 08009a98 | 08009a90 | bl 0x08009e64 | write DR; refs=08009e64:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-60] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11932; addr 08009a9c | 08009a90 | movs r1,#0x40 | test mask 0x40 = TC | VERIFIED_STATIC |
| [I-61] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11934; addr 08009aa0 | 08009a90 | bl 0x08009d1c | poll SR; refs=08009d1c:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-62] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11936; addr 08009aa6 | 08009a90 | beq 0x08009a9c | loop until TC; refs=08009a9c:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [I-63] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11938; addr 08009aac | 08009a90 | movs r0,#0x64 | delay argument 100 | VERIFIED_STATIC |
| [I-64] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11939; addr 08009aae | 08009a90 | b.w 0x08006168 | tail delay; 08006168 has no decompile file; refs=08006168:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [I-65] | US3-TX | instr | verified-run/evidence/listing.tsv | line 12287; addr 08009e64 | 08009e64 | ubfx r1,r1,#0x0,#0x9 | DR write helper entry | VERIFIED_STATIC |
| [I-66] | US3-TX | instr | verified-run/evidence/listing.tsv | line 12288; addr 08009e68 | 08009e64 | strh r1,[r0,#0x4] | lower 9 bits to offset +4 (DR) | VERIFIED_STATIC |
| [I-67] | US3-TX | instr | verified-run/evidence/listing.tsv | line 12154; addr 08009d1c | 08009d1c | mov r2,r0 | SR poll helper entry | VERIFIED_STATIC |
| [I-68] | US3-TX | instr | verified-run/evidence/listing.tsv | line 12156; addr 08009d20 | 08009d1c | ldrh r2,[r2,#0x0] | read SR at offset 0 | VERIFIED_STATIC |
| [I-69] | US3-TX | instr | verified-run/evidence/listing.tsv | line 12157; addr 08009d22 | 08009d1c | tst r2,r1 | tst SR with mask | VERIFIED_STATIC |
| [I-70] | US3-TX | instr | verified-run/evidence/listing.tsv | line 5907; addr 08005750 |  | push {r4,r5,r6,r7,r8,r9,r10,lr} | true function start; listing function column blank; corrected enclosing = 08005750 | VERIFIED_STATIC |
| [I-71] | US3-TX | instr | verified-run/evidence/listing.tsv | line 5934; addr 08005792 | 08005750 | bl 0x08009a90 | corrected enclosing=08005750; listing fn col=0800569c; corrected enclosing 08005750; refs=08009a90:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-72] | US3-TX | instr | verified-run/evidence/listing.tsv | line 5961; addr 080057d0 | 08005750 | bl 0x08009a90 | corrected enclosing=08005750; listing fn col=0800569c; corrected enclosing 08005750; refs=08009a90:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-73] | US3-TX | instr | verified-run/evidence/listing.tsv | line 5968; addr 080057e2 | 08005750 | b.w 0x0800614e | corrected enclosing=08005750; listing fn col=0800569c; 0x6e (110) ms delay after 0x30-byte chunk; refs=0800614e:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-74] | US3-TX | instr | verified-run/evidence/listing.tsv | line 5970; addr 080057f0 |  | push {r4,r5,r6,r7,r8,r9,r10,r11,r12,lr} | second unlisted function start; dead branch target | VERIFIED_STATIC |
| [I-75] | US3-TX | instr | verified-run/evidence/listing.tsv | line 5998; addr 08005836 | 080057f0 | bl 0x080058c4 | corrected enclosing=080057f0; listing fn col=(blank); corrected enclosing 080057f0; refs=080058c4:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-76] | US3-TX | instr | verified-run/evidence/listing.tsv | line 6035; addr 08005892 | 080057f0 | bl 0x080058c4 | corrected enclosing=080057f0; listing fn col=(blank); corrected enclosing 080057f0; refs=080058c4:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-77] | US3-TX | instr | verified-run/evidence/listing.tsv | line 6048; addr 080058c4 | 080058c4 | push {r4,r5,r6,r7,r8,lr} | real function 080058c4 entry | VERIFIED_STATIC |
| [I-78] | US3-TX | instr | verified-run/evidence/listing.tsv | line 6052; addr 080058ce | 080058c4 | ldrb r2,[r3,#0x12] | reads source tag state+0x12; refs=20000170:READ | VERIFIED_STATIC |
| [I-79] | US3-TX | instr | verified-run/evidence/listing.tsv | line 6061; addr 080058e2 | 080058c4 | bl 0x08009a90 | USART3 TX via 08009a90; refs=08009a90:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-80] | US3-TX | instr | verified-run/evidence/listing.tsv | line 6116; addr 08005954 | 080058c4 | bl 0x08009a90 | USART3 TX via 08009a90; refs=08009a90:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-81] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11745; addr 08009888 | 0800982c | ldrb r0,[r0,#0x12] | reads source tag state+0x12; refs=20000170:READ | VERIFIED_STATIC |
| [I-82] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11757; addr 080098a0 | 0800982c | ldrh r0,[r5,#0xc] | case tag=0 -> USB path; refs=2000059e:READ | VERIFIED_STATIC |
| [I-83] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11762; addr 080098ac | 0800982c | b.w 0x08009fdc | tag0 tail-call USB sender; refs=08009fdc:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [I-84] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11763; addr 080098b0 | 0800982c | ldrh r0,[r5,#0xc] | case tag=3,4,5 -> 080057f0 path; refs=2000059e:READ | VERIFIED_STATIC |
| [I-85] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11768; addr 080098bc | 0800982c | b.w 0x080057f0 | dead tag3/4/5 tail-call to 080057f0; refs=080057f0:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [I-86] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11769; addr 080098c0 | 0800982c | ldrh r0,[r5,#0xc] | case tag=6 -> USART3 path; refs=2000059e:READ | VERIFIED_STATIC |
| [I-87] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11774; addr 080098cc | 0800982c | b.w 0x08005750 | tag6 tail-call to USART3 chunk sender 08005750; refs=08005750:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [I-88] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11776; addr 080098d2 | 0800982c | bl 0x08009a04 | default path (incl tag2) uses 08009a04 (USART1 TX); refs=08009a04:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-88B] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11747; addr 0800988c | 0800982c | cmp r0,#0x3 | tag3 check (would route to 080057f0) | VERIFIED_STATIC |
| [I-88C] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11749; addr 08009890 | 0800982c | cmp r0,#0x4 | tag4 check (would route to 080057f0) | VERIFIED_STATIC |
| [I-88D] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11751; addr 08009894 | 0800982c | cmp r0,#0x5 | tag5 check (would route to 080057f0) | VERIFIED_STATIC |
| [I-88E] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11753; addr 08009898 | 0800982c | cmp r0,#0x6 | tag6 check (routes to 08005750 = USART3) | VERIFIED_STATIC |
| [I-88F] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11755; addr 0800989c | 0800982c | movs r4,#0x0 | fallthrough default tag class (incl 2) | VERIFIED_STATIC |
| [I-89] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11881; addr 08009a06 | 08009a04 | ldr r4,[0x08009a20] | 08009a04 USART1 base literal 0x40013800; refs=08009a20:READ | VERIFIED_STATIC |
| [I-90] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11884; addr 08009a0c | 08009a04 | bl 0x08009e64 | 08009a04 writes via 08009e64; refs=08009e64:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-91] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11905; addr 08009a4e | 08009a4c | ldr r4,[0x08009a6c] | 08009a4c USART2 base; refs=08009a6c:READ | VERIFIED_STATIC |
| [I-92] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11917; addr 08009a72 | 08009a70 | ldr r4,[0x08009a8c] | 08009a70 USART1 base used by panel A1/A2 reply; refs=08009a8c:READ | VERIFIED_STATIC |
| [I-93] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11908; addr 08009a54 | 08009a4c | bl 0x08009e64 | 08009a4c writes via 08009e64 (USART2 poll also uses 08009d1c at 08009a5c); refs=08009e64:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-94] | US3-TX | instr | verified-run/evidence/listing.tsv | line 11920; addr 08009a78 | 08009a70 | bl 0x08009e64 | 08009a70 writes via 08009e64; refs=08009e64:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-95] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12146; addr 08009d08 | 08009d04 | ldrh r1,[r0,#0xc] | load CR1 | VERIFIED_STATIC |
| [I-96] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12147; addr 08009d0a | 08009d04 | orr r1,r1,#0x2000 | OR 0x2000 = UE | VERIFIED_STATIC |
| [I-97] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12190; addr 08009d6c | 08009d6a | movw r3,#0x96a | 0x96a constant unused/return | VERIFIED_STATIC |
| [I-98] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12191; addr 08009d70 | 08009d6a | ubfx r3,r1,#0x5,#0x3 | register selector bits 5..7 | VERIFIED_STATIC |
| [I-99] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12192; addr 08009d74 | 08009d6a | and r4,r1,#0x1f | bit index = low 5 bits | VERIFIED_STATIC |
| [I-100] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12194; addr 08009d7a | 08009d6a | lsls r1,r4 | mask = 1 << low5 | VERIFIED_STATIC |
| [I-101] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12205; addr 08009d90 | 08009d6a | adds r0,#0xc | selector 1 -> CR1 (+0xc) | VERIFIED_STATIC |
| [I-102] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12220; addr 08009db0 | 08009da0 | ldrh r1,[r5,#0x6] | load CR1/CR2/CR3 OR inputs | VERIFIED_STATIC |
| [I-103] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12240; addr 08009ddc | 08009da0 | bl 0x08007cc0 | compare against USART1 base (DAT_08009e58); refs=08007cc0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-104] | US3-INIT | instr | verified-run/evidence/listing.tsv | line 12246; addr 08009dea | 08009da0 | ldr r0,[sp,#0x8] | BRR integer computation uses 25/100 scale; refs=Stack[-0x18]:READ | VERIFIED_STATIC |
| [I-110] | AT | instr | verified-run/evidence/listing.tsv | line 13117; addr 0800a75a | 0800a1a0 | bl 0x080087fc | A1 field3=0x41 calls AT helper; refs=080087fc:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-111] | AT | instr | verified-run/evidence/listing.tsv | line 13115; addr 0800a756 | 0800a1a0 | ldr r1,[0x0800aa3c] | AT name literal pointer = 0x08008015 ['DSP Audio']; refs=0800aa3c:READ 08008015:PARAM | VERIFIED_STATIC |
| [I-112] | AT | instr | verified-run/evidence/listing.tsv | line 13145; addr 0800a7a0 | 0800a1a0 | bl 0x080087fc | A1 field3=0x42 calls AT helper; refs=080087fc:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-113] | AT | instr | verified-run/evidence/listing.tsv | line 13118; addr 0800a75e | 0800a1a0 | ldrb r0,[r7,#0xf] | checks AT success flag state+0xf == 1; refs=2000016d:READ | VERIFIED_STATIC |
| [I-114] | AT | instr | verified-run/evidence/listing.tsv | line 10174; addr 0800864e | 0800802c | bl 0x080087fc | A2 handler calls AT helper; refs=080087fc:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-115] | AT | instr | verified-run/evidence/listing.tsv | line 9507; addr 08007f40 | 08007f20 | bl 0x08009a24 | sends bytes via USART1 TX helper 08009a24; refs=08009a24:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-116] | AT | instr | verified-run/evidence/listing.tsv | line 9504; addr 08007f38 | 08007f20 | bl 0x08005156 | memset 0x20000732, 0x50; refs=08005156:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-117] | AT | instr | verified-run/evidence/listing.tsv | line 9503; addr 08007f36 | 08007f20 | ldr r0,[0x08007fd4] | echo buffer base read (symbol DAT_08007fd4); refs=08007fd4:READ 20000732:PARAM | VERIFIED_STATIC |
| [I-118] | AT | instr | verified-run/evidence/listing.tsv | line 9532; addr 08007f8c | 08007f20 | bl 0x08005192 | memcmp echo buffer at running offset; refs=08005192:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-119] | AT | instr | verified-run/evidence/listing.tsv | line 11892; addr 08009a26 | 08009a24 | ldr r4,[0x08009a48] | USART1 TX 08009a24 base literal 0x40013800; refs=08009a48:READ | VERIFIED_STATIC |
| [I-120] | AT | instr | verified-run/evidence/listing.tsv | line 13114; addr 0800a754 | 0800a1a0 | movs r2,#0x1 | A1 0x41 branch loads params r2=1 r1=[aa3c] r0=0 | VERIFIED_STATIC |
| [I-121] | AT | instr | verified-run/evidence/listing.tsv | line 13143; addr 0800a79c | 0800a1a0 | mov r1,sp | A1 0x42 branch loads params r2=1 r1=buffer r0=0 | VERIFIED_STATIC |
| [I-122] | AT | instr | verified-run/evidence/listing.tsv | line 11491; addr 080095dc | 08009558 | strh r0,[r1,#0x0] | TIM2 stores incremented 0x20000182 timeout counter; refs=20000182:WRITE | VERIFIED_STATIC |
| [I-122B] | AT | instr | verified-run/evidence/listing.tsv | line 11488; addr 080095d6 | 08009558 | ldrh r0,[r1,#0x0] | TIM2 loads timeout counter 0x20000182; refs=20000182:READ | VERIFIED_STATIC |
| [I-123] | AT | instr | verified-run/evidence/listing.tsv | line 9520; addr 08007f68 | 08007f20 | ldrh.w r0,[r9,#0x24] | reads TIM2 timeout counter; refs=20000182:READ | VERIFIED_STATIC |
| [I-130] | KEYS | instr | verified-run/evidence/listing.tsv | line 8259; addr 0800720c | 0800720c | push {r4,r5,r6,lr} | key scan entry | VERIFIED_STATIC |
| [I-131] | KEYS | instr | verified-run/evidence/listing.tsv | line 8264; addr 08007216 | 0800720c | mov r0,r6 | GPIOB base for IDR; refs=40010c00:PARAM | VERIFIED_STATIC |
| [I-132] | KEYS | instr | verified-run/evidence/listing.tsv | line 8265; addr 08007218 | 0800720c | bl 0x08006690 | read GPIOB IDR; refs=08006690:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-133] | KEYS | instr | verified-run/evidence/listing.tsv | line 8270; addr 08007226 | 0800720c | bl 0x0800617e | 20 ms re-read compare; refs=0800617e:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-134] | KEYS | instr | verified-run/evidence/listing.tsv | line 8276; addr 08007238 | 0800720c | and r0,r0,#0xc000 | and r0,r0,#0xc000 (PB15/PB14 mask) | VERIFIED_STATIC |
| [I-135] | KEYS | instr | verified-run/evidence/listing.tsv | line 8103; addr 08007090 | 08007090 | push {r4,r5,r6,r7,r8,lr} | key decoder entry | VERIFIED_STATIC |
| [I-136] | KEYS | instr | verified-run/evidence/listing.tsv | line 8106; addr 0800709a | 08007090 | ldr r5,[0x080071e8] | state base load; refs=080071e8:READ | VERIFIED_STATIC |
| [I-137] | KEYS | instr | verified-run/evidence/listing.tsv | line 8220; addr 08007190 | 08007090 | sub.w r1,r1,#0xc00 | test key == 0x8000 | VERIFIED_STATIC |
| [I-138] | KEYS | instr | verified-run/evidence/listing.tsv | line 8229; addr 080071a4 | 08007090 | ldrb r0,[r6,#0x0] | read G0[0] for local toggle; refs=200019d8:READ | VERIFIED_STATIC |
| [I-139] | KEYS | instr | verified-run/evidence/listing.tsv | line 8230; addr 080071a6 | 08007090 | cmp r0,#0x1 | if G0[0]==1 set 3 else set 1 | VERIFIED_STATIC |
| [I-140] | KEYS | instr | verified-run/evidence/listing.tsv | line 8232; addr 080071aa | 08007090 | strb r2,[r6,#0x0] | write G0[0]=1 or 3; refs=200019d8:WRITE | VERIFIED_STATIC |
| [I-141] | KEYS | instr | verified-run/evidence/listing.tsv | line 8235; addr 080071b0 | 08007090 | strb r0,[r6,#0x0] | persist path begins store G0[0]; refs=200019d8:WRITE | VERIFIED_STATIC |
| [I-142] | KEYS | instr | verified-run/evidence/listing.tsv | line 8239; addr 080071ba | 08007090 | bl 0x08006b48 | write EEPROM offset 0x390 length 8; refs=08006b48:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-143] | KEYS | instr | verified-run/evidence/listing.tsv | line 8241; addr 080071c0 | 08007090 | bl 0x0800a0c0 | apply mode switch; refs=0800a0c0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-144] | KEYS | instr | verified-run/evidence/listing.tsv | line 8244; addr 080071c8 | 08007090 | strb r0,[r1,#0x0] | save applied mode shadow; refs=20000003:WRITE | VERIFIED_STATIC |
| [I-145] | KEYS | instr | verified-run/evidence/listing.tsv | line 8201; addr 08007166 | 08007090 | strb r4,[r5,#0xa] | key 0x4000 writes preset index; refs=2000020c:WRITE | VERIFIED_STATIC |
| [I-146] | KEYS | instr | verified-run/evidence/listing.tsv | line 8249; addr 080071d2 | 08007090 | ldrb r0,[r5,#0xa] | preset index read in key branch; refs=2000020c:READ | VERIFIED_STATIC |
| [I-147] | KEYS | instr | verified-run/evidence/listing.tsv | line 15694; addr 0800c3dc | 0800c1ec | bl 0x08007370 | main calls preset loader; refs=08007370:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-148] | PC13 | instr | verified-run/evidence/listing.tsv | line 15652; addr 0800c37c | 0800c1ec | ldr r0,[0x0800c454] | literal 0x40011000 = GPIOC; refs=0800c454:READ 40011000:PARAM | VERIFIED_STATIC |
| [I-149] | PC13 | instr | verified-run/evidence/listing.tsv | line 15653; addr 0800c37e | 0800c1ec | bl 0x08006690 | read GPIOC IDR; refs=08006690:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-150] | PC13 | instr | verified-run/evidence/listing.tsv | line 15656; addr 0800c386 | 0800c1ec | ldrh r0,[r6,#0xc] | PC13 high branch reads counter; refs=2000000c:READ | VERIFIED_STATIC |
| [I-151] | PC13 | instr | verified-run/evidence/listing.tsv | line 15659; addr 0800c38c | 0800c1ec | strh r0,[r6,#0xc] | increment high counter; refs=2000000c:WRITE | VERIFIED_STATIC |
| [I-151B] | PC13 | instr | verified-run/evidence/listing.tsv | line 15662; addr 0800c392 | 0800c1ec | strh.w r11,[r6,#0xc] | clamp high counter; refs=2000000c:WRITE | VERIFIED_STATIC |
| [I-152] | PC13 | instr | verified-run/evidence/listing.tsv | line 15663; addr 0800c396 | 0800c1ec | strh r4,[r6,#0xa] | clear low counter; refs=2000000a:WRITE | VERIFIED_STATIC |
| [I-153] | PC13 | instr | verified-run/evidence/listing.tsv | line 15664; addr 0800c398 | 0800c1ec | bl 0x08007250 | only side effect: LED/preset pattern update; refs=08007250:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-154] | PC13 | instr | verified-run/evidence/listing.tsv | line 15698; addr 0800c3e6 | 0800c1ec | strh r4,[r6,#0xc] | clear high counter; refs=2000000c:WRITE | VERIFIED_STATIC |
| [I-155] | PC13 | instr | verified-run/evidence/listing.tsv | line 15699; addr 0800c3e8 | 0800c1ec | ldrh r0,[r6,#0xa] | PC13 low branch reads counter; refs=2000000a:READ | VERIFIED_STATIC |
| [I-156] | PC13 | instr | verified-run/evidence/listing.tsv | line 15702; addr 0800c3ee | 0800c1ec | strh r0,[r6,#0xa] | increment low counter; refs=2000000a:WRITE | VERIFIED_STATIC |
| [I-156B] | PC13 | instr | verified-run/evidence/listing.tsv | line 15705; addr 0800c3f4 | 0800c1ec | strh.w r11,[r6,#0xa] | clamp low counter; refs=2000000a:WRITE | VERIFIED_STATIC |
| [I-157] | KEYS | instr | verified-run/evidence/listing.tsv | line 15683; addr 0800c3c6 | 0800c1ec | ldrb r1,[r5,#0x0] | main reads preset index; refs=2000020c:READ | VERIFIED_STATIC |
| [I-158] | KEYS | instr | verified-run/evidence/listing.tsv | line 15696; addr 0800c3e2 | 0800c1ec | strb r4,[r5,#0x0] | main resets preset index after load; refs=2000020c:WRITE | VERIFIED_STATIC |
| [I-159] | KEYS | instr | verified-run/evidence/listing.tsv | line 15682; addr 0800c3c4 | 0800c1ec | ldrb r0,[r0,#0x0] | main combines 0x2000022f with preset index; refs=2000022f:READ | VERIFIED_STATIC |
| [I-160] | EXTI | instr | verified-run/evidence/listing.tsv | line 6737; addr 080061e0 | 080061e0 | push {r4,lr} | EXTI0 (IRQ6) handler entry | VERIFIED_STATIC |
| [I-161] | EXTI | instr | verified-run/evidence/listing.tsv | line 6756; addr 0800620a | 080061e0 | strb r2,[r1,#0x2] | writes shared state at 0x20000036; refs=20000036:WRITE | VERIFIED_STATIC |
| [I-162] | EXTI | instr | verified-run/evidence/listing.tsv | line 6762; addr 08006216 | 080061e0 | ldrh r0,[r1,#0x8] | updates shared counter 0x2000003c; refs=2000003c:READ | VERIFIED_STATIC |
| [I-163] | EXTI | instr | verified-run/evidence/listing.tsv | line 6764; addr 0800621a | 080061e0 | strh r0,[r1,#0x8] | writes counter; refs=2000003c:WRITE | VERIFIED_STATIC |
| [I-164] | EXTI | instr | verified-run/evidence/listing.tsv | line 6747; addr 080061f8 | 080061e0 | ldrh r0,[r1,#0xa] | reads 0x2000003e; refs=2000003e:READ | VERIFIED_STATIC |
| [I-165] | EXTI | instr | verified-run/evidence/listing.tsv | line 6805; addr 080062a2 | 0800628c | bl 0x08006696 | EXTI1 handler reads GPIOA pin via 08006696; refs=08006696:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-165B] | EXTI | instr | verified-run/evidence/listing.tsv | line 6804; addr 080062a0 | 0800628c | mov r0,r8 | GPIOA base; refs=40010800:PARAM | VERIFIED_STATIC |
| [I-166] | EXTI | instr | verified-run/evidence/listing.tsv | line 6854; addr 08006320 | 08006320 | push {r4,lr} | EXTI2 handler entry | VERIFIED_STATIC |
| [I-167] | EXTI | instr | verified-run/evidence/listing.tsv | line 6873; addr 0800634a | 08006320 | strb r2,[r1,#0x2] | writes shared state 0x20000036; refs=20000036:WRITE | VERIFIED_STATIC |
| [I-168] | EXTI | instr | verified-run/evidence/listing.tsv | line 6864; addr 08006338 | 08006320 | ldrh r0,[r1,#0x8] | updates 0x2000003c; refs=2000003c:READ | VERIFIED_STATIC |
| [I-169] | EXTI | instr | verified-run/evidence/listing.tsv | line 6891; addr 0800638c | 0800638c | push {r4,lr} | EXTI4 handler entry | VERIFIED_STATIC |
| [I-170] | EXTI | instr | verified-run/evidence/listing.tsv | line 6910; addr 080063b6 | 0800638c | strb r2,[r1,#0x2] | writes shared state 0x20000036; refs=20000036:WRITE | VERIFIED_STATIC |
| [I-171] | EXTI | instr | verified-run/evidence/listing.tsv | line 6928; addr 080063f8 | 080063f8 | push {r4,lr} | EXTI9_5 handler entry (reads G0[0]) | VERIFIED_STATIC |
| [I-172] | EXTI | instr | verified-run/evidence/listing.tsv | line 6774; addr 0800624c | 0800624c | push {r4,lr} | EXTI15_10 handler entry | VERIFIED_STATIC |
| [I-173] | EXTI | instr | verified-run/evidence/listing.tsv | line 6780; addr 0800625c | 0800624c | bl 0x08006428 | clear pending helper; refs=08006428:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-174] | EXTI | instr | verified-run/evidence/listing.tsv | line 6933; addr 08006404 | 080063f8 | ldr r0,[0x08006420] | EXTI9_5 reads pointer to G0[0]; refs=08006420:READ | VERIFIED_STATIC |
| [I-175] | EXTI | instr | verified-run/evidence/listing.tsv | line 6934; addr 08006406 | 080063f8 | ldrb r0,[r0,#0x0] | ONLY EXTI handler that reads G0[0]; refs=200019d8:READ | VERIFIED_STATIC |
| [I-176] | EXTI | instr | verified-run/evidence/listing.tsv | line 6935; addr 08006408 | 080063f8 | cmp r0,#0x2 | compares G0[0] with 2 | VERIFIED_STATIC |
| [I-177] | EXTI | instr | verified-run/evidence/listing.tsv | line 6936; addr 0800640a | 080063f8 | bls 0x08006412 | if G0[0] <= 2 skip; refs=08006412:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [I-178] | EXTI | instr | verified-run/evidence/listing.tsv | line 6939; addr 08006410 | 080063f8 | strb r0,[r1,#0x0] | sets RAM flag 0x20000024 when G0[0]>2; refs=20000024:WRITE | VERIFIED_STATIC |
| [I-179] | EXTI | instr | verified-run/evidence/listing.tsv | line 6942; addr 08006418 | 080063f8 | b.w 0x08006428 | clear EXTI line 5 pending; refs=08006428:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-180] | PB9 | instr | verified-run/evidence/listing.tsv | line 12492; addr 0800a0e2 | 0800a0c0 | ldr r0,[0x0800a160] | GPIOB base for PB9; refs=0800a160:READ 40010c00:PARAM | VERIFIED_STATIC |
| [I-181] | PB9 | instr | verified-run/evidence/listing.tsv | line 12493; addr 0800a0e4 | 0800a0c0 | mov.w r1,#0x200 | mask 0x200 (PB9) | VERIFIED_STATIC |
| [I-182] | PB9 | instr | verified-run/evidence/listing.tsv | line 12494; addr 0800a0e8 | 0800a0c0 | cmp r6,#0x6 | compare mode with 6 (switch range) | VERIFIED_STATIC |
| [I-183] | PB9 | instr | verified-run/evidence/listing.tsv | line 12496; addr 0800a0ec | 0800a0c0 | tbb [pc,r6] | tbb jump table on mode; refs=0800a0f6:COMPUTED_JUMP 0800a0fc:COMPUTED_JUMP 0800a102:COMPUTED_JUMP 0800a108:COMPUTED_JUMP 0800a10e:COMPUTED_JUMP 0800a114:COMPUTED_JUMP 0800a11a:COMPUTED_JUMP 0800a0f0:DATA | VERIFIED_STATIC |
| [I-184] | PB9 | instr | verified-run/evidence/listing.tsv | line 12501; addr 0800a102 | 0800a0c0 | bl 0x080066a8 | mode 2 path sets PB9; refs=080066a8:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-185] | PB9 | instr | verified-run/evidence/listing.tsv | line 12497; addr 0800a0f6 | 0800a0c0 | bl 0x080066a4 | other modes clear PB9; refs=080066a4:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-186] | PB9 | instr | verified-run/evidence/listing.tsv | line 7191; addr 080066a8 | 080066a8 | str r1,[r0,#0x10] | set helper: store to GPIOB BSRR (+0x10) | VERIFIED_STATIC |
| [I-187] | PB9 | instr | verified-run/evidence/listing.tsv | line 7189; addr 080066a4 | 080066a4 | str r1,[r0,#0x14] | clear helper: store to GPIOB BRR (+0x14) | VERIFIED_STATIC |
| [I-188] | PB9 | instr | verified-run/evidence/listing.tsv | line 7192; addr 080066aa | 080066a8 | bx lr | tail return in set helper | VERIFIED_STATIC |
| [I-190] | I2C | instr | verified-run/evidence/listing.tsv | line 7298; addr 080067ee | 080067e0 | movs r0,#0xa0 | address byte 0xa0 (EEPROM write, 7-bit 0x50) | VERIFIED_STATIC |
| [I-191] | I2C | instr | verified-run/evidence/listing.tsv | line 7299; addr 080067f0 | 080067e0 | bl 0x08006a68 | send address byte; refs=08006a68:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-192] | I2C | instr | verified-run/evidence/listing.tsv | line 7477; addr 080069d2 | 080069a0 | movs r0,#0xa1 | address byte 0xa1 (EEPROM read) | VERIFIED_STATIC |
| [I-193] | I2C | instr | verified-run/evidence/listing.tsv | line 7478; addr 080069d4 | 080069a0 | bl 0x08006a68 | send address byte; refs=08006a68:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-194] | I2C | instr | verified-run/evidence/listing.tsv | line 7540; addr 08006a6e | 08006a68 | ldr r3,[0x08006aa0] | GPIOB BRR (+0x14) used for bit-bang; refs=08006aa0:READ 40010c14:PARAM | VERIFIED_STATIC |
| [I-195] | I2C | instr | verified-run/evidence/listing.tsv | line 7562; addr 08006aa4 | 08006aa4 | push {lr} | bit-bang helper entry | VERIFIED_STATIC |
| [I-196] | I2C | instr | verified-run/evidence/listing.tsv | line 7563; addr 08006aa6 | 08006aa4 | ldr r0,[0x08006ad8] | load GPIOB ODR (+0x10) via literal 0x08006ad8; set 0x80 then 0x40; refs=08006ad8:READ 40010c10:PARAM | VERIFIED_STATIC |
| [I-200] | USB-FEED | instr | verified-run/evidence/listing.tsv | line 6710; addr 08006198 | 08006198 | push {r4,r5,r6,lr} | 08006198 entry; no callers in ghidra CSV | VERIFIED_STATIC |
| [I-201] | USB-FEED | instr | verified-run/evidence/listing.tsv | line 6722; addr 080061b6 | 08006198 | bl 0x08007d78 | feeds collector with tag 0; refs=08007d78:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-202] | USB-FEED | instr | verified-run/evidence/listing.tsv | line 6714; addr 080061a0 | 08006198 | bl 0x08007ba0 | reads 0x40 bytes from USB PMA 0x40006000; refs=08007ba0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-203] | USB-FEED | instr | verified-run/evidence/listing.tsv | line 6717; addr 080061aa | 08006198 | bl 0x08008b0c | USB helper 08008b0c; refs=08008b0c:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [I-210] | DECOMP-BAD | instr | verified-run/evidence/listing.tsv | line 5846; addr 0800569c | 0800569c | ldr r4,[0x080056b8] | Ghidra-listed function start of merged block; refs=080056b8:READ | VERIFIED_STATIC |
| [I-212] | DECOMP-BAD | instr | verified-run/evidence/listing.tsv | line 5859; addr 080056bc | 0800569c | bcc 0x080055c0 | pointer-table init in 0800569c region; refs=080055c0:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [I-213] | DECOMP-BAD | instr | verified-run/evidence/listing.tsv | line 6048; addr 080058c4 | 080058c4 | push {r4,r5,r6,r7,r8,lr} | separately recognized function after unlisted 08005750/080057f0 blocks | VERIFIED_STATIC |
| [L-01] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x9AB4; addr 0x08009AB4 |  | 0x40004800 | DAT_08009ab4 -> USART3 base 0x40004800 (used in 08009a92) | VERIFIED_STATIC |
| [L-02] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x9BF0; addr 0x08009BF0 |  | 0x40010800 | GPIOA base in 08009ab8 | VERIFIED_STATIC |
| [L-03] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x9BF4; addr 0x08009BF4 |  | 0x40010C00 | GPIOB base in 08009ab8 | VERIFIED_STATIC |
| [L-04] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x9BF8; addr 0x08009BF8 |  | 0x40013800 | USART1 base in 08009ab8 | VERIFIED_STATIC |
| [L-05] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x9BFC; addr 0x08009BFC |  | 0x40004400 | USART2 base in 08009ab8 | VERIFIED_STATIC |
| [L-06] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x9C00; addr 0x08009C00 |  | 0x40004800 | USART3 base in 08009ab8 | VERIFIED_STATIC |
| [L-07] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x9D00; addr 0x08009D00 |  | 0x40004800 | DAT_08009d00 -> USART3 base in 08009cd8 | VERIFIED_STATIC |
| [L-08] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x9E58; addr 0x08009E58 |  | 0x40013800 | DAT_08009e58 -> USART1 special case in 08009da0 | VERIFIED_STATIC |
| [L-09] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x9A20; addr 0x08009A20 |  | 0x40013800 | USART1 base in 08009a04 | VERIFIED_STATIC |
| [L-10] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x9A48; addr 0x08009A48 |  | 0x40013800 | USART1 base in 08009a24 (AT TX) | VERIFIED_STATIC |
| [L-11] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x9A6C; addr 0x08009A6C |  | 0x40004400 | USART2 base in 08009a4c | VERIFIED_STATIC |
| [L-12] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x9A8C; addr 0x08009A8C |  | 0x40013800 | USART1 base in 08009a70 (panel reply TX) | VERIFIED_STATIC |
| [L-13] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x7E68; addr 0x08007E68 |  | 0x2000015E | collector state base | VERIFIED_STATIC |
| [L-14] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x7E6C; addr 0x08007E6C |  | 0x200007D2 | DD request buffer | VERIFIED_STATIC |
| [L-15] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x7E70; addr 0x08007E70 |  | 0x200003F2 | EE (77) request buffer | VERIFIED_STATIC |
| [L-16] | AT-LIT | lit | verified-run/input/flash_64k.bin | offset 0x7FD4; addr 0x08007FD4 |  | 0x20000732 | AT echo buffer; only literal in flash | VERIFIED_STATIC |
| [L-17] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x7FD8; addr 0x08007FD8 |  | 0x2000015E | collector context base | VERIFIED_STATIC |
| [L-18] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x98E4; addr 0x080098E4 |  | 0x20000592 | response header buffer base | VERIFIED_STATIC |
| [L-19] | US3-LIT | lit | verified-run/input/flash_64k.bin | offset 0x98E8; addr 0x080098E8 |  | 0x2000015E | collector state base in response sender | VERIFIED_STATIC |
| [L-20] | KEYS | lit | verified-run/input/flash_64k.bin | offset 0x7248; addr 0x08007248 |  | 0x20000202 | key state base | VERIFIED_STATIC |
| [L-21] | KEYS | lit | verified-run/input/flash_64k.bin | offset 0x71E8; addr 0x080071E8 |  | 0x20000202 | key state base | VERIFIED_STATIC |
| [L-22] | KEYS | lit | verified-run/input/flash_64k.bin | offset 0x724C; addr 0x0800724C |  | 0x40010C00 | GPIOB base in 0800720c | VERIFIED_STATIC |
| [L-23] | PC13 | lit | verified-run/input/flash_64k.bin | offset 0xC454; addr 0x0800C454 |  | 0x40011000 | GPIOC base in main | VERIFIED_STATIC |
| [L-24] | PB9 | lit | verified-run/input/flash_64k.bin | offset 0xA160; addr 0x0800A160 |  | 0x40010C00 | GPIOB base in 0800a0c0 | VERIFIED_STATIC |
| [L-25] | I2C | lit | verified-run/input/flash_64k.bin | offset 0x6AA0; addr 0x08006AA0 |  | 0x40010C14 | GPIOB BRR for I2C bit-bang | VERIFIED_STATIC |
| [L-26] | AT-LIT | lit | verified-run/input/flash_64k.bin | offset 0xAA3C; addr 0x0800AA3C |  | 0x08008015 | pointer to ASCII 'DSP Audio' | VERIFIED_STATIC |
| [L-27] | AT-LIT | lit | verified-run/input/flash_64k.bin | offset 0xAA40; addr 0x0800AA40 |  | 0x20000186 | A1 field3=0x42 buffer/state pointer | VERIFIED_STATIC |
| [L-28] | KEYS | lit | verified-run/input/flash_64k.bin | offset 0x7348; addr 0x08007348 |  | 0x2000020C | preset index | VERIFIED_STATIC |
| [L-29] | KEYS | lit | verified-run/input/flash_64k.bin | offset 0x7340; addr 0x08007340 |  | 0x200001B9 | key/LED shadow flag | VERIFIED_STATIC |
| [L-30] | KEYS | lit | verified-run/input/flash_64k.bin | offset 0x7344; addr 0x08007344 |  | 0x2000022F | preset mix field | VERIFIED_STATIC |
| [L-31] | KEYS | lit | verified-run/input/flash_64k.bin | offset 0x71F4; addr 0x080071F4 |  | 0x200001BA | local key flag | VERIFIED_STATIC |
| [L-32] | AT-LIT | lit | verified-run/input/flash_64k.bin | offset 0x58BC; addr 0x080058BC |  | 0x200003AD | buffer used by USART3 0x14 chunk loop | VERIFIED_STATIC |
| [V-01] | VEC | bytes | verified-run/input/flash_64k.bin | offset 0x50D4; len 4; addr 0x080050D4 |  | 059c0008 | IRQ37 (USART1) vector -> 0x08009c05; text='\x05\x9c\x00\x08' | VERIFIED_STATIC |
| [V-02] | VEC | bytes | verified-run/input/flash_64k.bin | offset 0x50D8; len 4; addr 0x080050D8 |  | 319c0008 | IRQ38 (USART2) vector -> 0x08009c31; text='1\x9c\x00\x08' | VERIFIED_STATIC |
| [V-03] | VEC | bytes | verified-run/input/flash_64k.bin | offset 0x50DC; len 4; addr 0x080050DC |  | d99c0008 | IRQ39 (USART3) vector -> 0x08009cd9; text='Ù\x9c\x00\x08' | VERIFIED_STATIC |
| [V-04] | VEC | bytes | verified-run/input/flash_64k.bin | offset 0x5058; len 4; addr 0x08005058 |  | e1610008 | IRQ6 (EXTI0) vector -> 0x080061e1; text='áa\x00\x08' | VERIFIED_STATIC |
| [V-05] | VEC | bytes | verified-run/input/flash_64k.bin | offset 0x505C; len 4; addr 0x0800505C |  | 8d620008 | IRQ7 (EXTI1) vector -> 0x0800628d; text='\x8db\x00\x08' | VERIFIED_STATIC |
| [V-06] | VEC | bytes | verified-run/input/flash_64k.bin | offset 0x5060; len 4; addr 0x08005060 |  | 21630008 | IRQ8 (EXTI2) vector -> 0x08006321; text='!c\x00\x08' | VERIFIED_STATIC |
| [V-07] | VEC | bytes | verified-run/input/flash_64k.bin | offset 0x5068; len 4; addr 0x08005068 |  | 8d630008 | IRQ10 (EXTI4) vector -> 0x0800638d; text='\x8dc\x00\x08' | VERIFIED_STATIC |
| [V-08] | VEC | bytes | verified-run/input/flash_64k.bin | offset 0x509C; len 4; addr 0x0800509C |  | f9630008 | IRQ23 (EXTI9_5) vector -> 0x080063f9; text='ùc\x00\x08' | VERIFIED_STATIC |
| [V-09] | VEC | bytes | verified-run/input/flash_64k.bin | offset 0x50B0; len 4; addr 0x080050B0 |  | 59950008 | IRQ28 (TIM2) vector -> 0x08009559; text='Y\x95\x00\x08' | VERIFIED_STATIC |
| [V-10] | VEC | bytes | verified-run/input/flash_64k.bin | offset 0x50E0; len 4; addr 0x080050E0 |  | 4d620008 | IRQ40 (EXTI15_10) vector -> 0x0800624d; text='Mb\x00\x08' | VERIFIED_STATIC |
| [S-01] | AT-STR | bytes | verified-run/input/flash_64k.bin | offset 0x8964; len 4; addr 0x08008964 |  | 41542b0a | AT+\n; text='AT+\n' | VERIFIED_STATIC |
| [S-02] | AT-STR | bytes | verified-run/input/flash_64k.bin | offset 0x896C; len 1; addr 0x0800896C |  | 61 | a; text='a' | VERIFIED_STATIC |
| [S-03] | AT-STR | bytes | verified-run/input/flash_64k.bin | offset 0x8970; len 3; addr 0x08008970 |  | 2b2b2b | +++; text='+++' | VERIFIED_STATIC |
| [S-04] | AT-STR | bytes | verified-run/input/flash_64k.bin | offset 0x8974; len 4; addr 0x08008974 |  | 2b6f6b00 | +ok\0; text='+ok\x00' | VERIFIED_STATIC |
| [S-05] | AT-STR | bytes | verified-run/input/flash_64k.bin | offset 0x8978; len 8; addr 0x08008978 |  | 41542b52454c440a | AT+RELD\n; text='AT+RELD\n' | VERIFIED_STATIC |
| [S-06] | AT-STR | bytes | verified-run/input/flash_64k.bin | offset 0x8990; len 10; addr 0x08008990 |  | 41542b4641535349440a | AT+FASSID\n; text='AT+FASSID\n' | VERIFIED_STATIC |
| [S-07] | AT-STR | bytes | verified-run/input/flash_64k.bin | offset 0x899C; len 8; addr 0x0800899C |  | 41542b454e544d0a | AT+ENTM\n; text='AT+ENTM\n' | VERIFIED_STATIC |
| [S-08] | AT-STR | bytes | verified-run/input/flash_64k.bin | offset 0x89AC; len 11; addr 0x080089AC |  | 41542b4641535349443d00 | AT+FASSID=\0; text='AT+FASSID=\x00' | VERIFIED_STATIC |
| [S-09] | AT-STR | bytes | verified-run/input/flash_64k.bin | offset 0x89B8; len 1; addr 0x080089B8 |  | 2d | -; text='-' | VERIFIED_STATIC |
| [S-10] | AT-STR | bytes | verified-run/input/flash_64k.bin | offset 0x89BC; len 1; addr 0x080089BC |  | 0a | \n; text='\n' | VERIFIED_STATIC |
| [S-11] | AT-STR | bytes | verified-run/input/flash_64k.bin | offset 0x89C0; len 14; addr 0x080089C0 |  | 41542b46544350544f3d3330300a | AT+FTCPTO=300\n; text='AT+FTCPTO=300\n' | VERIFIED_STATIC |
| [S-12] | AT-STR | bytes | verified-run/input/flash_64k.bin | offset 0x89D0; len 12; addr 0x080089D0 |  | 41542b464d4158534b3d310a | AT+FMAXSK=1\n; text='AT+FMAXSK=1\n' | VERIFIED_STATIC |
| [S-13] | AT-STR | bytes | verified-run/input/flash_64k.bin | offset 0x8015; len 10; addr 0x08008015 |  | 44535020417564696f00 | DSP Audio\0; text='DSP Audio\x00' | VERIFIED_STATIC |
| [D-01] | US3-INIT | decomp | verified-run/evidence/decompiled/08009da0.c | line 11 | 08009da0 | param_1 + 0x10) = *(ushort *)((int)param_2 + 6) \| | *(ushort *)(param_1 + 0x10) = *(ushort *)((int)param_2 + 6) \| *(ushort *)(param_1 + 0x10) & 0xcfff | VERIFIED_STATIC |
| [D-02] | US3-INIT | decomp | verified-run/evidence/decompiled/08009da0.c | line 13 | 08009da0 | *(ushort *)(param_1 + 0xc) = | *(ushort *)(param_1 + 0xc) = | VERIFIED_STATIC |
| [D-03] | US3-INIT | decomp | verified-run/evidence/decompiled/08009da0.c | line 14 | 08009da0 | *(ushort *)(param_2 + 1) \| *(ushort *)(param_2 + 2) \| | *(ushort *)(param_2 + 1) \| *(ushort *)(param_2 + 2) \| | VERIFIED_STATIC |
| [D-04] | US3-INIT | decomp | verified-run/evidence/decompiled/08009da0.c | line 15 | 08009da0 | *(ushort *)((int)param_2 + 10) \| *(ushort *)(param_1 + 0xc) & 0xe9f3 | *(ushort *)((int)param_2 + 10) \| *(ushort *)(param_1 + 0xc) & 0xe9f3; | VERIFIED_STATIC |
| [D-05] | US3-INIT | decomp | verified-run/evidence/decompiled/08009da0.c | line 16 | 08009da0 | *(ushort *)(param_1 + 0x14) = *(ushort *)(param_2 + 3) | *(ushort *)(param_1 + 0x14) = *(ushort *)(param_2 + 3) \| *(ushort *)(param_1 + 0x14) & 0xfcff; | VERIFIED_STATIC |
| [D-06] | US3-INIT | decomp | verified-run/evidence/decompiled/08009da0.c | line 18 | 08009da0 | if (param_1 == DAT_08009e58) | if (param_1 == DAT_08009e58) { | VERIFIED_STATIC |
| [D-07] | US3-INIT | decomp | verified-run/evidence/decompiled/08009da0.c | line 22 | 08009da0 | uVar2 = (uint)(local_18 * 0x19) / (uint)(*param_2 << 1); | uVar2 = (uint)(local_18 * 0x19) / (uint)(*param_2 << 1); | VERIFIED_STATIC |
| [D-08] | US3-INIT | decomp | verified-run/evidence/decompiled/08009da0.c | line 25 | 08009da0 | uVar2 = (uint)(local_18 * 0x19) / (uint)(*param_2 << 2); | uVar2 = (uint)(local_18 * 0x19) / (uint)(*param_2 << 2); | VERIFIED_STATIC |
| [D-09] | US3-INIT | decomp | verified-run/evidence/decompiled/08009da0.c | line 28 | 08009da0 | uVar1 = (ushort)(((uVar2 % 100) * 8 + 0x32) / 100) & 7; | uVar1 = (ushort)(((uVar2 % 100) * 8 + 0x32) / 100) & 7; | VERIFIED_STATIC |
| [D-10] | US3-INIT | decomp | verified-run/evidence/decompiled/08009da0.c | line 33 | 08009da0 | *(ushort *)(param_1 + 8) = uVar1 \| (ushort)(uVar2 / 100 << 4); | *(ushort *)(param_1 + 8) = uVar1 \| (ushort)(uVar2 / 100 << 4); | VERIFIED_STATIC |
| [D-11] | US3-TX | decomp | verified-run/evidence/decompiled/08009a90.c | line 10 | 08009a90 | uVar1 = DAT_08009ab4; | uVar1 = DAT_08009ab4; | VERIFIED_STATIC |
| [D-12] | US3-TX | decomp | verified-run/evidence/decompiled/08009a90.c | line 11 | 08009a90 | FUN_08009e64(DAT_08009ab4,param_1); | FUN_08009e64(DAT_08009ab4,param_1); | VERIFIED_STATIC |
| [D-13] | US3-TX | decomp | verified-run/evidence/decompiled/08009a90.c | line 13 | 08009a90 | iVar3 = FUN_08009d1c(uVar1,0x40); | iVar3 = FUN_08009d1c(uVar1,0x40); | VERIFIED_STATIC |
| [D-14] | US3-TX | decomp | verified-run/evidence/decompiled/08009a90.c | line 15 | 08009a90 | for (sVar2 = 100; sVar2 != 0; sVar2 = sVar2 + -1) | for (sVar2 = 100; sVar2 != 0; sVar2 = sVar2 + -1) { | VERIFIED_STATIC |
| [D-15] | US3-TX | decomp | verified-run/evidence/decompiled/08009e64.c | line 5 | 08009e64 | *(ushort *)(param_1 + 4) = (ushort)((uint)(param_2 << 0x17) >> 0x17); | *(ushort *)(param_1 + 4) = (ushort)((uint)(param_2 << 0x17) >> 0x17); | VERIFIED_STATIC |
| [D-16] | US3-TX | decomp | verified-run/evidence/decompiled/08009d1c.c | line 5 | 08009d1c | return (*param_1 & param_2) != 0; | return (*param_1 & param_2) != 0; | VERIFIED_STATIC |
| [D-17] | US3-RX | decomp | verified-run/evidence/decompiled/08009cd8.c | line 10 | 08009cd8 | iVar3 = FUN_08009d2a(DAT_08009d00,0x525); | iVar3 = FUN_08009d2a(DAT_08009d00,0x525); | VERIFIED_STATIC |
| [D-18] | US3-RX | decomp | verified-run/evidence/decompiled/08009cd8.c | line 12 | 08009cd8 | uVar2 = FUN_08009e5c(uVar1); | uVar2 = FUN_08009e5c(uVar1); | VERIFIED_STATIC |
| [D-19] | US3-RX | decomp | verified-run/evidence/decompiled/08009cd8.c | line 13 | 08009cd8 | FUN_08007d78(uVar2,6); | FUN_08007d78(uVar2,6); | VERIFIED_STATIC |
| [D-20] | US3-RX | decomp | verified-run/evidence/decompiled/08009c04.c | line 13 | 08009c04 | FUN_08007d78(uVar2,2); | FUN_08007d78(uVar2,2); | VERIFIED_STATIC |
| [D-21] | US3-RX | decomp | verified-run/evidence/decompiled/08007d78.c | line 15 | 08007d78 | if ((*pcVar1 == '\x01') && (*(byte *)(DAT_08007e68 + 0x12) != param_2)) | if ((*pcVar1 == '\x01') && (*(byte *)(DAT_08007e68 + 0x12) != param_2)) { | VERIFIED_STATIC |
| [D-22] | US3-RX | decomp | verified-run/evidence/decompiled/08007d78.c | line 18 | 08007d78 | *(char *)(DAT_08007e68 + 0x12) = (char)param_2; | *(char *)(DAT_08007e68 + 0x12) = (char)param_2; | VERIFIED_STATIC |
| [D-23] | US3-RX | decomp | verified-run/evidence/decompiled/08007d78.c | line 20 | 08007d78 | if (param_1 == 0x77) | if (param_1 == 0x77) { | VERIFIED_STATIC |
| [D-24] | US3-RX | decomp | verified-run/evidence/decompiled/08007d78.c | line 24 | 08007d78 | else if (param_1 == 0x55) | else if (param_1 == 0x55) { | VERIFIED_STATIC |
| [D-25] | US3-RX | decomp | verified-run/evidence/decompiled/08007d78.c | line 28 | 08007d78 | else if ((param_1 == 0xee) | else if ((param_1 == 0xee) && (*(short *)(DAT_08007e68 + 0x1c) == 3)) { | VERIFIED_STATIC |
| [D-26] | US3-RX | decomp | verified-run/evidence/decompiled/08007d78.c | line 32 | 08007d78 | else if ((param_1 == 0xdd) | else if ((param_1 == 0xdd) && (*(char *)(DAT_08007e68 + 7) == '\x03')) { | VERIFIED_STATIC |
| [D-27] | US3-RX | decomp | verified-run/evidence/decompiled/08007d78.c | line 65 | 08007d78 | *(undefined *)(iVar4 + 0x11) = 1; | *(undefined *)(iVar4 + 0x11) = 1; | VERIFIED_STATIC |
| [D-28] | US3-RX | decomp | verified-run/evidence/decompiled/08007d78.c | line 66 | 08007d78 | *(undefined *)(iVar4 + 9) = 1; | *(undefined *)(iVar4 + 9) = 1; | VERIFIED_STATIC |
| [D-29] | US3-RX | decomp | verified-run/evidence/decompiled/08007d78.c | line 87 | 08007d78 | *(undefined *)(iVar4 + 8) = 1; | *(undefined *)(iVar4 + 8) = 1; | VERIFIED_STATIC |
| [D-30] | US3-TX | decomp | verified-run/evidence/decompiled/0800569c.c | line 2 | 0800569c | /* WARNING: Control flow encountered bad instruction data */ | /* WARNING: Control flow encountered bad instruction data */ | VERIFIED_STATIC |
| [D-31] | US3-TX | decomp | verified-run/evidence/decompiled/0800569c.c | line 60 | 0800569c | /* WARNING: Bad instruction - Truncating control flow here */ | /* WARNING: Bad instruction - Truncating control flow here */ | VERIFIED_STATIC |
| [D-32] | US3-TX | decomp | verified-run/evidence/decompiled/0800569c.c | line 61 | 0800569c | halt_baddata(); | halt_baddata(); | VERIFIED_STATIC |
| [D-33] | US3-TX | decomp | verified-run/evidence/decompiled/0800569c.c | line 38 | 08005750 merged into 0800569c.c | unaff_r6 + uVar5 | FUN_08009a90(*(undefined *)(unaff_r6 + uVar5)); | VERIFIED_STATIC |
| [D-34] | US3-TX | decomp | verified-run/evidence/decompiled/0800569c.c | line 40 | 08005750 merged into 0800569c.c | uVar5 < 0x30 | } while (uVar5 < 0x30); | VERIFIED_STATIC |
| [D-35] | US3-TX | decomp | verified-run/evidence/decompiled/0800982c.c | line 20 | 0800982c | *DAT_080098e4 = 0x77; | *DAT_080098e4 = 0x77; | VERIFIED_STATIC |
| [D-36] | US3-TX | decomp | verified-run/evidence/decompiled/0800982c.c | line 23 | 0800982c | puVar13[3] = 0xee; | puVar13[3] = 0xee; | VERIFIED_STATIC |
| [D-37] | US3-TX | decomp | verified-run/evidence/decompiled/0800982c.c | line 40 | 0800982c | cVar1 = *(char *)(DAT_080098e8 + 0x12); | cVar1 = *(char *)(DAT_080098e8 + 0x12); | VERIFIED_STATIC |
| [D-38] | US3-TX | decomp | verified-run/evidence/decompiled/0800982c.c | line 147 | 0800982c (merged tail-call target code) | FUN_080058c4(0x14,DAT_080058bc); | FUN_080058c4(0x14,DAT_080058bc); | VERIFIED_STATIC |
| [D-39] | AT | decomp | verified-run/evidence/decompiled/08007f20.c | line 14 | 08007f20 | FUN_08005156(DAT_08007fd4,0x50); | FUN_08005156(DAT_08007fd4,0x50); | VERIFIED_STATIC |
| [D-40] | AT | decomp | verified-run/evidence/decompiled/08007f20.c | line 16 | 08007f20 | FUN_08009a24(); | FUN_08009a24(); | VERIFIED_STATIC |
| [D-41] | AT | decomp | verified-run/evidence/decompiled/08007f20.c | line 30 | 08007f20 | FUN_08005192(iVar1 + uVar5,param_2,uVar6); | iVar4 = FUN_08005192(iVar1 + uVar5,param_2,uVar6); | VERIFIED_STATIC |
| [D-42] | AT | decomp | verified-run/evidence/decompiled/08007f20.c | line 26 | 08007f20 | FUN_0800614e(200); | FUN_0800614e(200); | VERIFIED_STATIC |
| [D-43] | AT | decomp | verified-run/evidence/decompiled/08007f20.c | line 23 | 08007f20 | iVar1 = DAT_08007fd4; | iVar1 = DAT_08007fd4; | VERIFIED_STATIC |
| [D-44] | AT | decomp | verified-run/evidence/decompiled/080087fc.c | line 21 | 080087fc | *(undefined *)(DAT_08008960 + 0xf) = 1; | *(undefined *)(DAT_08008960 + 0xf) = 1; | VERIFIED_STATIC |
| [D-45] | AT | decomp | verified-run/evidence/decompiled/080087fc.c | line 22 | 080087fc | FUN_08007f20(&DAT_08008964 | FUN_08007f20(&DAT_08008964,&DAT_0800895c,100,1); | VERIFIED_STATIC |
| [D-46] | AT | decomp | verified-run/evidence/decompiled/080087fc.c | line 24 | 080087fc | FUN_08007f20(&DAT_08008970 | bVar3 = FUN_08007f20(&DAT_08008970,&DAT_0800896c,500,1); | VERIFIED_STATIC |
| [D-47] | AT | decomp | verified-run/evidence/decompiled/080087fc.c | line 44 | 080087fc | FUN_08007f20(s_AT_FTCPTO_300_080089c0 | bVar3 = FUN_08007f20(s_AT_FTCPTO_300_080089c0,&DAT_08008974,6000,1); | VERIFIED_STATIC |
| [D-48] | AT | decomp | verified-run/evidence/decompiled/080087fc.c | line 46 | 080087fc | FUN_08007f20(s_AT_FMAXSK_1_080089d0 | bVar3 = FUN_08007f20(s_AT_FMAXSK_1_080089d0,&DAT_08008974,6000,1); | VERIFIED_STATIC |
| [D-49] | AT | decomp | verified-run/evidence/decompiled/080087fc.c | line 48 | 080087fc | FUN_08007f20(s_AT_RELD_08008978 | bVar3 = FUN_08007f20(s_AT_RELD_08008978,&DAT_08008974,7000,1); | VERIFIED_STATIC |
| [D-50] | AT | decomp | verified-run/evidence/decompiled/080087fc.c | line 56 | 080087fc | FUN_08007f20(s_AT_FASSID_08008990 | bVar3 = FUN_08007f20(s_AT_FASSID_08008990,puVar2,4000,0); | VERIFIED_STATIC |
| [D-51] | AT | decomp | verified-run/evidence/decompiled/080087fc.c | line 58 | 080087fc | FUN_08007f20(s_AT_ENTM_0800899c | FUN_08007f20(s_AT_ENTM_0800899c,&DAT_0800895c,100,1); | VERIFIED_STATIC |
| [D-52] | USB-FEED | decomp | verified-run/evidence/decompiled/08006198.c | line 13 | 08006198 | FUN_08007d78(*(undefined *)(iVar1 + uVar2),0); | FUN_08007d78(*(undefined *)(iVar1 + uVar2),0); | VERIFIED_STATIC |
| [D-53] | USB-FEED | decomp | verified-run/evidence/decompiled/08006198.c | line 8 | 08006198 | FUN_08007ba0(DAT_080061c4,0x98,0x40); | FUN_08007ba0(DAT_080061c4,0x98,0x40); | VERIFIED_STATIC |
| [D-54] | KEYS | decomp | verified-run/evidence/decompiled/0800720c.c | line 20 | 0800720c | 0xc000 | uVar1 = (undefined2)(uVar4 & 0xc000); | VERIFIED_STATIC |
| [D-55] | KEYS | decomp | verified-run/evidence/decompiled/08007090.c | line 109 | 08007090 | FUN_08006b48(0x390,DAT_08007204,8); | FUN_08006b48(0x390,DAT_08007204,8); | VERIFIED_STATIC |
| [D-56] | KEYS | decomp | verified-run/evidence/decompiled/08007090.c | line 110 | 08007090 | FUN_0800a0c0(*pcVar6); | FUN_0800a0c0(*pcVar6); | VERIFIED_STATIC |
| [D-57] | KEYS | decomp | verified-run/evidence/decompiled/08007090.c | line 99 | 08007090 | uVar8 - 0x7303 == 0xcfd | else if (((int)(uVar8 - 0x7303) < 0x7dff) && (uVar8 - 0x7303 == 0xcfd)) { | VERIFIED_STATIC |
| [D-58] | KEYS | decomp | verified-run/evidence/decompiled/08007090.c | line 79 | 08007090 | 0x2000 && (uVar8 == 0x4000) | ((uVar8 != 0x2000 && (uVar8 == 0x4000)))) { | VERIFIED_STATIC |
| [D-59] | PC13 | decomp | verified-run/evidence/decompiled/0800c1ec.c | line 126 | 0800c1ec | uVar12 = FUN_08006690(DAT_0800c454); | uVar12 = FUN_08006690(DAT_0800c454); | VERIFIED_STATIC |
| [D-60] | KEYS | decomp | verified-run/evidence/decompiled/0800c1ec.c | line 156 | 0800c1ec | FUN_08007370(); | FUN_08007370(); | VERIFIED_STATIC |
| [D-61] | EXTI | decomp | verified-run/evidence/decompiled/080063f8.c | line 9 | 080063f8 | if (2 < *DAT_08006420) | if (2 < *DAT_08006420) { | VERIFIED_STATIC |
| [D-62] | EXTI | decomp | verified-run/evidence/decompiled/080063f8.c | line 10 | 080063f8 | *DAT_08006424 = 1; | *DAT_08006424 = 1; | VERIFIED_STATIC |
| [D-63] | I2C | decomp | verified-run/evidence/decompiled/080067e0.c | line 12 | 080067e0 | FUN_08006a68(0xa0); | FUN_08006a68(0xa0); | VERIFIED_STATIC |
| [D-64] | I2C | decomp | verified-run/evidence/decompiled/080069a0.c | line 20 | 080069a0 | FUN_08006a68(0xa1); | FUN_08006a68(0xa1); | VERIFIED_STATIC |
| [D-65] | I2C | decomp | verified-run/evidence/decompiled/080069a0.c | line 15 | 080069a0 | FUN_08006a68(param_3 >> 8); | FUN_08006a68(param_3 >> 8); | VERIFIED_STATIC |
| [D-66] | I2C | decomp | verified-run/evidence/decompiled/080067e0.c | line 15 | 080067e0 | FUN_08006a68(param_3 >> 8); | FUN_08006a68(param_3 >> 8); | VERIFIED_STATIC |
| [X-01] | US3-TX | xref | verified-run/evidence/listing.tsv | xref 20000170 |  | 0800583a 08005848 08005896 080058a4 080058ce 08007d82 08007d88 08009888 | writer closure: 08007d88 is the only write of state+0x12; other hits are reads/compares | VERIFIED_STATIC |
| [X-02] | AT | xref | verified-run/evidence/listing.tsv | xref 20000732 |  | 08007f36 08007f84 | AT echo buffer: only two refs in whole listing, both in 08007f20; no writer anywhere | VERIFIED_STATIC |
| [X-03] | PC13 | xref | verified-run/evidence/listing.tsv | xref 2000000a |  | 08000ef6 08000ff6 08001062 08003d0c 0800c396 0800c3e8 0800c3ee 0800c3f4 | PC13 low counter refs: app refs only in main 0800c1ec; bootloader refs exist in boot region | VERIFIED_STATIC |
| [X-04] | PC13 | xref | verified-run/evidence/listing.tsv | xref 2000000c |  | 08000ef2 08000ff2 0800105e 08003d0a 0800c386 0800c38c 0800c392 0800c3e6 | PC13 high counter refs: app refs only in main 0800c1ec; bootloader refs exist in boot region | VERIFIED_STATIC |
| [X-05] | EXTI | xref | verified-run/evidence/listing.tsv | xref 2000003c |  | 08000ee8 08000eec 08001006 0800100a 08001072 08001076 080015c6 08006216 0800621a 08006338 0800633c 080063a4 080063a8 08006fb8 | shared EXTI counter refs: handlers + bootloader only | VERIFIED_STATIC |
| [X-06] | EXTI | xref | verified-run/evidence/listing.tsv | xref 2000003e |  | 080061f8 080061fc 08006356 0800635a 080063c2 080063c6 08006fbc | shared EXTI flag refs: handlers + bootloader only | VERIFIED_STATIC |
| [X-07] | EXTI | xref | verified-run/evidence/listing.tsv | xref 20000036 |  | 08000efa 08000ffa 08001066 0800620a 0800634a 080063b6 | shared EXTI status refs: handlers + bootloader only | VERIFIED_STATIC |
| [X-08] | EXTI | xref | verified-run/evidence/listing.tsv | xref 20000024 |  | 08003018 08003044 0800304e 08003066 0800306e 08003080 08003088 080030a2 080030a8 0800311a 0800640c 08006410 | EXTI9_5 flag refs: bootloader main 08002f58 reads/writes + app handler 08006410 writes; no app reader | VERIFIED_STATIC |
<!-- END CITATION REGISTER -->
