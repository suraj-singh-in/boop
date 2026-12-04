import { describe, expect, it } from "vitest";
import { noteHotkeyProblem } from "./generalSettings";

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
