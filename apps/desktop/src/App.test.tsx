import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "@/App";

describe("App", () => {
  it("shows the product name and the default hotkey hint", () => {
    render(<App />);
    expect(screen.getByRole("heading", { name: "SayAI" })).toBeInTheDocument();
    expect(screen.getByText(/hold caps lock/i)).toBeInTheDocument();
  });
});
