import { useState } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { Chip } from "./Chip";

function Toggle() {
  const [on, setOn] = useState(false);
  return (
    <Chip selected={on} onClick={() => setOn(!on)}>
      Filter
    </Chip>
  );
}

describe("Chip", () => {
  it("is plain text without onClick", () => {
    render(<Chip icon={<svg data-testid="i" />}>12 words</Chip>);
    expect(screen.getByText("12 words")).toBeInTheDocument();
    expect(screen.queryByRole("button")).toBeNull();
    expect(screen.getByTestId("i")).toBeInTheDocument();
  });

  it("toggles aria-pressed when it is a button", async () => {
    render(<Toggle />);
    const btn = screen.getByRole("button", { name: "Filter" });
    expect(btn).toHaveAttribute("aria-pressed", "false");
    await userEvent.click(btn);
    expect(btn).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(btn);
    expect(btn).toHaveAttribute("aria-pressed", "false");
  });
});
