import { describe, expect, it } from "vitest";
import { formatDateTime, formatRelativeDate } from "./date";

const now = new Date(2026, 11, 3, 14, 30); // Dec 3 2026 14:30 local
const iso = (y: number, mo: number, d: number, h = 0, mi = 0): string =>
  new Date(y, mo, d, h, mi).toISOString();

describe("formatRelativeDate with time (notes list)", () => {
  it("adds the time to weekday and date forms only", () => {
    expect(formatRelativeDate(iso(2026, 10, 30, 10, 0), now, "en", true)).toBe("Monday, 10:00 AM");
    expect(formatRelativeDate(iso(2026, 10, 1, 18, 7), now, "en", true)).toBe("1 Nov, 6:07 PM");
    expect(formatRelativeDate(iso(2026, 11, 3, 9, 5), now, "en", true)).toBe("Today at 9:05 AM");
  });
});

describe("formatDateTime", () => {
  it("full date and time", () => {
    expect(formatDateTime(iso(2026, 11, 5, 14, 5))).toBe("5 Dec 2026, 2:05 PM");
  });
  it("bad date → empty", () => {
    expect(formatDateTime("nope")).toBe("");
  });
});

describe("formatRelativeDate", () => {
  it("Just now", () => {
    expect(formatRelativeDate(iso(2026, 11, 3, 14, 30), now)).toBe("Just now");
  });

  it("1 min ago", () => {
    expect(formatRelativeDate(iso(2026, 11, 3, 14, 29), now)).toBe("1 min ago");
  });

  it("45 min ago", () => {
    expect(formatRelativeDate(iso(2026, 11, 3, 13, 45), now)).toBe("45 min ago");
  });

  it("Today at 9:05 AM", () => {
    expect(formatRelativeDate(iso(2026, 11, 3, 9, 5), now)).toBe("Today at 9:05 AM");
  });

  it("Today at 12:00 AM", () => {
    expect(formatRelativeDate(iso(2026, 11, 3, 0, 0), now)).toBe("Today at 12:00 AM");
  });

  it("Yesterday at 11:59 PM", () => {
    expect(formatRelativeDate(iso(2026, 11, 2, 23, 59), now)).toBe("Yesterday at 11:59 PM");
  });

  it("Yesterday at 8:00 AM", () => {
    expect(formatRelativeDate(iso(2026, 11, 2, 8, 0), now)).toBe("Yesterday at 8:00 AM");
  });

  it("Monday", () => {
    expect(formatRelativeDate(iso(2026, 10, 30, 10, 0), now)).toBe("Monday");
  });

  it("Friday", () => {
    expect(formatRelativeDate(iso(2026, 10, 27, 10, 0), now)).toBe("Friday");
  });

  it("26 Nov", () => {
    expect(formatRelativeDate(iso(2026, 10, 26, 10, 0), now)).toBe("26 Nov");
  });

  it("5 Jan", () => {
    expect(formatRelativeDate(iso(2026, 0, 5), now)).toBe("5 Jan");
  });

  it("3 Dec 2025", () => {
    expect(formatRelativeDate(iso(2025, 11, 3), now)).toBe("3 Dec 2025");
  });

  it("24 Dec", () => {
    expect(formatRelativeDate(iso(2026, 11, 24), now)).toBe("24 Dec");
  });

  it("invalid date", () => {
    expect(formatRelativeDate("not a date", now)).toBe("");
  });
});
