import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Waveform } from "./Waveform";

const scaleOf = (b: HTMLElement | undefined) =>
  `${Math.round(Number(/scaleY\(([\d.]+)\)/.exec(b?.style.transform ?? "")?.[1] ?? NaN) * 100)}%`;
function heights(container: HTMLElement) {
  return [...container.querySelectorAll<HTMLElement>("[data-bar]")].map((b) => scaleOf(b));
}

describe("Waveform", () => {
  it("is aria-hidden and renders 24 bars by default", () => {
    const { container } = render(<Waveform levels={[]} />);
    expect(container.firstElementChild).toHaveAttribute("aria-hidden", "true");
    expect(heights(container)).toHaveLength(24);
  });

  it("keeps the most recent levels last and pads on the left", () => {
    const { container } = render(<Waveform levels={[0.5, 1]} bars={4} />);
    expect(heights(container)).toEqual(["8%", "8%", "50%", "100%"]);
  });

  it("uses only the last N levels and clamps", () => {
    const { container } = render(<Waveform levels={[0.2, 0.3, 2, 0.6]} bars={3} />);
    expect(heights(container)).toEqual(["30%", "100%", "60%"]);
  });

  it("renders static mid bars with reduced motion", () => {
    const { container } = render(<Waveform levels={[1, 1, 1]} bars={3} reducedMotion />);
    expect(heights(container)).toEqual(["50%", "50%", "50%"]);
  });

  it("gain amplifies quiet levels before clamping", () => {
    const { container } = render(<Waveform levels={[0.05, 0.5]} bars={2} gain={4} />);
    expect(heights(container)).toEqual(["20%", "100%"]);
  });

  it("applies the colour", () => {
    const { container } = render(<Waveform levels={[1]} bars={1} color="recording" />);
    expect(container.querySelector("[data-bar]")).toHaveClass("bg-recording", "w-1");
    const thin = render(<Waveform levels={[1]} bars={1} thin />);
    expect(thin.container.querySelector("[data-bar]")).toHaveClass("w-0.5");
  });
});
