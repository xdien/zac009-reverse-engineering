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

## Acceptance boundary

Static conclusions remain `VERIFIED_STATIC` for instruction/byte absence and
`HYPOTHESIS`/`UNKNOWN` for field meaning until an approved operator run is
recorded and reviewed. Do not treat this plan as evidence that any run occurred.
