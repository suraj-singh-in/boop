import { QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, RouterProvider } from "react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { OnboardingGate } from "@/app/OnboardingGate";
import { createQueryClient } from "@/app/queryClient";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";
import type { TranscriptCompleted } from "@/lib/ipc/generated/TranscriptCompleted";
import { TryPage } from "./TryPage";
import { hotkeyInstruction } from "./tryText";

const cmd = vi.hoisted(() => ({
  getSettings: vi.fn<() => Promise<AppSettings>>(),
  updateSettings: vi.fn<(s: AppSettings) => Promise<AppSettings>>(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);

let emitTranscript: ((t: TranscriptCompleted) => void) | null = null;
vi.mock("@/lib/ipc/events", () => ({
  onEvent: (_name: string, h: (t: TranscriptCompleted) => void) => {
    emitTranscript = h;
    return Promise.resolve(() => undefined);
  },
}));

const SETTINGS = {
  hotkeys: { dictate: "CapsLock", note: "Ctrl+Alt+N", mode: "hold", holdMs: 300 },
  ui: { theme: "system", launchAtLogin: false, closeToTray: true, onboardingCompleted: false },
} as unknown as AppSettings;

function renderAt(path: string) {
  const router = createMemoryRouter(
    [
      { path: "/onboarding/try", element: <TryPage /> },
      { path: "/onboarding/welcome", element: <p>welcome screen</p> },
      {
        path: "/",
        element: (
          <OnboardingGate>
            <p>home screen</p>
          </OnboardingGate>
        ),
      },
    ],
    { initialEntries: [path] },
  );
  render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
  return router;
}

beforeEach(() => {
  vi.clearAllMocks();
  emitTranscript = null;
  cmd.getSettings.mockResolvedValue(SETTINGS);
  cmd.updateSettings.mockImplementation((s) => Promise.resolve(s));
});

describe("hotkeyInstruction", () => {
  it("describes hold and toggle modes with readable key names", () => {
    expect(hotkeyInstruction({ dictate: "CapsLock", command: null, mode: "hold" })).toBe(
      'Hold Caps Lock and say: "Boop is ready". Let go when you\'re done.',
    );
    expect(hotkeyInstruction({ dictate: "Ctrl+Shift+Space", command: null, mode: "toggle" })).toBe(
      'Press Ctrl + Shift + Space, say: "Boop is ready", then press Ctrl + Shift + Space again.',
    );
  });
});

describe("TryPage (S5)", () => {
  it("shows the configured hotkey and instruction", async () => {
    renderAt("/onboarding/try");
    expect(await screen.findByText(/Hold Caps Lock and say/)).toBeInTheDocument();
    expect(screen.getAllByRole("img", { name: "Caps Lock" }).length).toBeGreaterThan(0);
    expect(screen.getByRole("button", { name: "Finish without trying" })).toBeInTheDocument();
  });

  it("fills the result box from transcript_completed and shows success", async () => {
    renderAt("/onboarding/try");
    await screen.findByText(/Hold Caps Lock and say/);
    act(() => emitTranscript?.({ sessionId: "s1", displayText: "Boop is ready." }));
    expect(screen.getByLabelText("What Boop heard")).toHaveValue("Boop is ready.");
    expect(screen.getByRole("status")).toHaveTextContent("You're set.");
    expect(screen.getByRole("button", { name: "Finish" })).toBeInTheDocument();
  });

  it("switches between hold and toggle mode", async () => {
    renderAt("/onboarding/try");
    await userEvent.click(await screen.findByRole("button", { name: "Switch to press-to-start" }));
    await waitFor(() =>
      expect(cmd.updateSettings).toHaveBeenCalledWith(
        expect.objectContaining({ hotkeys: expect.objectContaining({ mode: "toggle" }) }),
      ),
    );
    expect(await screen.findByText(/Press Caps Lock, say/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Switch to hold-to-talk" })).toBeInTheDocument();
  });

  it("changes the hotkey and rejects the notes hotkey", async () => {
    renderAt("/onboarding/try");
    await userEvent.click(await screen.findByRole("button", { name: "Change Dictation hotkey" }));
    const box = screen.getByRole("textbox", { name: /press the new shortcut/ });
    fireEvent.keyDown(box, { key: "n", code: "KeyN", ctrlKey: true, altKey: true });
    expect(screen.getByRole("alert")).toHaveTextContent("Already used for notes");
    fireEvent.keyDown(box, { key: " ", code: "Space", ctrlKey: true, shiftKey: true });
    await waitFor(() =>
      expect(cmd.updateSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          hotkeys: expect.objectContaining({ dictate: "Ctrl+Shift+Space" }),
        }),
      ),
    );
  });

  it("shows a save error (e.g. hotkey taken by another app)", async () => {
    cmd.updateSettings.mockRejectedValue(new Error("Another app already uses that shortcut."));
    renderAt("/onboarding/try");
    await userEvent.click(await screen.findByRole("button", { name: "Switch to press-to-start" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Another app already uses");
  });

  it("Finish saves the completion flag and opens Home", async () => {
    const router = renderAt("/onboarding/try");
    await userEvent.click(await screen.findByRole("button", { name: "Finish without trying" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/"));
    expect(cmd.updateSettings).toHaveBeenCalledWith(
      expect.objectContaining({ ui: expect.objectContaining({ onboardingCompleted: true }) }),
    );
    expect(await screen.findByText("home screen")).toBeInTheDocument();
  });
});

describe("OnboardingGate", () => {
  it("sends a first run to onboarding without showing the main app first", async () => {
    let resolve: (s: AppSettings) => void = () => undefined;
    cmd.getSettings.mockReturnValue(new Promise<AppSettings>((r) => (resolve = r)));
    const router = renderAt("/");
    // Settings still loading (slow on a fresh install): a start-up screen, not Home.
    expect(screen.getByRole("status", { name: "Starting Boop…" })).toBeInTheDocument();
    expect(screen.queryByText("home screen")).not.toBeInTheDocument();
    resolve(SETTINGS);
    await waitFor(() => expect(router.state.location.pathname).toBe("/onboarding/welcome"));
    expect(screen.queryByText("home screen")).not.toBeInTheDocument();
  });

  it("shows the app once onboarding is complete", async () => {
    cmd.getSettings.mockResolvedValue({
      ...SETTINGS,
      ui: { ...SETTINGS.ui, onboardingCompleted: true },
    });
    renderAt("/");
    expect(await screen.findByText("home screen")).toBeInTheDocument();
  });

  it("shows an error with a retry, not the app, when settings cannot be read", async () => {
    cmd.getSettings.mockRejectedValue(new Error("db locked"));
    renderAt("/");
    expect(
      await screen.findByText("Couldn't load settings", {}, { timeout: 15_000 }),
    ).toBeInTheDocument();
    expect(screen.queryByText("home screen")).not.toBeInTheDocument();
    cmd.getSettings.mockResolvedValue({
      ...SETTINGS,
      ui: { ...SETTINGS.ui, onboardingCompleted: true },
    });
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByText("home screen")).toBeInTheDocument();
  }, 20_000);
});
