import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Card } from "./Card";

describe("Card", () => {
  it("renders title, description, actions and children", () => {
    render(
      <Card title="Hello" description="Desc" actions={<button>Act</button>}>
        <p>Body</p>
      </Card>,
    );
    expect(screen.getByRole("heading", { name: "Hello" })).toBeInTheDocument();
    expect(screen.getByText("Desc")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Act" })).toBeInTheDocument();
    expect(screen.getByText("Body")).toBeInTheDocument();
  });

  it("uses token classes for the default and highlight variants", () => {
    const { container, rerender } = render(<Card>x</Card>);
    const el = container.firstElementChild as HTMLElement;
    expect(el).toHaveClass("rounded-card", "border", "bg-surface", "p-6");
    rerender(<Card variant="highlight">x</Card>);
    expect(container.firstElementChild).toHaveClass("bg-highlight", "border-highlight-border");
  });

  it("omits the header when there is no title, description or actions", () => {
    render(<Card>x</Card>);
    expect(screen.queryByRole("banner")).toBeNull();
    expect(screen.queryByRole("heading")).toBeNull();
  });
});
