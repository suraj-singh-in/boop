import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { HotkeyRecorder } from "./HotkeyRecorder";

function setup(props: Partial<Parameters<typeof HotkeyRecorder>[0]> = {}) {
  const onChange = vi.fn();
  render(
    <HotkeyRecorder label="Dictation hotkey" value="CapsLock" onChange={onChange} {...props} />,
  );
  return { onChange };
}

async function startRecording() {
  await userEvent.click(screen.getByRole("button", { name: "Change Dictation hotkey" }));
  return screen.getByRole("textbox", { name: /press the new shortcut/ });
}

describe("HotkeyRecorder", () => {
  it("shows the current hotkey as one button", () => {
    setup();
    expect(screen.getByRole("button", { name: "Change Dictation hotkey" })).toHaveTextContent(
      "Caps Lock",
    );
  });

  it("focuses the capture box when recording starts", async () => {
    setup();
    const box = await startRecording();
    expect(box).toHaveFocus();
  });

  it("commits a chord on keydown", async () => {
    const { onChange } = setup();
    const box = await startRecording();
    fireEvent.keyDown(box, { key: " ", code: "Space", ctrlKey: true, shiftKey: true });
    expect(onChange).toHaveBeenCalledWith("Ctrl+Shift+Space");
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
  });

  it("commits a lone hold key on release", async () => {
    const { onChange } = setup({ value: "Ctrl+Shift+Space" });
    const box = await startRecording();
    fireEvent.keyDown(box, { key: "CapsLock", code: "CapsLock" });
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.keyUp(box, { key: "CapsLock", code: "CapsLock" });
    expect(onChange).toHaveBeenCalledWith("CapsLock");
  });

  it("records the side of a lone modifier", async () => {
    const { onChange } = setup();
    const box = await startRecording();
    fireEvent.keyDown(box, { key: "Control", code: "ControlRight", location: 2, ctrlKey: true });
    fireEvent.keyUp(box, { key: "Control", code: "ControlRight", location: 2 });
    expect(onChange).toHaveBeenCalledWith("RCtrl");
  });

  it("a modifier followed by a key is a chord, not a hold key", async () => {
    const { onChange } = setup();
    const box = await startRecording();
    fireEvent.keyDown(box, { key: "Alt", code: "AltLeft", location: 1, altKey: true });
    fireEvent.keyDown(box, { key: "d", code: "KeyD", altKey: true });
    fireEvent.keyUp(box, { key: "Alt", code: "AltLeft", location: 1 });
    expect(onChange).toHaveBeenCalledTimes(1);
    expect(onChange).toHaveBeenCalledWith("Alt+D");
  });

  it("rejects a single letter that would block typing", async () => {
    const { onChange } = setup();
    const box = await startRecording();
    fireEvent.keyDown(box, { key: "a", code: "KeyA" });
    expect(screen.getByRole("alert")).toHaveTextContent("A single key would block typing");
    expect(onChange).not.toHaveBeenCalled();
    expect(box).toBeInTheDocument();
  });

  it("shows a conflict and keeps recording", async () => {
    const checkConflict = vi.fn((v: string) =>
      v === "Ctrl+Alt+N" ? "Already used for Notes" : null,
    );
    const { onChange } = setup({ checkConflict });
    const box = await startRecording();
    fireEvent.keyDown(box, { key: "n", code: "KeyN", ctrlKey: true, altKey: true });
    expect(screen.getByRole("alert")).toHaveTextContent("Already used for Notes");
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.keyDown(box, { key: "F9", code: "F9" });
    expect(onChange).toHaveBeenCalledWith("F9");
  });

  it("Escape cancels without changing the value", async () => {
    const { onChange } = setup();
    const box = await startRecording();
    fireEvent.keyDown(box, { key: "Escape", code: "Escape" });
    expect(onChange).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Change Dictation hotkey" })).toHaveTextContent(
      "Caps Lock",
    );
  });

  it("losing focus cancels recording", async () => {
    setup();
    const box = await startRecording();
    fireEvent.blur(box);
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
  });

  it("can be disabled", () => {
    setup({ disabled: true });
    expect(screen.getByRole("button", { name: "Change Dictation hotkey" })).toBeDisabled();
  });
});
