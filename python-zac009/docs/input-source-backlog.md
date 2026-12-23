# Input Source Mapping — Read-Only Backlog (pending hardware validation)

Status in Core SDK v0.1: **read-only**. The only public Input Source API is:

```python
dsp.source.read_raw()      # 8 raw G0 bytes from A2/09/02
dsp.source.get_status()    # decoded G0 view; source label is always UNKNOWN
```

No source-switch/write API exists, no official source names are assigned, and
`A1/09/02` (mode/source write) is **not exposed** by the Core SDK v0.1 facade or
CLI. Do not treat the observed correlation `0x02` ↔ Bluetooth connected /
`0x04` ↔ Bluetooth off as an official mapping; the source value table is
`UNKNOWN`.

## 1. What is established today

| Fact | Level | Evidence |
|---|---|---|
| `G0[0]` is the leading mode/source candidate | UNKNOWN (name) | `source.g0_0`; field matrix |
| Factory default written by `app_restore_settings` when EEPROM magic is missing | `0x04` (VERIFIED_STATIC) | `FUN_08006bc4`, firmware report |
| `A1/09/02` + 8-byte payload writes G0 (all 8 bytes), persists EEPROM `0x390`, drives PB9 GPIO and sends a USART2 message to the peer DSP | VERIFIED_STATIC | `globals-g0-g1-g2.md`, `zac009-eeprom-map` |
| `FUN_0800a0c0` (real mode switch): gates G1 briefly, sends `09/r1`, sets PB9 only for mode 2, sends `09/r0` with the mode byte to the peer | VERIFIED_STATIC | `globals-g0-g1-g2.md` |
| Bench correlation: same unit read `G0[0]=0x04` with Bluetooth off and `0x02` with Bluetooth connected, no mode switch issued | Bench observation (`VERIFIED_RUNTIME` for the correlation only) | TEST-001..TEST-006 reports, owner messages |
| `G0[0]=0x02` audible-output mapping: only H3 audible (degraded state); `0x04`: H1, H2, H5, H6, H7 audible, H3/H4/H8/H10 silent (H8 was sub, H10 was sub before switch) | User listening, one unit | TEST-000-era bench notes, `zac009-eeprom-map` skill |
| `G0[2]` is a flags byte: bit0 set after restore, bit1 mirrors peer status (`status & 0x30`) | VERIFIED_STATIC | `source.g0_flags` |
| The MCU has **no** mode→routing lookup table; mode leaves the MCU only as PB9 GPIO and the USART2 `09/r0` record | VERIFIED_STATIC | `globals-g0-g1-g2.md` |
| Bank 03 is never sent to the peer (USART2 serializer returns immediately for group 3); `block == G0[0]` in Bank 03 is a dead branch | VERIFIED_STATIC | `zac009-eeprom-map` |
| Bluetooth status cannot be queried over USB (no stack/string/opcode in the MCU image) | VERIFIED_STATIC | `globals-g0-g1-g2.md` |
| RCA input, physical source wiring and source priority/auto-switch behaviour | UNKNOWN | no bench evidence |

## 2. Open questions (priority order)

1. **Official value table for `G0[0]`.** Which byte values correspond to which
   physical input (Bluetooth, RCA, USB/other, none)? Do not assign names until a
   controlled test changes only `G0[0]` and a known signal path is observed.
2. **Bluetooth connect/disconnect ↔ G0[0] relationship.** Is the `0x02`/`0x04`
   change a live state driven by the peer/BT status, a persisted mode, or two
   independent effects? Does a BT disconnect restore the previous value?
3. **USART2 frames sent to the peer on a source change.** Capture `09/r0`
   (mode/source record) and any other group-09 traffic at the moment of a
   source transition; identify whether the peer receives the source byte and
   what it does with it.
4. **Relationship with Bank 03.** Does `G0[0]` select a Bank 03 block/record
   (the dead `block == G0[0]` branch hints at "one block per mode"), or is Bank
   03 independent? Requires a read of Bank 03 across source states.
5. **RCA, Bluetooth and other physical inputs.** Identify which inputs exist
   electrically and how each is selected (panel, local key, PB8 override, USB).
6. **Source priority / auto-switch.** Does connecting/disconnecting BT or
   applying an RCA signal switch the source automatically? Which event wins?
7. **All-output effect of a source change.** Which outputs carry which source
   under each `G0[0]` value (repeat listening across H1..H10, not only H8).

## 3. Pending hardware-validation items (do not claim until measured)

- [ ] **HV-IS-01** — Capture a full read-only baseline: `A2/09/02` G0 (and
  A2/09/05 G1, A2/09/06 G2) before and after power-on, BT off → BT on →
  BT off, RCA connected/disconnected, with timestamps and no USB writes.
  Record the complete 24-byte globals snapshot each time.
- [ ] **HV-IS-02** — Controlled `G0[0]` experiment: with the same source/level
  and a known output, change only `G0[0]` via the already-verified `A1/09/02`
  write (existing bench routine), read back G0 and all 10 Bank 04 blocks, and
  log which outputs are audible. Only after this may a value be named.
- [ ] **HV-IS-03** — Capture the USART2 peer frame emitted by `A1/09/02` and by
  `FUN_0800a0c0` (PB9 + `09/r0`/`09/r1`) on a source transition; decode with
  the offline USART2 decoder.
- [ ] **HV-IS-04** — Read Bank 03 blocks 0..4 across the tested `G0[0]` values
  (raw read only, no writes) and compare with the dead `block == G0[0]` branch.
- [ ] **HV-IS-05** — Verify PB9 GPIO state and PB8 override input per source
  value; do not infer electrical behaviour from one pin.
- [ ] **HV-IS-06** — Auto-switch/priority matrix: power-on with BT+RCA present,
  then remove/add each source; record G0[0] and audible output each step.
- [ ] **HV-IS-07** — Per-output source/audibility sweep for each validated
  source value (all 10 outputs, Left/Right, fixed low level; no clipping).
- [ ] **HV-IS-08** — If an EEPROM flush is suspected after a source write,
  power-cycle and re-read G0 before and after; RAM readback alone does not prove
  persistence (slot 0 may flush asynchronously).

Each item must follow the bench protocol: one write per step, no automatic
retry, ACK/echo/XOR/readback/diff, full backup before any write, prepared
rollback, and no factory reset / firmware flash / direct EEPROM write. Until
HV-IS-02 and HV-IS-03 are done, the Core SDK must keep the label `UNKNOWN` and
keep the source API read-only.

## 4. Firmware / protocol anchors for the follow-up

- `A1/09/02` mode/source write, 8-byte G0 payload; real routine
  `FUN_0800a0c0` (gates G1, PB9 for mode 2, USART2 `09/r0`/`09/r1`).
- `G0` storage: RAM `0x200019D8`, EEPROM `0x390`; read via `A2/09/02`.
- `G0[2]` flags: bit0 boot/restore, bit1 peer status (`status & 0x30` from the
  USART2 IRQ).
- `G1[6]` gate affects USART2 serialisation of G1 (forces byte0 to 0 when
  closed); do not confuse it with a source field.
- Bank 03: 5 blocks × 288 bytes; group-3 serializer returns immediately; the
  `block == G0[0]` branch is dead — read as design hint only, never as verified
  source→Bank03 selection.
- Peer USART2 frame: `5A 5A 5A EE 51 01 03 <grp> <p2> <p3> <flag> 08 <d0..d7>
  <p2> <p3> <xor> AA`; group `09` carries G0/G1/G2 by `p3` (0/1/2). This is the
  frame to capture on a source change.
