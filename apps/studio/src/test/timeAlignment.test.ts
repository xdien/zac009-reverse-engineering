import { describe, expect, it } from "vitest";

import {
  CM_PER_MS_AT_20C,
  core48kRawFromDelayMs,
  coreInferredDelayMsFromRaw,
  dcp680DelayMsFromRaw,
  dcp680RawFromDelayMs,
  computeProposedDelays,
  formatDelayValue,
  isPolicyVerifiedTimeRaw,
  roundHalfUp,
  speedOfSoundMps,
  validateTimeRawText,
} from "../timeAlignment";

const channels = ["H1", "H2", "H3"];

function distances(values: Record<string, string>) {
  return {
    H1: values.H1 ?? "0",
    H2: values.H2 ?? "0",
    H3: values.H3 ?? "0",
  };
}

describe("time-alignment local model helpers", () => {
  it("computes speed of sound from the documented temperature formula", () => {
    expect(speedOfSoundMps(20)).toBe(343);
    expect(speedOfSoundMps(20)).toBeCloseTo(343.0, 12);
    expect(speedOfSoundMps(0)).toBeCloseTo(331.0928278982434, 9);
    expect(speedOfSoundMps(30)).toBeCloseTo(348.8011893001113, 9);
    expect(Number.isNaN(speedOfSoundMps(-273.15))).toBe(true);
    expect(Number.isNaN(speedOfSoundMps(-300))).toBe(true);
    expect(Number.isNaN(speedOfSoundMps(Number.NaN))).toBe(true);
  });

  it("separates the two raw interpretations without clamping", () => {
    expect(coreInferredDelayMsFromRaw(0)).toBe(0);
    expect(coreInferredDelayMsFromRaw(48)).toBe(1);
    expect(coreInferredDelayMsFromRaw(20)).toBeCloseTo(0.4166666666666667, 12);
    expect(dcp680DelayMsFromRaw(0)).toBe(0);
    expect(dcp680DelayMsFromRaw(5)).toBe(0.5);
    expect(dcp680DelayMsFromRaw(99)).toBeCloseTo(9.9, 10);
    expect(dcp680DelayMsFromRaw(100)).toBe(10);
    expect(dcp680DelayMsFromRaw(120)).toBe(30);
    expect(CM_PER_MS_AT_20C).toBe(34.3);
  });

  it("encodes raw values with ties-to-even and rejects out-of-range without clamping", () => {
    expect(core48kRawFromDelayMs(0)).toEqual({ value: 0 });
    expect(core48kRawFromDelayMs(1 / 48)).toEqual({ value: 1 });
    expect(core48kRawFromDelayMs(0.5)).toEqual({ value: 24 });
    expect(core48kRawFromDelayMs(1365.3125)).toEqual({ value: 65535 });
    expect("error" in core48kRawFromDelayMs(1365.4)).toBe(true);
    expect("error" in core48kRawFromDelayMs(-0.1)).toBe(true);

    expect(dcp680RawFromDelayMs(0.5)).toEqual({ value: 5 });
    expect(dcp680RawFromDelayMs(9.94)).toEqual({ value: 99 });
    expect(dcp680RawFromDelayMs(10)).toEqual({ value: 100 });
    expect(dcp680RawFromDelayMs(65445)).toEqual({ value: 65535 });
    expect("error" in dcp680RawFromDelayMs(9.95)).toBe(true);
    expect("error" in dcp680RawFromDelayMs(65446)).toBe(true);
    expect("error" in dcp680RawFromDelayMs(-1)).toBe(true);
  });

  it("rounds display values per the documented rule", () => {
    expect(roundHalfUp(2.915451895, 3)).toBe(2.915);
    expect(roundHalfUp(1.2345, 3)).toBe(1.235);
    expect(formatDelayValue(2.915451895, "ms")).toBe("2.915");
    expect(formatDelayValue(200, "cm")).toBe("200.00");
    expect(formatDelayValue(200 / 2.54, "in")).toBe("78.74");
    expect(formatDelayValue(-5.83090379, "ms")).toBe("-5.831");
    expect(formatDelayValue(Number.NaN, "ms")).toBe("n/a");
  });

  it("validates manual raw against u16 transport and the H3-tested policy set", () => {
    for (const raw of ["0", "5", "10", "20"]) {
      const result = validateTimeRawText(raw);
      expect(result.transportValid).toBe(true);
      expect(result.policyValid).toBe(true);
      expect(result.errors).toEqual([]);
      expect(result.raw).toBe(Number(raw));
    }
    const outsidePolicy = validateTimeRawText("6");
    expect(outsidePolicy.transportValid).toBe(true);
    expect(outsidePolicy.policyValid).toBe(false);
    expect(outsidePolicy.raw).toBe(6);
    expect(outsidePolicy.policyErrors[0]).toContain("outside the H3-tested policy set");
    expect(outsidePolicy.policyErrors[0]).toContain("not clamped");

    expect(validateTimeRawText("65535").transportValid).toBe(true);
    expect(validateTimeRawText("65535").policyValid).toBe(false);
    expect(validateTimeRawText("65536").transportValid).toBe(false);
    expect(validateTimeRawText("-1").transportValid).toBe(false);
    expect(validateTimeRawText("1.5").transportValid).toBe(false);
    expect(validateTimeRawText("").errors[0]).toContain("required");
    expect(isPolicyVerifiedTimeRaw(20)).toBe(true);
    expect(isPolicyVerifiedTimeRaw(21)).toBe(false);
  });
});

