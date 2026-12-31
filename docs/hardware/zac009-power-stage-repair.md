# ZAC-009 power-stage repair — owner-reported record

**Status:** owner-reported only. Not formal hardware acceptance.
**Provenance:** reported by the device owner (directive
`Q1_Finalization__Q2_Readi.txt`, 2026-12-31). No independent measurement,
log, or photo evidence is attached to this record, and no agent
performed or witnessed any hardware work.

## What the owner reports

- The owner reports a **successful ZAC-009 power-stage repair**.
- Outputs **H1–H4 use TDA7850** power amplifiers.
- Output mapping: **H1 = OUT4, H2 = OUT3, H3 = OUT1, H4 = OUT2**.
- A **DC offset** present on **H2, H3, and H4** was addressed by
  **replacing their input coupling capacitors with 4.7 µF**.
- The owner reports the device now works better: **no speaker cone
  displacement from DC**, and **significantly lower temperature**.
- The owner observes **H1–H4 are lower volume than H5–H10**. Whether this
  is a hardware gain difference between the TDA7850 outputs (H1–H4) and
  the H5–H10 outputs is a **HYPOTHESIS** — it has **not** been confirmed
  by measurement.

## What this record does not claim

- **Not formal hardware acceptance.** No instrumented measurement
  (DC voltage at outputs, per-channel gain, temperature readings) backs
  these observations.
- **Physical safety / repair correctness not independently verified.**
  Capacitor values, polarity, ratings, soldering, and thermal behaviour
  under load have not been inspected by anyone but the owner.
- **No change to verified software/DSP evidence.** This repair record
  does not alter the verified DSP maps, limiter/unknown-record status,
  routing/gain/delay evidence, or any codec range in
  `zac009-core`/`zac009-analysis`. ACK ≠ RAM readback ≠ measured audio
  effect ≠ verified EEPROM persistence remains the rule; a hardware
  repair observation changes none of those states.
- **No authorization implied.** Recording this repair does not authorize
  H1/H2 hardware operations, firmware work, or publication.

## Recommended follow-up (Q2-08 in `q2-readiness.md`; not performed here)

A written measurement protocol, executed by the owner when ready:

1. **DC offset:** measure DC voltage at each of H1–H4 outputs (and H5–H10
   as controls) with inputs at silence; record instrument and values.
2. **Relative gain:** with identical DSP settings (use the H1 export to
   prove settings equality), measure output level per channel H1–H4 vs
   H5–H10 to test the lower-volume hypothesis.
3. **Temperature:** record amplifier temperatures before/after extended
   operation under a stated load, with ambient temperature noted.
4. **Recording format:** raw values + instrument + conditions, filed as
   owner-reported evidence unless independently instrumented; the
   gain-difference label stays HYPOTHESIS until such data exists.
