import { createRef } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Checkbox } from "./Checkbox";

describe("Checkbox", () => {
  it("renders a native checkbox with label and description", () => {
    render(
      <Checkbox label="Keep audio" description="Stored locally" checked onChange={() => {}} />,
    );
    const cb = screen.getByRole("checkbox", { name: "Keep audio" });
    expect(cb).toBeChecked();
    expect(cb).toHaveAccessibleDescription("Stored locally");
  });

  it("fires change events (controlled)", async () => {
    const seen: boolean[] = [];
    const onChange = vi.fn((e: { target: { checked: boolean } }) => {
      seen.push(e.target.checked);
    });
    render(<Checkbox label="Keep audio" checked={false} onChange={onChange} />);
    await userEvent.click(screen.getByLabelText("Keep audio"));
    expect(onChange).toHaveBeenCalledTimes(1);
    expect(seen).toEqual([true]);
  });

  it("clicking the label toggles it", async () => {
    const onChange = vi.fn();
    render(<Checkbox label="Keep audio" onChange={onChange} />);
    await userEvent.click(screen.getByText("Keep audio"));
    expect(onChange).toHaveBeenCalledTimes(1);
  });

  it("does not change when disabled; forwards the ref", async () => {
    const onChange = vi.fn();
    const ref = createRef<HTMLInputElement>();
    render(<Checkbox ref={ref} label="Keep audio" disabled onChange={onChange} />);
    const cb = screen.getByRole("checkbox");
    expect(cb).toBeDisabled();
    await userEvent.click(cb);
    expect(onChange).not.toHaveBeenCalled();
    expect(ref.current).toBe(cb);
  });
});
