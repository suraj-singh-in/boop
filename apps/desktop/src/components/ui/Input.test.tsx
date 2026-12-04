import { createRef } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Input } from "./Input";

describe("Input", () => {
  it("links the label to the input", () => {
    render(<Input label="Model folder" />);
    expect(screen.getByLabelText("Model folder")).toBeInstanceOf(HTMLInputElement);
  });

  it("forwards native props and typing works", async () => {
    const onChange = vi.fn();
    render(<Input label="Name" placeholder="Jane" onChange={onChange} />);
    const input = screen.getByLabelText("Name");
    await userEvent.type(input, "ab");
    expect(onChange).toHaveBeenCalledTimes(2);
    expect(input).toHaveValue("ab");
    expect(input).toHaveAttribute("placeholder", "Jane");
  });

  it("describes the input by the hint", () => {
    render(<Input label="Name" hint="Shown in notes" />);
    expect(screen.getByLabelText("Name")).toHaveAccessibleDescription("Shown in notes");
    expect(screen.getByLabelText("Name")).not.toHaveAttribute("aria-invalid");
  });

  it("wires the error: aria-invalid and described-by (error first, then hint)", () => {
    render(<Input label="Name" hint="Hint text" error="Required" />);
    const input = screen.getByLabelText("Name");
    expect(input).toHaveAttribute("aria-invalid", "true");
    expect(input).toHaveAccessibleDescription("Required Hint text");
    expect(screen.getByText("Required")).toHaveClass("text-danger");
    expect(input).toHaveClass("border-danger");
  });

  it("mono uses the mono font; className merges last", () => {
    render(<Input label="Path" mono className="extra" />);
    const input = screen.getByLabelText("Path");
    expect(input).toHaveClass("font-mono", "extra");
  });

  it("is disabled and forwards the ref", () => {
    const ref = createRef<HTMLInputElement>();
    render(<Input ref={ref} label="Name" disabled />);
    expect(screen.getByLabelText("Name")).toBeDisabled();
    expect(ref.current).toBe(screen.getByLabelText("Name"));
  });
});
