import { createRef } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Switch } from "./Switch";

describe("Switch", () => {
  it("exposes role=switch with name, description and state", () => {
    render(
      <Switch checked onCheckedChange={() => {}} label="Auto-insert" description="Paste on stop" />,
    );
    const sw = screen.getByRole("switch", { name: "Auto-insert" });
    expect(sw).toHaveAttribute("aria-checked", "true");
    expect(sw).toHaveAccessibleDescription("Paste on stop");
  });

  it("toggles on click with the next value", async () => {
    const onCheckedChange = vi.fn();
    const { rerender } = render(
      <Switch checked={false} onCheckedChange={onCheckedChange} label="Sound" />,
    );
    await userEvent.click(screen.getByRole("switch", { name: "Sound" }));
    expect(onCheckedChange).toHaveBeenLastCalledWith(true);
    rerender(<Switch checked onCheckedChange={onCheckedChange} label="Sound" />);
    await userEvent.click(screen.getByRole("switch", { name: "Sound" }));
    expect(onCheckedChange).toHaveBeenLastCalledWith(false);
  });

  it("toggles with Space and Enter", async () => {
    const onCheckedChange = vi.fn();
    render(<Switch checked={false} onCheckedChange={onCheckedChange} label="Sound" />);
    await userEvent.tab();
    expect(screen.getByRole("switch")).toHaveFocus();
    await userEvent.keyboard(" ");
    expect(onCheckedChange).toHaveBeenCalledTimes(1);
    expect(onCheckedChange).toHaveBeenLastCalledWith(true);
    await userEvent.keyboard("{Enter}");
    expect(onCheckedChange).toHaveBeenCalledTimes(2);
  });

  it("does nothing when disabled", async () => {
    const onCheckedChange = vi.fn();
    render(<Switch checked={false} disabled onCheckedChange={onCheckedChange} label="Sound" />);
    const sw = screen.getByRole("switch");
    expect(sw).toBeDisabled();
    await userEvent.click(sw);
    expect(onCheckedChange).not.toHaveBeenCalled();
  });

  it("forwards the ref", () => {
    const ref = createRef<HTMLButtonElement>();
    render(<Switch ref={ref} checked={false} onCheckedChange={() => {}} label="Sound" />);
    expect(ref.current).toBe(screen.getByRole("switch"));
  });
});
