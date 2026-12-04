import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { EmptyState } from "./EmptyState";

describe("EmptyState", () => {
  it("renders title, description and action", () => {
    render(
      <EmptyState
        icon={<svg data-testid="icon" />}
        title="No history yet"
        description="Dictate something to see it here."
        action={<button>Start dictating</button>}
      />,
    );
    expect(screen.getByRole("heading", { name: "No history yet" })).toBeInTheDocument();
    expect(screen.getByText("Dictate something to see it here.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Start dictating" })).toBeInTheDocument();
    expect(screen.getByTestId("icon").parentElement).toHaveAttribute("aria-hidden", "true");
  });

  it("renders with only a title", () => {
    render(<EmptyState title="Nothing here" />);
    expect(screen.getByRole("heading", { name: "Nothing here" })).toBeInTheDocument();
    expect(screen.queryByRole("button")).toBeNull();
  });
});
