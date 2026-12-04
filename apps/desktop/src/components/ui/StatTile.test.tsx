import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { StatTile } from "./StatTile";

describe("StatTile", () => {
  it("renders label, value and sublabel with dt/dd semantics", () => {
    render(
      <StatTile label="Words" value="1,204" sublabel="this week" icon={<svg data-testid="i" />} />,
    );
    expect(screen.getByText("Words").tagName).toBe("DT");
    expect(screen.getByText("1,204").tagName).toBe("DD");
    expect(screen.getByText("this week")).toBeInTheDocument();
    expect(screen.getByTestId("i")).toBeInTheDocument();
  });

  it("shows a skeleton instead of the value while loading", () => {
    const { container } = render(<StatTile label="Words" value="1,204" sublabel="x" loading />);
    expect(screen.queryByText("1,204")).toBeNull();
    expect(screen.queryByText("x")).toBeNull();
    expect(container.querySelector("[data-skeleton]")).not.toBeNull();
    expect(container.firstElementChild).toHaveAttribute("aria-busy", "true");
    expect(screen.getByText("Words")).toBeInTheDocument();
  });
});
