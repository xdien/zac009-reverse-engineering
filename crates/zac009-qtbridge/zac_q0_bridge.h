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

/* Q1-01: nominal response JSON for one channel (0-based index 0..=9 =
 * H1..H10) of the live snapshot: {schema_version, snapshot_generation,
 * channel, block_index, response:{model_status:"nominal_unmeasured",
 * measured:false, source, sample_rate_hz, sample_rate_status, gain_db,
 * gain_included, hpf_present, lpf_present, crossover_markers,
 * combined_status, excluded_components, assumptions, frequencies_hz,
 * traces:{peq_db,hpf_db,lpf_db,combined_db}}}. Traces are the shared
 * nominal model (48 kHz assumed sample rate, RBJ PEQ cascade, nominal
 * 2nd-order Butterworth crossover magnitude from decoded cutoffs only);
 * never a measurement. Out-of-range/disconnected returns explicit
 * model_status:"unavailable" with an error — never a neighbour's curve. */
char *zac_q0_channel_response_json(int channel_index);

/* Q1-01: read-only H1 export JSON of the verified 15-block set from the
 * current coherent session: group 0x03 blocks 0..=4 (288 B) + group 0x04
 * blocks 0..=9 (296 B), slot 0. Document: {export_schema_version:1,
 * schema:"zac009-h1-export-v1", status:"complete"|"partial"|"invalid",
 * complete, mode, simulated, source, firmware, snapshot_generation,
 * started_utc/finished_utc, blocks:[{bank_group,bank,index,block,
 * expected_size,live_ram_address,channel,actual_size,sha256,hex,status,
 * error?,reason?}], channels:[decoded H1..H10 incl. response traces],
 * read_only:true, evidence:{...}}. Failed reads stop the sweep and are
 * explicit failed/not_attempted rows (no hex/sha256) — missing data is
 * never synthesised. Disconnected returns status "invalid". */
char *zac_q1_export_h1_json(void);

/* Alias of zac_q1_export_h1_json (Q0-prefix naming). */
char *zac_q0_export_h1_json(void);

/* Q1-02 generic service entry points (see docs/architecture/q1-02-backend-api.md).
 * Request JSON: {"command":"<name>","args":{...}}. Always returns heap
 * JSON (structured errors included) or NULL on allocation failure/panic;
 * free with zac_q0_free. */
char *zac_q1_command_json(const char *request_json);
/* Full Q1 state document (snapshot + draft + capabilities). */
char *zac_q1_state_json(void);

#ifdef __cplusplus
}
#endif

#endif /* ZAC_Q0_BRIDGE_H */
