# ADR-0002 — Transport contract and session concurrency

- Status: Accepted (Phase 0)
- Date: 2026-12-27
- Owners: Architecture / lead

## Context

The verified MLPH-EV1.03 transport is USB HID with 64-byte report chunks. A
blocking HID backend cannot run on the Tauri/UI main thread. A later mobile or
Bluetooth transport may use a different byte codec, so HID assumptions must not
leak into the core domain.

The MCU-side reverse-engineering evidence establishes:
- USB HID reports are framed as 64-byte chunks with no report-ID byte in the
  verified path; host/device frames use `77 77 77 EE` sync.
- The MCU ACK is local after USART2 transmission and is not proof that the DSP
  applied a record. ACK, readback, measured effect and persistence are distinct.

## Decision

### Transport

Use a synchronous `Transport` trait at the application boundary:

- `identity()`, `state()`, `send(message, timeout)`, `receive(timeout)` and
  `close()`, with typed `TransportError` variants.
- Messages are bounded (`MAX_MESSAGE_BYTES`); the adapter owns its framing.
- The local desktop USB adapter (Phase 2) owns report IDs, 64-byte report
  fragmentation and HID timeouts. It MUST NOT expose raw arbitrary shell/HID
  commands to the frontend.
- A timeout after sending does **not** authorize an automatic retry: delivery
  state is unknown until the session reads back or disconnects.
- Future BLE/SPP adapters implement their own discovered framing and codec;
  they reuse the trait/session model, not USB HID byte layouts.

### Concurrency and session

Choose a **dedicated I/O worker thread + synchronous core session** for the
desktop app rather than an async runtime in the domain crates:

- Every physical device has one owning session/worker; no two operations or
  agents share a live transport concurrently.
- Tauri commands send typed requests to the worker and receive typed results;
  the UI thread never calls blocking HID directly.
- The worker serializes one request/response transaction at a time, matches the
  7-byte response key/context, enforces deadlines and drops stale/late
  responses rather than applying them to a newer plan.
- Disconnect/close wakes/terminates pending work; pending writes freeze and
  are never replayed automatically on reconnect.
- Mock/simulator transports run the same synchronous session in tests.

This favors deterministic tests and small dependencies over an async core. If
a later platform adapter is inherently async, it can run behind the same worker
boundary; the domain contract does not change.

## Consequences

- No `tokio`/async runtime is needed in Phase 1 protocol/core crates.
- A blocked send/receive can be bounded only as well as the chosen HID backend
  supports; the worker isolates UI responsiveness and is testable with a mock.
- Write ambiguity must be represented explicitly in session result states
  (`UnknownAfterTimeout`, `Partial`, etc.) rather than converted to success.
- **Cancellation boundary (Phase 1/2):** `close()` alone cannot interrupt a
  blocking `receive()` on another thread; the worker may only cancel between
  calls unless the concrete adapter exposes a pollable handle or a bounded
  interrupt. Phase 1/2 must implement/test an explicit cancellation token or
  nonblocking poll strategy before claiming immediate disconnect cancellation.
- **Payload/message bound:** `MAX_PAYLOAD = 65_535` in the protocol crate is the
  wire-format u16 limit, not an accepted transport job size. The transport
  layer caps one byte message at `MAX_MESSAGE_BYTES = 4096`; core adapters must
  reject encoded requests exceeding the transport bound before send and never
  assume unbounded payloads are accepted by USB/Bluetooth.
