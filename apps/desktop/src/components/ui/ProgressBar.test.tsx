import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { ProgressBar } from "./ProgressBar";

describe("ProgressBar", () => {
  it("exposes value, range and label", () => {
    render(<ProgressBar value={40} label="Downloading model" />);
    const bar = screen.getByRole("progressbar", { name: "Downloading model" });
    expect(bar).toHaveAttribute("aria-valuenow", "40");
    expect(bar).toHaveAttribute("aria-valuemin", "0");
    expect(bar).toHaveAttribute("aria-valuemax", "100");
  });

  it("clamps out-of-range values", () => {
    const { rerender } = render(<ProgressBar value={150} label="p" />);
    expect(screen.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "100");
    rerender(<ProgressBar value={-5} label="p" />);
    expect(screen.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "0");
  });

  it("is indeterminate without a value and animates unless reduced motion", () => {
    const { container, rerender } = render(<ProgressBar label="Working" />);
    expect(screen.getByRole("progressbar")).not.toHaveAttribute("aria-valuenow");
    const stripe = container.querySelector('[data-indeterminate="true"]');
    expect(stripe).toHaveClass("progress-slide");
    rerender(<ProgressBar label="Working" reducedMotion />);
    expect(container.querySelector('[data-indeterminate="true"]')).not.toHaveClass(
      "progress-slide",
    );
  });
});
