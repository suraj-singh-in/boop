import { describe, expect, it } from "vitest";
import { formatDuration, formatEta } from "./duration";

describe("formatDuration", () => {
  it("formats durations correctly", () => {
    expect(formatDuration(754_000)).toBe("12:34");
    expect(formatDuration(0)).toBe("0:00");
    expect(formatDuration(999)).toBe("0:00");
    expect(formatDuration(5_000)).toBe("0:05");
    expect(formatDuration(59_999)).toBe("0:59");
    expect(formatDuration(3_600_000)).toBe("1:00:00");
    expect(formatDuration(3_725_000)).toBe("1:02:05");
    expect(formatDuration(-5)).toBe("0:00");
    expect(formatDuration(Number.NaN)).toBe("0:00");
  });
});

describe("formatEta", () => {
  it("formats ETA correctly", () => {
    expect(formatEta(null)).toBe("Calculating…");
    expect(formatEta(-1)).toBe("Calculating…");
    expect(formatEta(Number.POSITIVE_INFINITY)).toBe("Calculating…");
    expect(formatEta(0.2)).toBe("1 s left");
    expect(formatEta(45)).toBe("45 s left");
    expect(formatEta(60)).toBe("1 min left");
    expect(formatEta(61)).toBe("2 min left");
    expect(formatEta(720)).toBe("12 min left");
    expect(formatEta(3600)).toBe("1 h left");
    expect(formatEta(7500)).toBe("2 h 5 min left");
    expect(formatEta(7199)).toBe("2 h left");
  });
  it("never shows zero or a 60 in a smaller unit", () => {
    expect(formatEta(0)).toBe("1 s left");
    expect(formatEta(59.5)).toBe("1 min left");
    expect(formatEta(3599.5)).toBe("1 h left");
  });
});
