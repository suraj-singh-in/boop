import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

const open = vi.fn();
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: async (...a: unknown[]) => {
    const r: unknown = await open(...a);
    if (r instanceof Error) throw r;
    return r;
  },
}));

import { HookSettings } from "./HookSettings";

const chooseBtn = () => screen.getByRole("button", { name: "Choose program" });
const sw = () => screen.getByRole("switch", { name: "Run my post-processing program" });

describe("HookSettings (T-114)", () => {
  beforeEach(() => open.mockReset());

  it("is off by default and warns about trusting the program", () => {
    render(<HookSettings hook={{ enabled: false }} onChange={vi.fn()} />);
    expect(sw()).not.toBeChecked();
    expect(screen.getByText(/Only use a program you trust/)).toBeInTheDocument();
    expect(screen.getByTestId("hook-path")).toHaveTextContent("No program chosen");
  });

  it("asks to choose a program before it can be turned on", async () => {
    const onChange = vi.fn();
    render(<HookSettings hook={{ enabled: false }} onChange={onChange} />);
    await userEvent.click(sw());
    expect(screen.getByRole("alert")).toHaveTextContent("Choose a program first.");
    expect(onChange).not.toHaveBeenCalled();
  });

  it("turns on once a program is chosen", async () => {
    const onChange = vi.fn();
    render(
      <HookSettings hook={{ enabled: false, path: "C:/tools/fix.exe" }} onChange={onChange} />,
    );
    expect(screen.getByTestId("hook-path")).toHaveTextContent("C:/tools/fix.exe");
    await userEvent.click(sw());
    expect(onChange).toHaveBeenCalledWith({ enabled: true, path: "C:/tools/fix.exe" });
  });

  it("turns off", async () => {
    const onChange = vi.fn();
    render(<HookSettings hook={{ enabled: true, path: "C:/a.exe" }} onChange={onChange} />);
    await userEvent.click(sw());
    expect(onChange).toHaveBeenCalledWith({ enabled: false, path: "C:/a.exe" });
  });

  it("picks only .exe files and reports the choice", async () => {
    open.mockResolvedValue("D:/bin/polish.exe");
    const onChange = vi.fn();
    render(<HookSettings hook={{ enabled: false }} onChange={onChange} />);
    await userEvent.click(chooseBtn());
    await waitFor(() =>
      expect(onChange).toHaveBeenCalledWith({ enabled: false, path: "D:/bin/polish.exe" }),
    );
    expect(open).toHaveBeenCalledWith(
      expect.objectContaining({
        directory: false,
        filters: [{ name: "Program", extensions: ["exe"] }],
      }),
    );
  });

  it("does nothing when the picker is cancelled and shows an error when it fails", async () => {
    open.mockResolvedValue(null);
    const onChange = vi.fn();
    render(<HookSettings hook={{ enabled: false }} onChange={onChange} />);
    await userEvent.click(chooseBtn());
    await waitFor(() => expect(open).toHaveBeenCalled());
    expect(onChange).not.toHaveBeenCalled();
    open.mockReturnValue(new Error("denied"));
    await userEvent.click(chooseBtn());
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not open the file picker.");
  });

  it("can be disabled while saving", () => {
    render(<HookSettings hook={{ enabled: false }} onChange={vi.fn()} disabled />);
    expect(chooseBtn()).toBeDisabled();
    expect(sw()).toBeDisabled();
  });
});
