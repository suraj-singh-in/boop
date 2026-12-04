import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

const open = vi.fn();
// The spy returns an Error to make the wrapper throw, so the spy never holds a rejected promise.
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: async (...a: unknown[]) => {
    const r: unknown = await open(...a);
    if (r instanceof Error) throw r;
    return r;
  },
}));

import { PathField } from "./PathField";

const change = () => userEvent.click(screen.getByRole("button", { name: "Change Model folder" }));

describe("PathField", () => {
  beforeEach(() => open.mockReset());

  it("shows the path in mono font with the hint", () => {
    render(
      <PathField
        label="Model folder"
        value="D:\SayAI\models"
        onChange={vi.fn()}
        hint="120 GB free"
      />,
    );
    const path = screen.getByTestId("path-value");
    expect(path).toHaveTextContent("D:\\SayAI\\models");
    expect(path.className).toContain("font-mono");
    expect(screen.getByText("120 GB free")).toBeInTheDocument();
  });

  it("shows a placeholder when empty", () => {
    render(<PathField label="Model folder" value="" onChange={vi.fn()} />);
    expect(screen.getByTestId("path-value")).toHaveTextContent("No folder chosen");
  });

  it("opens a directory picker at the current path and reports the choice", async () => {
    open.mockResolvedValue("E:\\models");
    const onChange = vi.fn();
    render(<PathField label="Model folder" value="D:\SayAI\models" onChange={onChange} />);
    await change();
    expect(open).toHaveBeenCalledWith({
      directory: true,
      multiple: false,
      defaultPath: "D:\\SayAI\\models",
    });
    await waitFor(() => expect(onChange).toHaveBeenCalledWith("E:\\models"));
  });

  it("does nothing when the dialog is cancelled", async () => {
    open.mockResolvedValue(null);
    const onChange = vi.fn();
    render(<PathField label="Model folder" value="D:\x" onChange={onChange} />);
    await change();
    await waitFor(() => expect(open).toHaveBeenCalled());
    expect(onChange).not.toHaveBeenCalled();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("shows an error when the picker fails", async () => {
    open.mockReturnValue(new Error("denied"));
    render(<PathField label="Model folder" value="D:\x" onChange={vi.fn()} hint="hint" />);
    await change();
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not open the folder picker.");
    expect(screen.queryByText("hint")).not.toBeInTheDocument();
  });

  it("shows an error passed in by the caller", () => {
    render(
      <PathField label="Model folder" value="C:\x" onChange={vi.fn()} error="Not enough space" />,
    );
    expect(screen.getByRole("alert")).toHaveTextContent("Not enough space");
  });

  it("can be disabled", () => {
    render(<PathField label="Model folder" value="C:\x" onChange={vi.fn()} disabled />);
    expect(screen.getByRole("button", { name: "Change Model folder" })).toBeDisabled();
  });
});
