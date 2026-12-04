import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Spinner } from "./Spinner";

describe("Spinner", () => {
  it("has a status role with the default label", () => {
    render(<Spinner />);
    expect(screen.getByRole("status")).toHaveTextContent("Loading");
  });

  it("accepts a custom label and hides the icon from assistive tech", () => {
    const { container } = render(<Spinner label="Transcribing" />);
    expect(screen.getByRole("status")).toHaveTextContent("Transcribing");
    expect(container.querySelector("svg")).toHaveAttribute("aria-hidden", "true");
    expect(container.querySelector("svg")).toHaveClass("animate-spin");
  });
});
