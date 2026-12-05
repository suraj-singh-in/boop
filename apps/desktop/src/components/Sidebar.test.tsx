import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import type { SpeechProviderInfo } from "@/lib/ipc/commands";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";
import { Sidebar } from "./Sidebar";

const cmd = vi.hoisted(() => ({
  getSettings: vi.fn<() => Promise<AppSettings>>(),
  listSpeechProviders: vi.fn<() => Promise<SpeechProviderInfo[]>>(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);

const provider = (extra: Partial<SpeechProviderInfo>): SpeechProviderInfo => ({
  id: "whisper-local",
  kind: "whisper_local",
  displayName: "Whisper (this computer)",
  preset: null,
  baseUrl: null,
  model: null,
  location: "local",
  hasKey: false,
  keyMask: null,
  isActive: true,
  disclosureAccepted: true,
  ...extra,
});

function renderSidebar() {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <MemoryRouter>
        <Sidebar />
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  cmd.getSettings.mockResolvedValue({
    localOnly: false,
    hotkeys: { dictate: "CapsLock", mode: "hold" },
  } as AppSettings);
  cmd.listSpeechProviders.mockResolvedValue([provider({})]);
});

describe("Sidebar footer (UI_SPEC §5)", () => {
  it("shows no engine name or hotkey hint for a local provider", async () => {
    renderSidebar();
    expect(await screen.findByRole("link", { name: "Settings" })).toBeInTheDocument();
    await new Promise((r) => setTimeout(r, 0));
    expect(screen.queryByTestId("provider-chip")).not.toBeInTheDocument();
    expect(screen.queryByText(/Whisper/)).not.toBeInTheDocument();
    expect(screen.queryByText(/to dictate/)).not.toBeInTheDocument();
    expect(screen.queryByText("Local-only mode")).not.toBeInTheDocument();
  });

  it("shows an online provider and Local-only from saved settings", async () => {
    cmd.getSettings.mockResolvedValue({
      localOnly: true,
      hotkeys: { dictate: "Ctrl+Shift+Space", mode: "toggle" },
    } as AppSettings);
    cmd.listSpeechProviders.mockResolvedValue([
      provider({ id: "g", displayName: "Groq", location: "cloud", isActive: true }),
    ]);
    renderSidebar();
    expect(await screen.findByText("Local-only mode")).toBeInTheDocument();
    expect(await screen.findByText("Cloud · Groq")).toBeInTheDocument();
  });
});
