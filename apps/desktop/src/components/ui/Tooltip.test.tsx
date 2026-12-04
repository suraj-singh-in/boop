import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { Tooltip } from "./Tooltip";

describe("Tooltip", () => {
  it("shows on keyboard focus and wires aria-describedby, hides on blur", async () => {
    render(
      <Tooltip content="Help text" delayMs={0}>
        <button>Trigger</button>
      </Tooltip>,
    );
    const btn = screen.getByRole("button", { name: "Trigger" });
    expect(screen.queryByRole("tooltip")).toBeNull();
    expect(btn).not.toHaveAttribute("aria-describedby");
    await userEvent.tab();
    const tip = screen.getByRole("tooltip");
    expect(tip).toHaveTextContent("Help text");
    expect(btn).toHaveAttribute("aria-describedby", tip.id);
    await userEvent.tab();
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("shows on hover and hides on unhover", async () => {
    render(
      <Tooltip content="Hover tip" delayMs={0}>
        <button>Trigger</button>
      </Tooltip>,
    );
    const btn = screen.getByRole("button");
    await userEvent.hover(btn);
    expect(screen.getByRole("tooltip")).toBeInTheDocument();
    await userEvent.unhover(btn);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("closes on Escape", async () => {
    render(
      <Tooltip content="Tip" delayMs={0}>
        <button>Trigger</button>
      </Tooltip>,
    );
    await userEvent.tab();
    expect(screen.getByRole("tooltip")).toBeInTheDocument();
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("tooltip")).toBeNull();
    expect(screen.getByRole("button")).not.toHaveAttribute("aria-describedby");
  });

  it("waits for the delay before showing", async () => {
    render(
      <Tooltip content="Slow" delayMs={50}>
        <button>Trigger</button>
      </Tooltip>,
    );
    await userEvent.tab();
    expect(screen.queryByRole("tooltip")).toBeNull();
    expect(await screen.findByRole("tooltip")).toBeInTheDocument();
  });
});
