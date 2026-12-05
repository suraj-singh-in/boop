import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Diagnostics } from "@/lib/ipc/generated/Diagnostics";

const cmd = vi.hoisted(() => ({
  getDiagnostics: vi.fn(),
  getHardwareProfile: vi.fn(),
  openFolder: vi.fn(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);

import { DiagnosticsDialog } from "./DiagnosticsDialog";

const diag: Diagnostics = {
  appVersion: "9.8.7",
  activeProviderId: "whisper-local",
  computeDevice: "auto",
  language: "en",
  localOnly: false,
  dataFolder: "C:\\data",
  logFolder: "C:\\logs",
  modelFolder: "D:\\models",
  logLines: ["t DEBUG perf: stream closed"],
};

function mount() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <DiagnosticsDialog />
    </QueryClientProvider>,
  );
}

const press = () => fireEvent.keyDown(window, { key: "D", ctrlKey: true, shiftKey: true });

describe("DiagnosticsDialog", () => {
  const writeText = vi.fn<(t: string) => Promise<void>>();

  beforeEach(() => {
    vi.clearAllMocks();
    cmd.getDiagnostics.mockResolvedValue(diag);
    cmd.getHardwareProfile.mockReturnValue(new Promise(() => {}));
    cmd.openFolder.mockResolvedValue(undefined);
    writeText.mockResolvedValue();
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
  });

  it("is closed until Ctrl+Shift+D, then shows the version and log lines", async () => {
    mount();
    expect(screen.queryByRole("dialog")).toBeNull();
    press();
    expect(await screen.findByRole("dialog", { name: "Diagnostics" })).toBeTruthy();
    expect(await screen.findByText("9.8.7")).toBeTruthy();
    expect(screen.getByText(/perf: stream closed/)).toBeTruthy();
  });

  it("copies a report with the version and no transcript text", async () => {
    mount();
    press();
    await screen.findByText("9.8.7");
    fireEvent.click(screen.getByRole("button", { name: "Copy diagnostics" }));
    await waitFor(() => expect(writeText).toHaveBeenCalled());
    const text = writeText.mock.calls[0]?.[0] ?? "";
    expect(text).toContain("9.8.7");
    expect(text.toLowerCase()).not.toContain("transcript");
  });

  it("opens only the named folder kinds", async () => {
    mount();
    press();
    await screen.findByText("9.8.7");
    fireEvent.click(screen.getByRole("button", { name: "Open log folder" }));
    expect(cmd.openFolder).toHaveBeenCalledWith("logs");
  });
});
