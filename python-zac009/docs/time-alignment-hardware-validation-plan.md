# ZAC-009 time-alignment hardware validation plan (future only)

Status: **NOT EXECUTED — PENDING OPERATOR APPROVAL**

This document lists future operator-run validation only. No hardware, USB/HID,
UART, EEPROM write, firmware flashing, GPIO injection, preset change, or
fuzzing has been performed by the static workers.

## Operator and approvals

- Operator: equipment owner/operator only; explicit `PENDING OPERATOR APPROVAL`
  is required before any run.
- Scope: observe and record only approved panel/USART/indicator behavior for
  the candidate fields identified in `time-alignment-analysis.md`; no write
  commands or firmware/preset updates without a separate approved task.
- Dependency: no PXE-DSP AV1.08 dependency; if PXE material is absent it
  remains `PENDING/BLOCKED` and is not needed to start or stop this plan.

## Continuous recording once owner runs it

- Once the operator starts a run, recording must be continuous from before the
  first interaction until after the last interaction (no cherry-picked frames).
- Capture: timestamps, operator action, observed panel/indicator state, and
  the static-candidate address/value where observable; preserve raw logs
  unedited alongside a checksum.
- Keep a run log with start/end times, operator identity, firmware/version,
  and stop reason.

## Stop conditions

Stop immediately and preserve logs if any of the following occurs:

- unexpected preset change, persistent state change, or EEPROM write;
- device reboot, hang, panic, or loss of communication;
- operator requests stop, or any step would require flash/GPIO/UART injection;
- recording is interrupted or timestamps/checksums cannot be guaranteed.

## Future two-channel oscilloscope procedure

Status: **NOT EXECUTED — PENDING OPERATOR APPROVAL**

### Equipment and current limitation

- Dual-channel handheld oscilloscope owned by the operator. **Only one probe is
  currently available**; a second probe (and ground lead) is required to
  measure the relative delay between two channels at the same time. Do not
  start until the second probe is available and the run is explicitly
  approved.
- Two RCA line-level outputs: one reference channel and one channel under
  test.
- Repeatable signal source: a pulse or burst generator (or a fixed tone gated
  into a repeatable pulse/burst) feeding the same input that routes to both
  measured channels, so the output edges are comparable.

### Probe setup

- Probe 1 on the reference channel RCA line-level output; Probe 2 on the
  modified channel RCA line-level output. Record which physical channel each
  probe is on.
- Common ground between scope and amplifier signal ground; use the same probe
  attenuation (1x/10x) and channel settings (vertical scale, DC coupling) on
  both channels and record them, so a vertical mismatch cannot masquerade as a
  timing difference.

### Signal source and trigger

- Feed a repeatable short pulse or tone burst with a sharp leading edge into an
  input routed to both measured channels.
- Trigger on the reference-channel edge (rising edge, normal or single-shot
  mode, trigger level near mid-amplitude). Verify trigger stability before
  trusting any delta; discard jittered captures and re-capture.

### Suggested test delays (only after the protocol and a read/write step are separately approved)

- `0 ms` (baseline, value unchanged)
- `1 ms`
- `2 ms`
- `5 ms`
- Restore the original value (the exact pre-test value, read back and
  recorded), then re-measure to confirm the baseline is restored.

### Measurement and expected waveform

- Measure the relative delay between the reference channel and the modified
  channel from one captured burst (leading edge to corresponding leading edge).
- Expected waveform: the modified-channel burst should be a copy of the
  reference burst shifted later in time by approximately the commanded delay
  (0 ms and post-restore edges coincide within scope/measurement resolution).
  An amplitude change, clipping, or no observable shift is not evidence of a
  delay.
- Repeat each setting at least three times; record mean and spread. If no
  relative shift is visible at 1/2/5 ms, report that honestly as no observed
  effect instead of interpreting noise.

### Safety, state capture/backup and restore plan

- No writes occur without explicit operator approval; static workers send no
  commands.
- Before any value change: read back and record all affected parameters/slot
  state (raw bytes and displayed values), capture raw logs/screenshots, and
  save the current preset/state so it can be restored.
- Change one field at a time in increasing delay order and record the exact
  command/payload plus the readback value for each step.
- Restore the original value(s)/state at the end of the sequence, read back to
  confirm equality with the saved baseline, and re-measure the 0 ms baseline.
- Stop immediately under the stop conditions above (unexpected preset change,
  persistent state change, EEPROM write, reboot, hang, loss of communication,
  or any step that would require flash/GPIO/UART injection).

## Acceptance boundary

Static conclusions remain `VERIFIED_STATIC` for instruction/byte absence and
`HYPOTHESIS`/`UNKNOWN` for field meaning until an approved operator run is
recorded and reviewed. Do not treat this plan as evidence that any run occurred.
