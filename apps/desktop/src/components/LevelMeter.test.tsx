import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { LevelMeter } from "./LevelMeter";
import { levelFromRms } from "./levelScale";

const bars = (c: HTMLElement) => Array.from(c.querySelectorAll("[data-lit]"));
const lit = (c: HTMLElement) => c.querySelectorAll('[data-lit="true"]').length;

describe("levelFromRms", () => {
  it("maps silence and the -60 dB boundary to 0", () => {
    expect(levelFromRms(0)).toBe(0);
    expect(levelFromRms(1e-3)).toBeCloseTo(0.0 + 0, 5); // -60 dB
    expect(levelFromRms(1e-6)).toBe(0);
  });
  it("maps 0.1 to about 0.667 and 1 to 1", () => {
    expect(levelFromRms(0.1)).toBeCloseTo(2 / 3, 3);
    expect(levelFromRms(1)).toBe(1);
  });
  it("handles invalid and out-of-range values", () => {
    expect(levelFromRms(NaN)).toBe(0);
    expect(levelFromRms(-0.5)).toBe(0);
    expect(levelFromRms(Infinity)).toBe(0);
    expect(levelFromRms(2)).toBe(1);
  });
});

describe("LevelMeter", () => {
  it("renders 12 bars by default and a custom count", () => {
    const { container, rerender } = render(<LevelMeter rms={0} peak={0} />);
    expect(bars(container)).toHaveLength(12);
    rerender(<LevelMeter rms={0} peak={0} bars={5} />);
    expect(bars(container)).toHaveLength(5);
  });

  it("shows no lit bars and value 0 for silence", () => {
    const { container } = render(<LevelMeter rms={0} peak={0} />);
    expect(lit(container)).toBe(0);
    expect(screen.getByRole("meter")).toHaveAttribute("aria-valuenow", "0");
  });

  it("lights the expected number of bars", () => {
    const { container } = render(<LevelMeter rms={0.1} peak={0.1} />);
    // level 0.667 -> bars with (i+1)/12 <= 0.667 -> 8
    expect(lit(container)).toBe(8);
    expect(screen.getByRole("meter")).toHaveAttribute("aria-valuenow", "67");
    expect(screen.queryByText("Input is too loud")).toBeNull();
  });

  it("marks the peak bar", () => {
    const { container } = render(<LevelMeter rms={0.01} peak={0.1} />);
    const peakBar = container.querySelector('[data-peak="true"]');
    expect(peakBar).not.toBeNull();
    expect(bars(container).indexOf(peakBar as Element)).toBe(7);
  });

  it("warns on clipping", () => {
    const { container } = render(<LevelMeter rms={0.5} peak={0.99} />);
    expect(screen.getByText("Input is too loud")).toBeInTheDocument();
    expect(lit(container)).toBeGreaterThan(0);
  });

  it("removes transition classes with reducedMotion", () => {
    const { container, rerender } = render(<LevelMeter rms={0.1} peak={0.1} />);
    expect(container.innerHTML).toContain("transition");
    rerender(<LevelMeter rms={0.1} peak={0.1} reducedMotion />);
    expect(container.innerHTML).not.toContain("transition");
  });

  it("exposes accessible meter attributes", () => {
    render(<LevelMeter rms={0.1} peak={0.1} label="Mic" />);
    const m = screen.getByRole("meter", { name: "Mic" });
    expect(m).toHaveAttribute("aria-valuemin", "0");
    expect(m).toHaveAttribute("aria-valuemax", "100");
    expect(m.querySelector("[data-lit]")).toHaveAttribute("aria-hidden", "true");
  });
});
