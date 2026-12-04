import { describe, expect, it } from "vitest";
import {
  hotkeyFromKeyboardEvent,
  keyDisplayName,
  validateHotkey,
  type HotkeyKeyEvent,
} from "./hotkeyFormat";

function ev(over: Partial<HotkeyKeyEvent>): HotkeyKeyEvent {
  return {
    key: "",
    code: "",
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    metaKey: false,
    location: 0,
    ...over,
  };
}

describe("hotkeyFromKeyboardEvent", () => {
  it("CapsLock alone is a hold key", () => {
    expect(hotkeyFromKeyboardEvent(ev({ key: "CapsLock", code: "CapsLock" }))).toEqual({
      holdKey: "CapsLock",
    });
  });

  it("maps sides of modifiers", () => {
    expect(
      hotkeyFromKeyboardEvent(
        ev({ key: "Control", code: "ControlRight", ctrlKey: true, location: 2 }),
      ),
    ).toEqual({ holdKey: "RCtrl" });
    expect(
      hotkeyFromKeyboardEvent(
        ev({ key: "Control", code: "ControlLeft", ctrlKey: true, location: 1 }),
      ),
    ).toEqual({ holdKey: "LCtrl" });
    expect(
      hotkeyFromKeyboardEvent(ev({ key: "Alt", code: "AltRight", altKey: true, location: 2 })),
    ).toEqual({ holdKey: "RAlt" });
    expect(
      hotkeyFromKeyboardEvent(ev({ key: "Meta", code: "MetaLeft", metaKey: true, location: 1 })),
    ).toEqual({ holdKey: "Win" });
  });

  it("returns null when a second modifier joins the first", () => {
    expect(
      hotkeyFromKeyboardEvent(
        ev({ key: "Shift", code: "ShiftLeft", ctrlKey: true, shiftKey: true }),
      ),
    ).toBeNull();
  });

  it("builds chords with normalised modifier order", () => {
    expect(
      hotkeyFromKeyboardEvent(ev({ key: " ", code: "Space", shiftKey: true, ctrlKey: true })),
    ).toEqual({ value: "Ctrl+Shift+Space" });
    expect(
      hotkeyFromKeyboardEvent(
        ev({ key: "d", code: "KeyD", metaKey: true, altKey: true, ctrlKey: true }),
      ),
    ).toEqual({ value: "Ctrl+Alt+Win+D" });
    expect(hotkeyFromKeyboardEvent(ev({ key: "1", code: "Digit1", ctrlKey: true }))).toEqual({
      value: "Ctrl+1",
    });
    expect(
      hotkeyFromKeyboardEvent(ev({ key: "ArrowLeft", code: "ArrowLeft", altKey: true })),
    ).toEqual({ value: "Alt+ArrowLeft" });
  });

  it("allows a lone F-key", () => {
    expect(hotkeyFromKeyboardEvent(ev({ key: "F9", code: "F9" }))).toEqual({ value: "F9" });
    expect(hotkeyFromKeyboardEvent(ev({ key: "F24", code: "F24" }))).toEqual({ value: "F24" });
  });

  it("rejects a lone non-F key", () => {
    expect(hotkeyFromKeyboardEvent(ev({ key: "d", code: "KeyD" }))).toHaveProperty("error");
    expect(hotkeyFromKeyboardEvent(ev({ key: " ", code: "Space" }))).toHaveProperty("error");
  });

  it("errors on an unsupported key with modifiers, null without", () => {
    expect(
      hotkeyFromKeyboardEvent(ev({ key: ";", code: "Semicolon", ctrlKey: true })),
    ).toHaveProperty("error");
    expect(hotkeyFromKeyboardEvent(ev({ key: ";", code: "Semicolon" }))).toBeNull();
  });
});

describe("validateHotkey", () => {
  it.each([
    "CapsLock",
    "Ctrl",
    "LCtrl",
    "RCtrl",
    "Alt",
    "LAlt",
    "RAlt",
    "Shift",
    "LShift",
    "RShift",
    "Win",
    "F9",
    "F24",
    "Ctrl+Shift+Space",
    "Shift+Ctrl+Space",
    "ctrl + alt + d",
    "Win+ArrowLeft",
    "Ctrl+Esc",
    "Alt+0",
    "Ctrl+Alt+Shift+Win+PageDown",
  ])("accepts %s", (s) => {
    expect(validateHotkey(s)).toBeNull();
  });

  it.each([
    "",
    "D",
    "Space",
    "5",
    "Enter",
    "Ctrl+Shift",
    "Ctrl+Ctrl+D",
    "CapsLock+D",
    "Ctrl+CapsLock",
    "Ctrl+",
    "+D",
    "Ctrl+F25",
    "F0",
    "F01",
    "LCtrl+D",
    "Ctrl+;",
    "Foo+D",
  ])("rejects %j", (s) => {
    expect(validateHotkey(s)).toEqual(expect.any(String));
  });
});

describe("keyDisplayName", () => {
  it("formats friendly names", () => {
    expect(keyDisplayName("CapsLock")).toBe("Caps Lock");
    expect(keyDisplayName("Win")).toBe("Win");
    expect(keyDisplayName("ArrowUp")).toBe("↑");
    expect(keyDisplayName("ArrowRight")).toBe("→");
    expect(keyDisplayName("RCtrl")).toBe("Right Ctrl");
    expect(keyDisplayName("D")).toBe("D");
  });
});
