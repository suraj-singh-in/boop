import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, RouterProvider } from "react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import { useAppStore } from "@/app/store";
import { Sidebar } from "@/components/Sidebar";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";
import { GeneralSettingsPage } from "./GeneralSettingsPage";

const cmd = vi.hoisted(() => ({
  getModelCatalogue: vi.fn(() => Promise.resolve([])),
  listInstalledModels: vi.fn(() => Promise.resolve([])),
  getSettings: vi.fn<() => Promise<AppSettings>>(),
  updateSettings: vi.fn<(s: AppSettings) => Promise<AppSettings>>(),
  listSpeechProviders: vi.fn(() => Promise.resolve([])),
}));
vi.mock("@/lib/ipc/commands", () => cmd);
vi.mock("@/lib/ipc/events", () => ({
  onEvent: () => Promise.resolve(() => undefined),
}));

const SETTINGS = {
  localOnly: false,
  modelRoot: "D:/SayAI/models",
  activeSpeechProviderId: "whisper-local",
  language: "en",
  hotkeys: { dictate: "CapsLock", note: "Ctrl+Alt+N", mode: "hold", holdMs: 300 },
  ui: {
    theme: "system",
    launchAtLogin: false,
    closeToTray: true,
    onboardingCompleted: true,
    appLanguage: "en",
  },
  overlay: { position: "bottom_center" },
  insertion: {
    method: "paste",
    restoreClipboard: true,
    pasteRestoreDelayMs: 400,
    pasteDelayMs: 0,
  },
  sounds: { enabled: true, volume: 60 },
  text: { removeFillers: true, vocabulary: [] },
  hook: { enabled: false },
} as unknown as AppSettings;

beforeEach(() => {
  vi.clearAllMocks();
  useAppStore.getState().setLanguage("en");
  cmd.getSettings.mockResolvedValue(SETTINGS);
  cmd.updateSettings.mockImplementation((s) => Promise.resolve(s));
});

describe("App language setting", () => {
  it("switching to Hindi saves ui.appLanguage, sets <html lang> and relabels the sidebar", async () => {
    const router = createMemoryRouter(
      [
        {
          path: "*",
          element: (
            <>
              <Sidebar />
              <GeneralSettingsPage />
            </>
          ),
        },
      ],
      { initialEntries: ["/settings/general"] },
    );
    render(
      <QueryClientProvider client={createQueryClient()}>
        <RouterProvider router={router} />
      </QueryClientProvider>,
    );

    expect(screen.getByRole("link", { name: "Home" })).toBeInTheDocument();
    const picker = await screen.findByRole("combobox", { name: "App language" });
    expect(picker).toHaveValue("en");

    await userEvent.selectOptions(picker, "hi");

    await waitFor(() => expect(cmd.updateSettings).toHaveBeenCalled());
    expect(cmd.updateSettings.mock.calls.at(-1)?.[0].ui.appLanguage).toBe("hi");
    expect(document.documentElement.lang).toBe("hi");
    expect(await screen.findByRole("link", { name: "होम" })).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "Home" })).not.toBeInTheDocument();
    expect(screen.getByRole("link", { name: "इतिहास" })).toBeInTheDocument();
  });
});
