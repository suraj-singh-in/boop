import { describe, expect, it } from "vitest";
import { formatBytes } from "./bytes";

describe("formatBytes", () => {
  it("formats various byte counts", () => {
    expect(formatBytes(547_000_000)).toBe("547 MB");
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(999)).toBe("999 B");
    expect(formatBytes(1000)).toBe("1 kB");
    expect(formatBytes(1_500_000)).toBe("1.5 MB");
    expect(formatBytes(2_000_000)).toBe("2 MB");
    expect(formatBytes(12_340_000)).toBe("12.3 MB");
    expect(formatBytes(1_620_000_000)).toBe("1.6 GB");
    expect(formatBytes(999_950)).toBe("1 MB");
    expect(formatBytes(3_000_000_000_000)).toBe("3 TB");
    expect(formatBytes(-1)).toBe("—");
    expect(formatBytes(Number.NaN)).toBe("—");
    expect(formatBytes(Number.POSITIVE_INFINITY)).toBe("—");
  });
});
