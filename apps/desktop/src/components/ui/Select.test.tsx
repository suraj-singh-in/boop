import { createRef } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Select } from "./Select";

const options = [
  { value: "a", label: "Alpha" },
  { value: "b", label: "Beta" },
  { value: "c", label: "Gamma", disabled: true },
];

describe("Select", () => {
  it("renders a labelled native select with options", () => {
    render(<Select label="Model" options={options} />);
    const select = screen.getByRole("combobox", { name: "Model" });
    expect(select).toBeInstanceOf(HTMLSelectElement);
    expect(screen.getAllByRole("option")).toHaveLength(3);
    expect(screen.getByRole("option", { name: "Gamma" })).toBeDisabled();
  });

  it("calls onChange with the chosen value", async () => {
    const onChange = vi.fn();
    render(<Select label="Model" options={options} onChange={onChange} />);
    await userEvent.selectOptions(screen.getByLabelText("Model"), "b");
    expect(onChange).toHaveBeenCalledTimes(1);
    expect(screen.getByLabelText("Model")).toHaveValue("b");
  });

  it("wires hint and error", () => {
    render(<Select label="Model" options={options} hint="Pick one" error="Required" />);
    const select = screen.getByLabelText("Model");
    expect(select).toHaveAttribute("aria-invalid", "true");
    expect(select).toHaveAccessibleDescription("Required Pick one");
  });

  it("disables and forwards the ref", () => {
    const ref = createRef<HTMLSelectElement>();
    render(<Select ref={ref} label="Model" options={options} disabled />);
    expect(screen.getByLabelText("Model")).toBeDisabled();
    expect(ref.current).toBe(screen.getByLabelText("Model"));
  });
});