describe("proposed-delay calculator", () => {
  it("uses the farthest speaker as default reference at 20 °C", () => {
    const result = computeProposedDelays(channels, {
      distances: distances({ H1: "100", H2: "300", H3: "200" }),
      distanceUnit: "cm",
      outputUnit: "ms",
      temperatureC: "20",
      reference: "auto",
      encodingModel: "core48k",
    });
    expect(result.errors).toEqual([]);
    expect(result.speedOfSoundMps).toBe(343);
    expect(result.referenceMode).toBe("auto");
    expect(result.referenceChannel).toBe("H2");

    const h1 = result.rows.find((row) => row.channel === "H1");
    const h2 = result.rows.find((row) => row.channel === "H2");
    const h3 = result.rows.find((row) => row.channel === "H3");
    expect(h1?.delaySeconds).toBeCloseTo((3 - 1) / 343, 12);
    expect(h1?.displayText).toBe("5.831");
    expect(h1?.derivedRaw).toBe(280);
    expect(h1?.rawOutOfPolicyReason).toContain("outside the H3-tested policy set");
    expect(h1?.policyValidForApply).toBe(false);

    expect(h2?.displayText).toBe("0.000");
    expect(h2?.derivedRaw).toBe(0);
    expect(h2?.policyValidForApply).toBe(true);

    expect(h3?.displayText).toBe("2.915");
    expect(h3?.derivedRaw).toBe(140);
    expect(h3?.policyValidForApply).toBe(false);
  });

  it("varies speed of sound and delay with ambient temperature", () => {
    const base = {
      distances: distances({ H1: "100", H2: "300", H3: "200" }),
      distanceUnit: "cm" as const,
      outputUnit: "ms" as const,
      reference: "auto",
      encodingModel: "core48k" as const,
    };
    const cold = computeProposedDelays(channels, {
      ...base,
      temperatureC: "0",
    });
    expect(cold.speedOfSoundMps).toBeCloseTo(331.0928278982434, 9);
    expect(
      cold.rows.find((row) => row.channel === "H1")?.displayText,
    ).toBe("6.041");
    const hot = computeProposedDelays(channels, {
      ...base,
      temperatureC: "30",
    });
    expect(hot.speedOfSoundMps).toBeCloseTo(348.8011893001113, 9);
    expect(
      hot.rows.find((row) => row.channel === "H1")?.displayText,
    ).toBe("5.734");
  });

  it("supports explicit reference output and flags negative delay without clamping", () => {
    const result = computeProposedDelays(channels, {
      distances: distances({ H1: "100", H2: "300", H3: "200" }),
      distanceUnit: "cm",
      outputUnit: "ms",
      temperatureC: "20",
      reference: "H1",
      encodingModel: "core48k",
    });
    expect(result.errors).toEqual([]);
    expect(result.referenceMode).toBe("explicit");
    expect(result.referenceChannel).toBe("H1");

    const h1 = result.rows.find((row) => row.channel === "H1");
    expect(h1?.delaySeconds).toBe(0);
    expect(h1?.policyValidForApply).toBe(true);

    const h2 = result.rows.find((row) => row.channel === "H2");
    expect(h2?.delaySeconds).toBeCloseTo((1 - 3) / 343, 12);
    expect(h2?.displayText).toBe("-5.831");
    expect(h2?.outOfPolicyReasons[0]).toContain("Negative delay");
    expect(h2?.derivedRaw).toBeNull();
    expect(h2?.policyValidForApply).toBe(false);
  });

  it("supports cm/in distance input and ms/cm/in result units with rounding", () => {
    const inches = computeProposedDelays(channels, {
      distances: distances({ H1: "39.37007874", H2: "118.11023622", H3: "78.74015748" }),
      distanceUnit: "in",
      outputUnit: "cm",
      temperatureC: "20",
      reference: "auto",
      encodingModel: "core48k",
    });
    expect(inches.errors).toEqual([]);
    const h1Cm = inches.rows.find((row) => row.channel === "H1");
    expect(h1Cm?.displayText).toBe("200.00");

    const inOutput = computeProposedDelays(channels, {
      distances: distances({ H1: "100", H2: "300", H3: "200" }),
      distanceUnit: "cm",
      outputUnit: "in",
      temperatureC: "20",
      reference: "auto",
      encodingModel: "core48k",
    });
    expect(
      inOutput.rows.find((row) => row.channel === "H1")?.displayText,
    ).toBe("78.74");
  });

  it("maps calculator delay to policy-valid raw for the draft (no device write)", () => {
    const result = computeProposedDelays(channels, {
      distances: distances({ H1: "100", H2: "114.2916667", H3: "0" }),
      distanceUnit: "cm",
      outputUnit: "ms",
      temperatureC: "20",
      reference: "auto",
      encodingModel: "core48k",
    });
    const h1 = result.rows.find((row) => row.channel === "H1");
    expect(h1?.referenceChannel).toBe("H2");
    expect(h1?.displayText).toBe("0.417");
    expect(h1?.derivedRaw).toBe(20);
    expect(h1?.policyValidForApply).toBe(true);
    expect(h1?.rawOutOfPolicyReason).toBeNull();
  });

  it("flags invalid temperature and negative distances without clamping", () => {
    const result = computeProposedDelays(channels, {
      distances: distances({ H1: "-5", H2: "", H3: "0" }),
      distanceUnit: "cm",
      outputUnit: "ms",
      temperatureC: "-300",
      reference: "auto",
      encodingModel: "core48k",
    });
    expect(result.errors.some((error) => error.includes("Ambient temperature"))).toBe(
      true,
    );
    expect(result.errors.some((error) => error.includes("Distance for H1"))).toBe(
      true,
    );
    expect(result.errors.some((error) => error.includes("required"))).toBe(true);
    expect(result.speedOfSoundMps).toBeNull();
    expect(result.rows.every((row) => row.derivedRaw === null)).toBe(true);
  });
});
