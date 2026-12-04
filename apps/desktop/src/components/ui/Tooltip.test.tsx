import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { Tooltip } from "./Tooltip";
import { resetTooltipWarmth } from "./tooltipWarmth";

describe("Tooltip", () => {
  beforeEach(() => resetTooltipWarmth());

  it("opens a neighbour at once, without the delay or animation", async () => {
    render(
      <>
        <Tooltip content="First">
          <button>a</button>
        </Tooltip>
        <Tooltip content="Second">
          <button>b</button>
        </Tooltip>
      </>,
    );
    await userEvent.hover(screen.getByRole("button", { name: "a" }));
    expect(await screen.findByRole("tooltip", {}, { timeout: 1000 })).toHaveTextContent("First");
    await userEvent.unhover(screen.getByRole("button", { name: "a" }));
    expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
    await userEvent.hover(screen.getByRole("button", { name: "b" }));
    const second = screen.getByRole("tooltip");
    expect(second).toHaveTextContent("Second");
    expect(second).toHaveAttribute("data-instant");
  });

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
