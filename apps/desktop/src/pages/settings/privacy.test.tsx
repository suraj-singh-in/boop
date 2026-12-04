import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, RouterProvider } from "react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import { useToasts } from "@/components/toast/toastStore";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";
import { PrivacySettingsPage } from "./PrivacySettingsPage";

const cmd = vi.hoisted(() => ({
  getSettings: vi.fn<() => Promise<AppSettings>>(),
  updateSettings: vi.fn<(s: AppSettings) => Promise<AppSettings>>(),
  deleteAllHistory: vi.fn<() => Promise<number>>(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);

const SETTINGS = {
  localOnly: false,
  activeSpeechProviderId: "whisper-local",
  retention: { history: "forever", keepAudio: false },
} as unknown as AppSettings;

function renderPage() {
  const router = createMemoryRouter(
    [{ path: "/settings/privacy", element: <PrivacySettingsPage /> }],
    {
      initialEntries: ["/settings/privacy"],
    },
  );
  render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
}

const lastSaved = () => cmd.updateSettings.mock.calls.at(-1)?.[0];

beforeEach(() => {
  vi.clearAllMocks();
  useToasts.getState().clear();
  cmd.getSettings.mockResolvedValue(SETTINGS);
  cmd.updateSettings.mockImplementation((s) => Promise.resolve(s));
  cmd.deleteAllHistory.mockResolvedValue(12);
});

describe("PrivacySettingsPage (S16)", () => {
  it("explains Local-only and turns it on", async () => {
    renderPage();
    const sw = await screen.findByRole("switch", { name: "Local-only" });
    expect(screen.getByText(/Online speech and AI providers are blocked/)).toBeInTheDocument();
    expect(screen.getByText(/Ollama\) still work/)).toBeInTheDocument();
    expect(sw).not.toBeChecked();
    await userEvent.click(sw);
    await waitFor(() => expect(lastSaved()?.localOnly).toBe(true));
    await waitFor(() =>
      expect(useToasts.getState().toasts.map((t) => t.message)).toContain("Local-only is on."),
    );
  });

  it("warns when Local-only is on but the default provider is online", async () => {
    cmd.getSettings.mockResolvedValue({
      ...SETTINGS,
      localOnly: true,
      activeSpeechProviderId: "groq-1",
    });
    renderPage();
    expect(await screen.findByText(/dictation won't work until you pick/)).toBeInTheDocument();
  });

  it("saves the retention choice", async () => {
    renderPage();
    const select = await screen.findByRole("combobox", { name: "Keep dictations" });
    expect(select).toHaveValue("forever");
    await userEvent.selectOptions(select, "7d");
    await waitFor(() =>
      expect(lastSaved()?.retention).toEqual({ history: "7d", keepAudio: false }),
    );
  });

  it("keeps audio recordings when asked", async () => {
    renderPage();
    await userEvent.click(await screen.findByRole("switch", { name: "Keep audio recordings" }));
    await waitFor(() => expect(lastSaved()?.retention.keepAudio).toBe(true));
  });

  it("delete all needs the typed word", async () => {
    renderPage();
    await userEvent.click(await screen.findByRole("button", { name: "Delete all history…" }));
    const dialog = screen.getByRole("dialog", { name: "Delete all history?" });
    expect(within(dialog).getByRole("button", { name: "Delete all" })).toBeDisabled();
    await userEvent.type(within(dialog).getByLabelText("Type DELETE to confirm"), "DELETE");
    await userEvent.click(within(dialog).getByRole("button", { name: "Delete all" }));
    await waitFor(() => expect(cmd.deleteAllHistory).toHaveBeenCalledTimes(1));
    await waitFor(() =>
      expect(useToasts.getState().toasts.map((t) => t.message)).toContain("Deleted 12 items."),
    );
  });

  it("a refused save is shown", async () => {
    cmd.updateSettings.mockRejectedValue(new Error("Settings could not be saved."));
    renderPage();
    await userEvent.click(await screen.findByRole("switch", { name: "Local-only" }));
    await waitFor(() =>
      expect(useToasts.getState().toasts.map((t) => t.message)).toContain(
        "Settings could not be saved.",
      ),
    );
  });

  it("load error with retry", async () => {
    cmd.getSettings.mockRejectedValueOnce(new Error("Database is busy"));
    renderPage();
    expect(await screen.findByText("Couldn't load settings")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("switch", { name: "Local-only" })).toBeInTheDocument();
  });
});
