import { describe, expect, it, vi } from "vitest";

import autoEqProposalGolden from "../../contracts/auto_eq_proposal.json";
import {
  ANALYTICS_STORAGE_NOTE,
  MAX_CSV_CONTENT_BYTES,
  MAX_WAV_BASE64_BYTES,
  SYNTHETIC_DEMO_CSV,
  arrayBufferToBase64,
  base64EncodedLength,
  copyTextToClipboard,
  downloadTextExport,
  encodePcm16MonoWav,
  extractAutoEqPerRegions,
  formatFixed,
  formatNumber,
  makeSyntheticImpulseSamples,
  parseFiniteNumberInput,
  parseGridInput,
  syntheticImpulseWavBase64,
  textByteLength,
} from "../components/analysis/analysisUtils";

function decodeBase64(value: string): Uint8Array {
  const binary = atob(value);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
}

describe("analysis client utilities", () => {
  it("parses strict finite numbers and rejects hex/NaN/Infinity/empty", () => {
    expect(parseFiniteNumberInput("")).toEqual({
      valid: false,
      empty: true,
      value: null,
    });
    expect(parseFiniteNumberInput("   ")).toEqual({
      valid: false,
      empty: true,
      value: null,
    });
    expect(parseFiniteNumberInput("48000")).toEqual({
      valid: true,
      empty: false,
      value: 48000,
    });
    expect(parseFiniteNumberInput("-1.25e2")).toEqual({
      valid: true,
      empty: false,
      value: -125,
    });
    for (const bad of ["abc", "0x10", "Infinity", "NaN", "1,000", "1e"]) {
      expect(parseFiniteNumberInput(bad), bad).toEqual({
        valid: false,
        empty: false,
        value: null,
      });
    }
  });

  it("measures UTF-8 bytes and base64 encoded lengths", () => {
    expect(textByteLength("abc")).toBe(3);
    expect(textByteLength("é")).toBe(2);
    expect(MAX_CSV_CONTENT_BYTES).toBe(2 * 1024 * 1024);
    expect(MAX_WAV_BASE64_BYTES).toBe(4 * 1024 * 1024);
    expect(ANALYTICS_STORAGE_NOTE).toMatch(/in memory/i);
    expect(ANALYTICS_STORAGE_NOTE).toMatch(/not persisted|nothing is persisted/i);
    for (const bytes of [0, 1, 2, 3, 4, 100, 31_457]) {
      expect(base64EncodedLength(bytes)).toBe(Math.ceil(bytes / 3) * 4);
    }
    expect(base64EncodedLength(3 * 1024 * 1024)).toBe(MAX_WAV_BASE64_BYTES);
    expect(base64EncodedLength(3 * 1024 * 1024 + 1)).toBeGreaterThan(
      MAX_WAV_BASE64_BYTES,
    );
  });

  it("round-trips ArrayBuffer bytes to strict base64", () => {
    const bytes = new Uint8Array([0, 1, 2, 250, 251, 252, 253, 254, 255]);
    const base64 = arrayBufferToBase64(bytes.buffer);
    expect(decodeBase64(base64)).toEqual(bytes);
    expect(arrayBufferToBase64(new ArrayBuffer(0))).toBe("");
    const large = new Uint8Array(70_000);
    for (let index = 0; index < large.length; index += 1) {
      large[index] = index % 251;
    }
    const largeBase64 = arrayBufferToBase64(large.buffer);
    expect(largeBase64.length).toBe(base64EncodedLength(large.length));
    expect(decodeBase64(largeBase64)).toEqual(large);
  });

  it("encodes a valid mono 16-bit PCM WAV and synthetic impulses", () => {
    const samples = makeSyntheticImpulseSamples(128, 64, 1);
    expect(samples).toHaveLength(128);
    expect(samples[64]).toBe(1);
    expect(samples.filter((value) => value !== 0)).toHaveLength(1);
    const wav = encodePcm16MonoWav(samples, 48_000);
    const view = new DataView(wav.buffer, wav.byteOffset, wav.byteLength);
    expect(String.fromCharCode(...wav.slice(0, 4))).toBe("RIFF");
    expect(String.fromCharCode(...wav.slice(8, 12))).toBe("WAVE");
    expect(view.getUint16(20, true)).toBe(1);
    expect(view.getUint16(22, true)).toBe(1);
    expect(view.getUint32(24, true)).toBe(48_000);
    expect(view.getUint16(34, true)).toBe(16);
    expect(view.getUint32(40, true)).toBe(256);
    expect(wav.byteLength).toBe(44 + 256);
    expect(view.getInt16(44 + 64 * 2, true)).toBe(32767);
    const base64 = syntheticImpulseWavBase64(128, 64, 1);
    const decoded = decodeBase64(base64);
    expect(Array.from(decoded.slice(0, 4))).toEqual([82, 73, 70, 70]);
  });

  it("parses and validates the analysis grid strictly", () => {
    expect(parseGridInput("100, 200, 400, 800").frequencies).toEqual([
      100, 200, 400, 800,
    ]);
    expect(parseGridInput("100 200 400 800").frequencies).toEqual([
      100, 200, 400, 800,
    ]);
    expect(parseGridInput("").error).toMatch(/required/i);
    expect(parseGridInput("100,200,400").error).toMatch(/at least 4/i);
    expect(parseGridInput("100,200,200,400").error).toMatch(/strictly increasing/i);
    expect(parseGridInput("400,300,200,100").error).toMatch(/strictly increasing/i);
    expect(parseGridInput("100,200,abc,400").error).toMatch(/finite number/i);
    expect(parseGridInput("0,100,200,400").error).toMatch(/> 0 Hz/);
    const tooMany = Array.from({ length: 2049 }, (_, index) => index + 1).join(",");
    expect(parseGridInput(tooMany).error).toMatch(/2048-point cap/i);
  });

  it("formats numbers safely and extracts per-region metrics from proposal JSON", () => {
    expect(formatNumber(null)).toBe("—");
    expect(formatNumber(Number.NaN)).toBe("—");
    expect(formatFixed(3.14159, 3)).toBe("3.142");
    expect(formatFixed(null, 2)).toBe("—");
    const regions = extractAutoEqPerRegions(autoEqProposalGolden.proposalJson);
    expect(regions.length).toBeGreaterThan(0);
    expect(regions[0]).toMatchObject({
      region: "bass",
      pointCount: 2,
    });
    expect(regions[0].baselineRmsDb).toBeTypeOf("number");
    expect(regions[0].proposedRmsDb).toBeTypeOf("number");
    expect(extractAutoEqPerRegions(null)).toEqual([]);
    expect(extractAutoEqPerRegions("not-json")).toEqual([]);
    expect(extractAutoEqPerRegions("{}")).toEqual([]);
  });

  it("contains clearly labeled synthetic CSV metadata", () => {
    expect(SYNTHETIC_DEMO_CSV).toMatch(/SYNTHETIC-demo-response-not-hardware-capture/);
    expect(SYNTHETIC_DEMO_CSV).toMatch(/not-measured/);
    expect(SYNTHETIC_DEMO_CSV).toMatch(/frequency_hz,magnitude_db/);
  });

  it("copies via clipboard or legacy fallback and reports failures", async () => {
    const writeText = vi.fn(async () => undefined);
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText },
    });
    await expect(copyTextToClipboard("hello")).resolves.toBe(true);
    expect(writeText).toHaveBeenCalledWith("hello");

    writeText.mockRejectedValueOnce(new Error("denied"));
    const execCommand = vi.fn((command: string) => command === "copy");
    Object.defineProperty(document, "execCommand", {
      configurable: true,
      value: execCommand,
    });
    await expect(copyTextToClipboard("fallback")).resolves.toBe(true);
    expect(execCommand).toHaveBeenCalledWith("copy");

    writeText.mockRejectedValueOnce(new Error("denied"));
    execCommand.mockReturnValueOnce(false);
    await expect(copyTextToClipboard("nope")).resolves.toBe(false);
  });

  it("prepares browser-side downloads and has an unavailable fallback", () => {
    const originalCreate = URL.createObjectURL;
    const originalRevoke = URL.revokeObjectURL;
    const createObjectURL = vi.fn(() => "blob:test");
    const revokeObjectURL = vi.fn();
    Object.defineProperty(URL, "createObjectURL", {
      configurable: true,
      value: createObjectURL,
    });
    Object.defineProperty(URL, "revokeObjectURL", {
      configurable: true,
      value: revokeObjectURL,
    });
    const click = vi
      .spyOn(HTMLAnchorElement.prototype, "click")
      .mockImplementation(() => undefined);
    try {
      const message = downloadTextExport(
        "../unsafe/export.json",
        "{}",
        "application/json",
      );
      expect(message).toMatch(/Download prepared: \.\._unsafe_export\.json/);
      expect(createObjectURL).toHaveBeenCalledTimes(1);
      expect(click).toHaveBeenCalledTimes(1);
      expect(revokeObjectURL).toHaveBeenCalledWith("blob:test");

      Object.defineProperty(URL, "createObjectURL", {
        configurable: true,
        value: undefined,
      });
      const fallback = downloadTextExport("x.csv", "a,b", "text/csv");
      expect(fallback).toMatch(/Browser download unavailable/);
      expect(fallback).toMatch(/use Copy/i);
    } finally {
      click.mockRestore();
      Object.defineProperty(URL, "createObjectURL", {
        configurable: true,
        value: originalCreate,
      });
      Object.defineProperty(URL, "revokeObjectURL", {
        configurable: true,
        value: originalRevoke,
      });
    }
  });
});
