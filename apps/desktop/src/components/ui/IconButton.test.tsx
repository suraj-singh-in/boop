import { createRef } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { IconButton } from "./IconButton";

const icon = <svg data-testid="ic" />;

describe("IconButton", () => {
  it("uses label as accessible name and title", () => {
    render(<IconButton label="Copy" icon={icon} />);
    const b = screen.getByRole("button", { name: "Copy" });
    expect(b).toHaveAttribute("title", "Copy");
    expect(b).toHaveAttribute("type", "button");
  });

  it("applies variant classes and merges className", () => {
    render(<IconButton label="Copy" icon={icon} variant="secondary" className="ml-2" />);
    expect(screen.getByRole("button")).toHaveClass("border-border", "ml-2");
  });

  it("clicks when enabled, not when disabled", async () => {
    const onClick = vi.fn();
    const { rerender } = render(<IconButton label="Go" icon={icon} onClick={onClick} />);
    await userEvent.click(screen.getByRole("button", { name: "Go" }));
    expect(onClick).toHaveBeenCalledTimes(1);
    rerender(<IconButton label="Go" icon={icon} onClick={onClick} disabled />);
    await userEvent.click(screen.getByRole("button", { name: "Go" }));
    expect(onClick).toHaveBeenCalledTimes(1);
  });

  it("forwards the ref", () => {
    const ref = createRef<HTMLButtonElement>();
    render(<IconButton ref={ref} label="Go" icon={icon} />);
    expect(ref.current).toBe(screen.getByRole("button"));
  });
});
