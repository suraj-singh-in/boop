import { useState } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Dialog } from "./Dialog";

function Harness({ onChange }: { onChange?: (o: boolean) => void }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button onClick={() => setOpen(true)}>Opener</button>
      <Dialog
        open={open}
        onOpenChange={(o) => {
          onChange?.(o);
          setOpen(o);
        }}
        title="Confirm"
        description="Are you sure?"
        footer={<button>Yes</button>}
      >
        <input aria-label="Name" />
      </Dialog>
    </>
  );
}

describe("Dialog", () => {
  it("renders nothing when closed", () => {
    render(
      <Dialog open={false} onOpenChange={() => {}} title="T">
        x
      </Dialog>,
    );
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("is a labelled, described modal dialog with a footer", () => {
    render(
      <Dialog
        open
        onOpenChange={() => {}}
        title="Confirm"
        description="Are you sure?"
        footer={<button>Yes</button>}
      >
        body
      </Dialog>,
    );
    const dlg = screen.getByRole("dialog", { name: "Confirm" });
    expect(dlg).toHaveAttribute("aria-modal", "true");
    expect(dlg).toHaveAccessibleDescription("Are you sure?");
    expect(screen.getByRole("button", { name: "Yes" })).toBeInTheDocument();
  });

  it("closes with Escape and with the close button", async () => {
    const onChange = vi.fn();
    render(<Harness onChange={onChange} />);
    await userEvent.click(screen.getByRole("button", { name: "Opener" }));
    await userEvent.keyboard("{Escape}");
    expect(onChange).toHaveBeenLastCalledWith(false);
    expect(screen.queryByRole("dialog")).toBeNull();

    await userEvent.click(screen.getByRole("button", { name: "Opener" }));
    await userEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(onChange).toHaveBeenCalledTimes(2);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("moves focus inside on open and back to the opener on close", async () => {
    render(<Harness />);
    const opener = screen.getByRole("button", { name: "Opener" });
    await userEvent.click(opener);
    expect(screen.getByRole("dialog")).toContainElement(document.activeElement as HTMLElement);
    await userEvent.keyboard("{Escape}");
    expect(opener).toHaveFocus();
  });

  it("keeps Tab and Shift+Tab inside the dialog", async () => {
    render(<Harness />);
    await userEvent.click(screen.getByRole("button", { name: "Opener" }));
    const dlg = screen.getByRole("dialog");
    // Close, Name, Yes
    for (let i = 0; i < 7; i++) {
      await userEvent.tab();
      expect(dlg).toContainElement(document.activeElement as HTMLElement);
    }
    for (let i = 0; i < 7; i++) {
      await userEvent.tab({ shift: true });
      expect(dlg).toContainElement(document.activeElement as HTMLElement);
    }
  });
});
