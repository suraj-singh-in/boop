import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { KeyCap } from "./KeyCap";
import { KeyCombo } from "./KeyCombo";

describe("KeyCap", () => {
  it("renders a kbd element", () => {
    render(<KeyCap>Esc</KeyCap>);
    expect(screen.getByText("Esc").tagName).toBe("KBD");
  });
});

describe("KeyCombo", () => {
  it("splits a chord into caps", () => {
    const { container } = render(<KeyCombo value="Ctrl+Shift+Space" />);
    const caps = [...container.querySelectorAll("kbd")];
    expect(caps.map((k) => k.textContent)).toEqual(["Ctrl", "Shift", "Space"]);
    expect(screen.getByRole("img", { name: "Ctrl plus Shift plus Space" })).toBeInTheDocument();
  });

  it("uses display names", () => {
    const { container } = render(<KeyCombo value="CapsLock" />);
    expect(container.querySelector("kbd")?.textContent).toBe("Caps Lock");
    render(<KeyCombo value="Win+ArrowUp" />);
    expect(screen.getByText("↑")).toBeInTheDocument();
    expect(screen.getByText("Win")).toBeInTheDocument();
  });
});
