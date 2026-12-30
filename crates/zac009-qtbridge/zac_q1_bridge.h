/* ZAC Studio Q1 Qt/QML bridge — C ABI (shared Rust service, Q1-02).
 *
 * Generic JSON command/state entry points over the Q0 read-only session:
 *   zac_q1_command_json({"command":"...","args":{...}})
 *   zac_q1_state_json()
 * Every function returns a heap-allocated UTF-8 JSON string owned by the
 * caller (release with zac_q0_free), or NULL on allocation failure/panic.
 * The bridge never crashes the host process and never sends a write (A1)
 * frame: there is no A1/write API in this crate. Physical-commit commands
 * (apply_to_device, restore_to_device, preset_restore_to_device, ...) are
 * always refused in Rust with error code "E_H2_NOT_REQUESTED" (H2 hardware
 * writes NOT_REQUESTED in Q1). Draft editing (simulator + REAL preview) is
 * the only editing path and never touches the immutable snapshot.
 *
 * Threading: calls are serialized by a Rust mutex inside the bridge;
 * nevertheless call Qt APIs from the GUI thread and keep an explicit
 * connect/disconnect + generation state machine in C++/QML (the bridge
 * owns the session, snapshot, draft and source of truth; the UI holds
 * display state only). Mutating commands accept "expected_generation"
 * to reject stale UI actions (E_STALE_GENERATION).
 *
 * Contracts: docs/architecture/q1-02-backend-api.md
 * Q0 entry points (zac_q0_*) remain available and unchanged.
 */
#ifndef ZAC_Q1_BRIDGE_H
#define ZAC_Q1_BRIDGE_H

#ifdef __cplusplus
extern "C" {
#endif

/* Free a string returned by any zac_q0_* or zac_q1_* function.
 * Defined in zac_q0_bridge.h (zac_q0_free); linking both headers is fine. */

/* Generic Q1 command dispatch. Request JSON:
 *   {"command":"<name>","args":{...}}
 * Commands: get_state, get_capabilities, connect, disconnect,
 * take_snapshot, set_peq_band, set_output, set_delay_raw,
 * set_crossover_freq, set_routing_lane, copy_channel, revert_draft,
 * reset_draft, undo_draft, redo_draft, get_draft, get_routing,
 * channel_response, export_h1, measurement_import_csv,
 * measurement_import_wav, measurement_demo, measurement_list,
 * measurement_preview, measurement_delete, auto_eq_propose,
 * auto_eq_preview_to_draft, auto_ta_manual, auto_ta_acoustic,
 * auto_ta_preview_to_draft, preset_save, preset_list, preset_get,
 * preset_load, preset_delete, preset_rename, preset_export,
 * preset_import, preset_compare, diagnostics.
 * Physical-commit commands (apply_to_device et al.) return
 * {"ok":false,"error":{"code":"E_H2_NOT_REQUESTED",...}}.
 * Malformed/unknown commands return structured JSON errors, never crash. */
char *zac_q1_command_json(const char *request_json);

/* Full Q1 state document: {ok, q1_schema_version:2, schema_version,
 * mode, simulated, connection{state,error,vid_pid,serial,transport,
 * firmware,read_only,connection_id,connected_at_unix_ms}, source,
 * snapshot_generation, snapshot{present,generation,...,has_h1_export_data},
 * globals, channels[10 decoded incl. routing+response], draft{present,
 * source_snapshot_generation,origin,dirty_count,
 * per_channel_changed_fields,field_origins,channels,history},
 * dirty_count, capabilities{real_apply_blocked:true,...}, events,
 * log_text, read_only_hardware:true, evidence{...}}. */
char *zac_q1_state_json(void);

#ifdef __cplusplus
}
#endif

#endif /* ZAC_Q1_BRIDGE_H */
