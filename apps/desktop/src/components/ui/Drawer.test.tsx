import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Drawer } from "./Drawer";

describe("Drawer", () => {
  it("renders a labelled right-anchored dialog when open", () => {
    render(
      <Drawer open onOpenChange={() => {}} title="Details" description="More info">
        content
      </Drawer>,
    );
    const dlg = screen.getByRole("dialog", { name: "Details" });
    expect(dlg).toHaveClass("right-0", "h-full", "w-[420px]");
    expect(dlg).toHaveAccessibleDescription("More info");
    expect(screen.getByText("content")).toBeInTheDocument();
  });

  it("renders nothing when closed", () => {
    render(<Drawer open={false} onOpenChange={() => {}} title="Details" />);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("calls onOpenChange(false) on Escape and the close button", async () => {
    const onChange = vi.fn();
    render(<Drawer open onOpenChange={onChange} title="Details" />);
    await userEvent.keyboard("{Escape}");
    expect(onChange).toHaveBeenCalledWith(false);
    await userEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(onChange).toHaveBeenCalledTimes(2);
  });
});
