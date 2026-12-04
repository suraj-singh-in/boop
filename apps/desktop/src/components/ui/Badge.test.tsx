import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Badge } from "./Badge";

describe("Badge", () => {
  it("local shows 'Local' with an icon", () => {
    const { container } = render(<Badge variant="local" />);
    expect(screen.getByText("Local")).toBeInTheDocument();
    expect(container.querySelector("svg")).toHaveAttribute("aria-hidden", "true");
  });

  it("cloud shows 'Cloud · provider' in the cloud colour with an icon", () => {
    const { container } = render(<Badge variant="cloud" provider="OpenAI" />);
    const el = screen.getByText("Cloud · OpenAI");
    expect(el).toHaveClass("text-cloud", "border-cloud");
    expect(container.querySelector("svg")).not.toBeNull();
  });

  it.each(["success", "warning", "danger", "neutral"] as const)(
    "%s status has text and an icon",
    (variant) => {
      const { container } = render(<Badge variant={variant}>Status text</Badge>);
      expect(screen.getByText("Status text")).toBeInTheDocument();
      expect(container.querySelector("svg")).not.toBeNull();
      expect(container.firstElementChild).toHaveClass("rounded-pill", "text-xs");
    },
  );
});
