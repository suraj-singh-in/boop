import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Skeleton } from "./Skeleton";
import { SkeletonText } from "./SkeletonText";

describe("Skeleton", () => {
  it("is aria-hidden, pulses and applies size", () => {
    const { container } = render(<Skeleton width={120} height={20} />);
    const el = container.firstElementChild as HTMLElement;
    expect(el).toHaveAttribute("aria-hidden", "true");
    expect(el).toHaveClass("animate-pulse", "bg-surface-muted", "rounded-sm");
    expect(el).toHaveStyle({ width: "120px", height: "20px" });
  });

  it("SkeletonText renders the requested number of hidden lines", () => {
    const { container } = render(<SkeletonText lines={4} />);
    expect(container.firstElementChild).toHaveAttribute("aria-hidden", "true");
    expect(container.querySelectorAll('[data-skeleton="true"]')).toHaveLength(4);
  });
});
