import { createRef } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Button } from "./Button";

describe("Button", () => {
  it("renders with an accessible name and type=button by default", () => {
    render(<Button>Save</Button>);
    const b = screen.getByRole("button", { name: "Save" });
    expect(b).toHaveAttribute("type", "button");
  });

  it("applies variant classes and merges className last", () => {
    render(
      <Button variant="strong" className="w-full">
        Start now
      </Button>,
    );
    const b = screen.getByRole("button", { name: "Start now" });
    expect(b).toHaveClass("bg-strong", "text-on-strong", "w-full");
    expect(b.className.endsWith("w-full")).toBe(true);
  });

  it("supports every variant", () => {
    const { rerender } = render(<Button variant="danger">x</Button>);
    expect(screen.getByRole("button")).toHaveClass("bg-danger");
    rerender(<Button variant="secondary">x</Button>);
    expect(screen.getByRole("button")).toHaveClass("border-border", "bg-surface");
    rerender(<Button variant="primary">x</Button>);
    expect(screen.getByRole("button")).toHaveClass("bg-primary", "text-on-primary");
  });

  it("calls onClick when enabled", async () => {
    const onClick = vi.fn();
    render(<Button onClick={onClick}>Go</Button>);
    await userEvent.click(screen.getByRole("button", { name: "Go" }));
    expect(onClick).toHaveBeenCalledTimes(1);
  });

  it("does not call onClick when disabled", async () => {
    const onClick = vi.fn();
    render(
      <Button disabled onClick={onClick}>
        Go
      </Button>,
    );
    const b = screen.getByRole("button", { name: "Go" });
    expect(b).toBeDisabled();
    await userEvent.click(b);
    expect(onClick).not.toHaveBeenCalled();
  });

  it("loading disables, sets aria-busy and ignores clicks", async () => {
    const onClick = vi.fn();
    render(
      <Button loading onClick={onClick}>
        Saving
      </Button>,
    );
    const b = screen.getByRole("button", { name: "Saving" });
    expect(b).toBeDisabled();
    expect(b).toHaveAttribute("aria-busy", "true");
    expect(b.querySelector("svg.animate-spin")).not.toBeNull();
    await userEvent.click(b);
    expect(onClick).not.toHaveBeenCalled();
  });

  it("renders the left icon and forwards the ref", () => {
    const ref = createRef<HTMLButtonElement>();
    render(
      <Button ref={ref} icon={<svg data-testid="ic" />}>
        Add
      </Button>,
    );
    expect(screen.getByTestId("ic")).toBeInTheDocument();
    expect(ref.current).toBe(screen.getByRole("button", { name: "Add" }));
  });
});
