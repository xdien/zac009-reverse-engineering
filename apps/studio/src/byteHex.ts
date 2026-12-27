/**
 * Small, pure byte/hex helpers for local-draft RMW previews.
 *
 * These helpers only compute proposed record/block hex previews in the
 * frontend; they never send bytes to a backend or device. Unknown/padding
 * bytes not named in a patch are preserved verbatim.
 */

/** Convert a byte array to lowercase hex. */
export function bytesToHex(bytes: readonly number[]): string {
  return bytes
    .map((byte) =>
      Number.isInteger(byte) && byte >= 0 && byte <= 255
        ? byte.toString(16).padStart(2, "0")
        : "",
    )
    .join("");
}

/** Parse an even-length lowercase/uppercase hex string into bytes, or null. */
export function hexToBytes(hex: string): number[] | null {
  if (hex.length % 2 !== 0 || !/^[0-9a-fA-F]*$/.test(hex)) {
    return null;
  }
  const out: number[] = [];
  for (let index = 0; index < hex.length; index += 2) {
    out.push(Number.parseInt(hex.slice(index, index + 2), 16));
  }
  return out;
}

/** Format one byte as `0xNN`. */
export function hexByte(value: number): string {
  return `0x${value.toString(16).padStart(2, "0")}`;
}

export interface U16LePatch {
  /** Byte offset of the little-endian u16 word in the record. */
  offset: number;
  /** Proposed u16 value. */
  value: number;
}

/**
 * Patch u16 little-endian words into an existing record hex, preserving all
 * other bytes (including unknown/padding bytes).
 *
 * Returns `null` when the source hex is malformed or a patch is out of bounds
 * or not a u16 integer. Never clamps.
 */
export function patchU16LeHex(
  originalHex: string,
  patches: readonly U16LePatch[],
): string | null {
  const bytes = hexToBytes(originalHex);
  if (!bytes) {
    return null;
  }
  const out = [...bytes];
  for (const patch of patches) {
    if (
      !Number.isInteger(patch.offset) ||
      !Number.isInteger(patch.value) ||
      patch.value < 0 ||
      patch.value > 0xffff ||
      patch.offset < 0 ||
      patch.offset + 2 > out.length
    ) {
      return null;
    }
    out[patch.offset] = patch.value & 0xff;
    out[patch.offset + 1] = (patch.value >> 8) & 0xff;
  }
  return bytesToHex(out);
}

/** Return the hex of selected byte offsets (for preserved-byte displays). */
export function selectBytesHex(
  recordHex: string,
  offsets: readonly number[],
): string | null {
  const bytes = hexToBytes(recordHex);
  if (!bytes) {
    return null;
  }
  const selected: number[] = [];
  for (const offset of offsets) {
    const byte = bytes[offset];
    if (byte === undefined) {
      return null;
    }
    selected.push(byte);
  }
  return bytesToHex(selected);
}

/** Parse a u16 little-endian word from a record hex, or null. */
export function readU16LeHex(recordHex: string, offset: number): number | null {
  const bytes = hexToBytes(recordHex);
  if (!bytes || offset < 0 || offset + 2 > bytes.length) {
    return null;
  }
  return (bytes[offset] ?? 0) | ((bytes[offset + 1] ?? 0) << 8);
}
