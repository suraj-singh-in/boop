import { createRef } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { PasswordInput } from "./PasswordInput";

describe("PasswordInput", () => {
  it("is a labelled password field with autocomplete off and no spellcheck", () => {
    render(<PasswordInput label="API key" />);
    const input = screen.getByLabelText("API key");
    expect(input).toHaveAttribute("type", "password");
    expect(input).toHaveAttribute("autocomplete", "off");
    expect(input).toHaveAttribute("spellcheck", "false");
  });

  it("toggles visibility with aria-pressed and a changing label", async () => {
    render(<PasswordInput label="API key" />);
    const input = screen.getByLabelText("API key");
    await userEvent.type(input, "sk-secret");
    const toggle = screen.getByRole("button", { name: "Show key" });
    expect(toggle).toHaveAttribute("aria-pressed", "false");
    await userEvent.click(toggle);
    expect(input).toHaveAttribute("type", "text");
    expect(input).toHaveValue("sk-secret");
    const hide = screen.getByRole("button", { name: "Hide key" });
    expect(hide).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(hide);
    expect(input).toHaveAttribute("type", "password");
  });

  it("shows error wiring", () => {
    render(<PasswordInput label="API key" error="Key rejected" />);
    const input = screen.getByLabelText("API key");
    expect(input).toHaveAttribute("aria-invalid", "true");
    expect(input).toHaveAccessibleDescription("Key rejected");
  });

  it("disables the toggle with the input and forwards the ref", () => {
    const ref = createRef<HTMLInputElement>();
    render(<PasswordInput ref={ref} label="API key" disabled />);
    expect(screen.getByLabelText("API key")).toBeDisabled();
    expect(screen.getByRole("button", { name: "Show key" })).toBeDisabled();
    expect(ref.current).toBe(screen.getByLabelText("API key"));
  });
});
