import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClientProvider } from "@tanstack/react-query";
import { createMemoryRouter, RouterProvider } from "react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import { ImportAudioButton } from "./ImportAudioButton";

const dialog = vi.hoisted(() => ({ open: vi.fn<() => Promise<string | null>>() }));
vi.mock("@tauri-apps/plugin-dialog", () => dialog);
const cmd = vi.hoisted(() => ({
  importAudio: vi.fn<(p: string) => Promise<string>>(),
  cancelImport: vi.fn<() => Promise<void>>(() => Promise.resolve()),
}));
vi.mock("@/lib/ipc/commands", () => cmd);
vi.mock("@/lib/ipc/events", () => ({ onEvent: () => Promise.resolve(() => undefined) }));

function renderIt() {
  const router = createMemoryRouter(
    [
      { path: "/notes", element: <ImportAudioButton /> },
      { path: "/notes/:id", element: <p>note page</p> },
    ],
    { initialEntries: ["/notes"] },
  );
  render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
}

describe("ImportAudioButton", () => {
  beforeEach(() => vi.clearAllMocks());

  it("imports the picked file and opens the new note", async () => {
    dialog.open.mockResolvedValue("C:/rec/call.mp3");
    cmd.importAudio.mockResolvedValue("n1");
    renderIt();
    await userEvent.click(screen.getByRole("button", { name: "Import audio…" }));
    expect(await screen.findByText("note page")).toBeInTheDocument();
    expect(cmd.importAudio).toHaveBeenCalledWith("C:/rec/call.mp3");
  });

  it("does nothing when the picker is closed", async () => {
    dialog.open.mockResolvedValue(null);
    renderIt();
    await userEvent.click(screen.getByRole("button", { name: "Import audio…" }));
    await waitFor(() => expect(dialog.open).toHaveBeenCalled());
    expect(cmd.importAudio).not.toHaveBeenCalled();
  });

  it("shows progress with a cancel button while importing", async () => {
    dialog.open.mockResolvedValue("C:/rec/call.mp3");
    cmd.importAudio.mockReturnValue(new Promise(() => undefined));
    renderIt();
    await userEvent.click(screen.getByRole("button", { name: "Import audio…" }));
    expect(await screen.findByText("Reading the file…")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(cmd.cancelImport).toHaveBeenCalled();
  });
});
