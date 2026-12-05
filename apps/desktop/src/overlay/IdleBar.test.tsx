import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { IdleBar } from "./IdleBar";
import { hotkeyLabel } from "./overlayLabel";

describe("IdleBar (mini bar)", () => {
  it("is a small tinted bar with a border until hovered", () => {
    render(<IdleBar hovered={false} hotkey="CapsLock" />);
    const bar = screen.getByTestId("idle-bar");
    expect(bar.className).toMatch(/border/);
    expect(bar.className).toMatch(/bg-neutral-500\/40/);
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  it("on hover shows the hotkey and starts a dictation or a note", async () => {
    const onDictate = vi.fn();
    const onNote = vi.fn();
    render(<IdleBar hovered hotkey="CapsLock" onDictate={onDictate} onNote={onNote} />);
    expect(screen.getByRole("status")).toHaveTextContent("Dictate Caps Lock");
    await userEvent.click(screen.getByRole("button", { name: "Start dictation" }));
    await userEvent.click(screen.getByRole("button", { name: "Start a note" }));
    expect(onDictate).toHaveBeenCalledOnce();
    expect(onNote).toHaveBeenCalledOnce();
  });

  it("formats chord hotkeys", () => {
    expect(hotkeyLabel("Ctrl+Alt+D")).toBe("Ctrl + Alt + D");
  });
});
