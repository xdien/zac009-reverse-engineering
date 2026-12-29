/* ZAC Studio Q0 Qt/QML bridge — C ABI (read-only).
 *
 * Thin JSON bridge: every function returns a heap-allocated UTF-8 JSON
 * string owned by the caller (release with zac_q0_free), or NULL on
 * allocation failure / internal panic. The bridge never crashes the host
 * process and never sends a write (A1) frame: sessions are read-only
 * (A2 version/global/block reads only, firmware must be MLPH-EV1.03).
 *
 * Threading: calls are serialized by a Rust mutex inside the bridge;
 * nevertheless call Qt APIs from the GUI thread and keep an explicit
 * connect/disconnect state machine in QML/C++ (the bridge owns the
 * session and the source of truth; the UI holds display state only).
 */
#ifndef ZAC_Q0_BRIDGE_H
#define ZAC_Q0_BRIDGE_H

#ifdef __cplusplus
extern "C" {
#endif

/* Optional one-time initialization. Always returns 1. */
int zac_q0_init(void);

/* Free a string returned by any zac_q0_* function. NULL is a no-op. */
void zac_q0_free(char *ptr);

/* Enumerate real Linux hidraw devices (read-only sysfs/uevent inspection;
 * nothing is opened). JSON: {ok, mode:"real", devices:[{vid_pid, vendor_id,
 * product_id, interface, node, report_size, serial, match}], error}. */
char *zac_q0_list_devices(void);

/* Connect explicitly. request_json is a UTF-8 JSON object:
 *   {"mode":"simulator"}  embedded export-01 fixtures (clearly labelled)
 *   {"mode":"real"}       Linux hidraw, firmware-gated to MLPH-EV1.03
 * Any other/missing mode yields a structured JSON error snapshot.
 * Returns the post-connect snapshot JSON (see zac_q0_snapshot). */
char *zac_q0_connect_json(const char *request_json);

/* Disconnect: closes any session and clears all snapshot data. */
char *zac_q0_disconnect(void);

/* Snapshot JSON: {schema_version, mode, simulated, source, fixtures,
 * connection:{state,error,vid_pid,serial,transport,firmware,read_only},
 * vid_pid, serial, transport, firmware, read_only:true,
 * write_policy:"read_only", evidence:{...}, limitations, warnings,
 * events:[{unix_ms,level,message}], log_text,
 * channels:[H1..H10 {key,label,owner_note,gain_db,gain,mute,enabled,
 *   polarity,inverted,delay,delay_ms,delay_us,hpf,lpf,hpf_freq_hz,
 *   lpf_freq_hz,crossover,peq:[{freq_hz,gain_db,q,...}],...}]}.
 * Unknown fields are JSON null with status "unknown"/"unsupported";
 * channel data exists only while connected+ready. */
char *zac_q0_snapshot(void);

/* Diagnostics JSON: sanitized events + copyable log_text + snapshot.
 * Messages never contain host paths/usernames. */
char *zac_q0_diagnostics(void);

#ifdef __cplusplus
}
#endif

#endif /* ZAC_Q0_BRIDGE_H */
