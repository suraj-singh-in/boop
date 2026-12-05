import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import { UpdatesSection } from "./UpdatesSection";

const cmd = vi.hoisted(() => ({
  checkForUpdate: vi.fn(),
  installUpdate: vi.fn(() => Promise.resolve()),
}));
vi.mock("@/lib/ipc/commands", () => cmd);

function renderIt() {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <UpdatesSection />
    </QueryClientProvider>,
  );
}

describe("UpdatesSection", () => {
  beforeEach(() => vi.clearAllMocks());

  it("says when SayAI is up to date", async () => {
    cmd.checkForUpdate.mockResolvedValue(null);
    renderIt();
    await userEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    expect(await screen.findByText("SayAI is up to date.")).toBeInTheDocument();
  });

  it("offers a newer version with notes and installs it", async () => {
    cmd.checkForUpdate.mockResolvedValue({
      version: "0.2.0",
      currentVersion: "0.1.0",
      notes: "Hinglish and sound cues.",
    });
    renderIt();
    await userEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    expect(await screen.findByText(/SayAI 0.2.0 is available/)).toBeInTheDocument();
    expect(screen.getByText("Hinglish and sound cues.")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Install and restart" }));
    expect(cmd.installUpdate).toHaveBeenCalled();
  });

  it("shows why updates are unavailable", async () => {
    cmd.checkForUpdate.mockImplementation(() => {
      throw new Error("Updates aren't set up in this build.");
    });
    renderIt();
    await userEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("set up");
  });
});
