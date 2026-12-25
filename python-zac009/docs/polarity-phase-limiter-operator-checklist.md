# ZAC-009 Polarity / Phase / Limiter — Operator Checklist

**All hardware steps are NOT EXECUTED — PENDING OPERATOR APPROVAL.**
The operator is away; this checklist is preparation only. Do not run any write
until the operator returns and explicitly approves each step.

## 0. Preconditions

- [ ] Firmware verified as `MLPH-EV1.03`.
- [ ] Two full-range RCA line-level outputs verified; both receive identical
      input audio.
- [ ] EQ, crossover and polarity settings matched between the two outputs.
- [ ] Second oscilloscope probe available and both probes verified.
- [ ] Dual-channel handheld oscilloscope available; probes referenced safely.
- [ ] No speakers connected for initial limiter validation.
- [ ] Never connect oscilloscope ground to BTL speaker terminals.
- [ ] Safe input level/gain confirmed; no clipping in measurement chain.
- [ ] Signal files present under `python-zac009/docs/examples/polarity-phase-limiter/`.
- [ ] `p1_polarity_1khz_stereo.wav`, `l1_limiter_threshold_steps_1khz_stereo.wav`,
      `l2_limiter_attack_release_1khz_stereo.wav`,
      `l3_limiter_channel_independence_1khz_stereo.wav` checksums match manifest.
- [ ] `l1-limiter-transfer-template.csv` available for measurements.
- [ ] Full Bank04 block backup procedure reviewed (296 bytes, JSON + SHA-256).
- [ ] Restoration procedure reviewed; no automatic rollback assumed.
- [ ] Operator approval phrase/step explicitly recorded before each candidate write.

## 1. Baseline (read-only)

- [ ] Read firmware version and capture.
- [ ] Read and verify complete target Bank04 block; save binary + JSON manifest + SHA-256.
- [ ] Read reference block if applicable; save the same artifacts.
- [ ] Record original `r31` (`0x1F`), `r34` (`0x22`), `r35` (`0x23`) bytes.
- [ ] Play P1; record baseline phase relationship, frequency and amplitude for both outputs.
- [ ] Confirm other channels/outputs unaffected by measurement setup.

## 2. P1 — Polarity (candidate `PP-CAND-01`, Bank04 r31 byte 1)

- [ ] Baseline captured and saved.
- [ ] Target field identified: block/channel, record `0x1F`, offset `B+0xF9`,
      payload byte 1; current value recorded.
- [ ] Payload prepared from fresh block read; only byte `B+0xF9` changes.
- [ ] Operator explicitly approves this exact write; record approval.
- [ ] Write performed once; no retry.
- [ ] Complete block read back; verify only approved byte changed.
- [ ] P1 replayed; measure phase (~180° expected), frequency and amplitude.
- [ ] Other channels checked for unintended changes.
- [ ] Original byte/record restored explicitly; readback verified equal to backup.
- [ ] Baseline phase restored and recorded.
- [ ] Status recorded as `NOT_EXECUTED` / `EXECUTED` / `RESTORED_VERIFIED` / `FAILED_STOP`.

## 3. P2 — Continuous phase

- [ ] Confirmed **DEFERRED / NOT PREPARED**: static evidence does not support
      continuous phase; PXE-DSP APP AV1.08 artifact absent.
- [ ] Do not run P2 unless new static evidence is reviewed and added.

## 4. L1 — Limiter threshold (candidates r35 W0/W1/W2; r34 W0/W1/W2/B6)

- [ ] Initial setup has no speakers connected; RCA line-level only.
- [ ] Baseline L1 signal captured; input/output levels recorded at each step
      (`-40, -30, -24, -18, -12, -9, -6, -3 dBFS`).
- [ ] Enable/disable state explicitly recorded; if no enable bit exists, mark
      `ENABLE_CONTROL_UNKNOWN` and compare baseline vs candidate-field only.
- [ ] Candidate field chosen; exact old/new/u16 hex and payload recorded.
- [ ] Operator explicitly approves each candidate write.
- [ ] Read back complete block; verify only approved field changed.
- [ ] Replay L1; fill transfer CSV; run `plot_limiter_transfer.py`.
- [ ] Record estimated threshold, output growth above threshold, clipping check.
- [ ] Restore original record/block; full-block equality verified; status recorded.

## 5. L2 — Attack and release (conditional candidates)

- [ ] Confirm static-supported candidate fields and operator approval before
      any write; units remain `HYPOTHESIS` until measurement.
- [ ] Capture baseline envelope with `l2_limiter_attack_release_1khz_stereo.wav`.
- [ ] Change one attack/release candidate at a time; readback verified.
- [ ] Record gain reduction, attack time, release time, overshoot, recovery.
- [ ] Restore and verify full-block equality.

## 6. L3 — Channel independence

- [ ] Reference channel unchanged; target channel candidate modified only.
- [ ] Use `l3_limiter_channel_independence_1khz_stereo.wav`; capture both outputs.
- [ ] Determine whether gain reduction affects only selected channel or multiple.
- [ ] Readback verified; restore original; verify full block equal to backup.

## 7. Final close-out

- [ ] All test settings restored; full-block readback hashes match backups.
- [ ] Restoration status recorded for every executed write (`RESTORED_VERIFIED`).
- [ ] No presets left modified; no firmware/EEPROM modifications outside approved test.
- [ ] All measurements, payloads, approval timestamps and raw captures archived.
- [ ] `VERIFIED_RUNTIME` only assigned after physical measurement and independent
      review; otherwise keep `HYPOTHESIS`/`UNKNOWN`.
