import { describe, expect, it } from "vitest";
import {
  noteHotkeyProblem,
  OVERLAY_POSITIONS,
  parseRangedInt,
  PASTE_DELAY_RANGE,
  PASTE_METHODS,
  RESTORE_DELAY_RANGE,
} from "./generalSettings";

describe("noteHotkeyProblem", () => {
  it("accepts combinations and lone F-keys", () => {
    expect(noteHotkeyProblem("Ctrl+Alt+N", "CapsLock")).toBeNull();
    expect(noteHotkeyProblem("F9", "CapsLock")).toBeNull();
  });

  it("refuses hold keys and the dictation hotkey", () => {
    expect(noteHotkeyProblem("CapsLock", "Ctrl+Shift+Space")).toMatch(/key combination/);
    expect(noteHotkeyProblem("RCtrl", "CapsLock")).toMatch(/key combination/);
    expect(noteHotkeyProblem("ctrl+shift+space", "Ctrl+Shift+Space")).toMatch(/Already used/);
  });
});

describe("parseRangedInt", () => {
  it("accepts values inside the range, including the bounds", () => {
    expect(parseRangedInt("0", PASTE_DELAY_RANGE)).toEqual({ value: 0 });
    expect(parseRangedInt(" 500 ", PASTE_DELAY_RANGE)).toEqual({ value: 500 });
    expect(parseRangedInt("100", RESTORE_DELAY_RANGE)).toEqual({ value: 100 });
  });

  it("rejects out-of-range, empty, negative and non-integer input", () => {
    expect(parseRangedInt("501", PASTE_DELAY_RANGE).error).toMatch(/0 to 500/);
    expect(parseRangedInt("99", RESTORE_DELAY_RANGE).error).toMatch(/100 to 2000/);
    expect(parseRangedInt("", PASTE_DELAY_RANGE).error).toBeDefined();
    expect(parseRangedInt("-5", PASTE_DELAY_RANGE).error).toBeDefined();
    expect(parseRangedInt("1.5", PASTE_DELAY_RANGE).error).toBeDefined();
  });
});

describe("option lists", () => {
  it("cover every overlay position and paste method", () => {
    expect(OVERLAY_POSITIONS.map((o) => o.value).sort()).toEqual([
      "bottom_center",
      "bottom_left",
      "bottom_right",
      "hidden",
      "top_center",
      "top_left",
      "top_right",
    ]);
    expect(PASTE_METHODS.map((o) => o.value).sort()).toEqual(["paste", "shift_insert", "type"]);
  });
});
