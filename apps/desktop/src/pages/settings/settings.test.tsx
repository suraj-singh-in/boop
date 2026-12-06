import { QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, RouterProvider } from "react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import { SettingsSync } from "@/app/SettingsSync";
import { useAppStore } from "@/app/store";
import { useToasts } from "@/components/toast/toastStore";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";
import type { InputDeviceInfo } from "@/lib/ipc/generated/InputDeviceInfo";
import { AudioSettingsPage } from "./AudioSettingsPage";
import { GeneralSettingsPage } from "./GeneralSettingsPage";
import { hotkeyConflict, LANGUAGES } from "./generalSettings";

const cmd = vi.hoisted(() => ({
  getModelCatalogue: vi.fn(() => Promise.resolve([])),
  listInstalledModels: vi.fn(() => Promise.resolve([])),
  getSettings: vi.fn<() => Promise<AppSettings>>(),
  updateSettings: vi.fn<(s: AppSettings) => Promise<AppSettings>>(),
  listInputDevices: vi.fn<() => Promise<InputDeviceInfo[]>>(),
  setInputDevice: vi.fn<(id: string | null) => Promise<void>>(),
  startMicTest: vi.fn<() => Promise<void>>(),
  stopMicTest: vi.fn<() => Promise<void>>(),
  previewCue: vi.fn<(c: string) => Promise<void>>(() => Promise.resolve()),
}));
vi.mock("@/lib/ipc/commands", () => cmd);

const handlers = new Map<string, (p: unknown) => void>();
vi.mock("@/lib/ipc/events", () => ({
  onEvent: (name: string, h: (p: unknown) => void) => {
    handlers.set(name, h);
    return Promise.resolve(() => handlers.delete(name));
  },
}));

const SETTINGS = {
  localOnly: false,
  modelRoot: "D:\\SayAI\\models",
  activeSpeechProviderId: "whisper-local",
  language: "en",
  hotkeys: {
    dictate: "CapsLock",
    note: "Ctrl+Alt+N",
    command: "Ctrl",
    mode: "hold",
    holdMs: 300,
  },
  ui: { theme: "system", launchAtLogin: false, closeToTray: true, onboardingCompleted: true },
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

function renderAt(path: string) {
  const router = createMemoryRouter(
    [
      { path: "/settings/general", element: <GeneralSettingsPage /> },
      { path: "/settings/audio", element: <AudioSettingsPage /> },
      { path: "*", element: <p>elsewhere</p> },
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

const lastSaved = () => cmd.updateSettings.mock.calls.at(-1)?.[0];

beforeEach(() => {
  vi.clearAllMocks();
  handlers.clear();
  useToasts.getState().clear();
  useAppStore.getState().setTheme("system");
  cmd.getSettings.mockResolvedValue(SETTINGS);
  cmd.updateSettings.mockImplementation((s) => Promise.resolve(s));
  cmd.listInputDevices.mockResolvedValue([{ id: "usb", name: "USB Mic", isDefault: true }]);
  cmd.setInputDevice.mockResolvedValue();
  cmd.startMicTest.mockResolvedValue();
  cmd.stopMicTest.mockResolvedValue();
});

describe("generalSettings helpers", () => {
  it("flags the same hotkey for dictation and notes, ignoring case", () => {
    expect(hotkeyConflict("ctrl+alt+n", "Ctrl+Alt+N")).toMatch(/Already used/);
    expect(hotkeyConflict("CapsLock", "Ctrl+Alt+N")).toBeNull();
    expect(hotkeyConflict("CapsLock", undefined)).toBeNull();
  });

  it("offers English first and automatic detection", () => {
    expect(LANGUAGES[0]).toEqual({ value: "en", label: "English" });
    expect(LANGUAGES.map((l) => l.value)).toContain("auto");
  });
});

describe("GeneralSettingsPage (S12)", () => {
  it("shows tabs and the saved values", async () => {
    renderAt("/settings/general");
    expect(screen.getByRole("navigation", { name: "Settings" })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "General" })).toHaveAttribute("aria-current", "page");
    expect(
      await screen.findByRole("button", { name: "Change Dictation hotkey" }),
    ).toHaveTextContent("Caps Lock");
    expect(screen.getByRole("combobox", { name: "Hotkey mode" })).toHaveValue("hold");
    expect(screen.getByRole("combobox", { name: "Spoken language" })).toHaveValue("en");
    expect(screen.getByRole("switch", { name: "Launch at login" })).not.toBeChecked();
    expect(screen.getByRole("switch", { name: "Close to tray" })).toBeChecked();
  });

  it("records a new dictation hotkey, refusing the notes hotkey", async () => {
    renderAt("/settings/general");
    await userEvent.click(await screen.findByRole("button", { name: "Change Dictation hotkey" }));
    const box = screen.getByRole("textbox", { name: /press the new shortcut/ });
    fireEvent.keyDown(box, { key: "n", code: "KeyN", ctrlKey: true, altKey: true });
    expect(screen.getByRole("alert")).toHaveTextContent("Already used");
    fireEvent.keyDown(box, { key: "F8", code: "F8" });
    await waitFor(() => expect(lastSaved()?.hotkeys.dictate).toBe("F8"));
    expect(lastSaved()?.hotkeys.note).toBe("Ctrl+Alt+N");
  });

  it("notes hotkey not set: says so and offers a labelled suggestion", async () => {
    cmd.getSettings.mockResolvedValue({
      ...SETTINGS,
      hotkeys: { ...SETTINGS.hotkeys, note: undefined },
    });
    renderAt("/settings/general");
    expect(await screen.findByText("Not set")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Set to Ctrl+Alt+N" }));
    await waitFor(() => expect(lastSaved()?.hotkeys.note).toBe("Ctrl+Alt+N"));
  });

  it("command hotkey: shows, rejects clashes, turns off and back on", async () => {
    renderAt("/settings/general");
    expect(await screen.findByRole("button", { name: "Change Command hotkey" })).toHaveTextContent(
      "Ctrl",
    );
    await userEvent.click(screen.getByRole("button", { name: "Change Command hotkey" }));
    const box = screen.getByRole("textbox", { name: /press the new shortcut/ });
    fireEvent.keyDown(box, { key: "n", code: "KeyN", ctrlKey: true, altKey: true });
    expect(screen.getByRole("alert")).toHaveTextContent("Already used");
    fireEvent.keyDown(box, { key: "k", code: "KeyK", ctrlKey: true, altKey: true });
    await waitFor(() => expect(lastSaved()?.hotkeys.command).toBe("Ctrl+Alt+K"));

    await userEvent.click(screen.getByRole("button", { name: "Turn off Command hotkey" }));
    await waitFor(() => expect(lastSaved()?.hotkeys.command).toBeNull());
    await userEvent.click(await screen.findByRole("button", { name: /Turn on/ }));
    await waitFor(() => expect(lastSaved()?.hotkeys.command).toBe("Ctrl"));
  });

  it("saves mode, language, launch at login and close to tray", async () => {
    renderAt("/settings/general");
    await userEvent.selectOptions(
      await screen.findByRole("combobox", { name: "Hotkey mode" }),
      "toggle",
    );
    await waitFor(() => expect(lastSaved()?.hotkeys.mode).toBe("toggle"));
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Spoken language" }), "hi");
    await waitFor(() => expect(lastSaved()?.language).toBe("hi"));
    await userEvent.click(screen.getByRole("switch", { name: "Launch at login" }));
    await waitFor(() => expect(lastSaved()?.ui.launchAtLogin).toBe(true));
    await userEvent.click(screen.getByRole("switch", { name: "Close to tray" }));
    await waitFor(() => expect(lastSaved()?.ui.closeToTray).toBe(false));
  });

  it("theme applies at once and is saved", async () => {
    renderAt("/settings/general");
    await userEvent.selectOptions(await screen.findByRole("combobox", { name: "Theme" }), "dark");
    expect(useAppStore.getState().theme).toBe("dark");
    await waitFor(() => expect(lastSaved()?.ui.theme).toBe("dark"));
  });

  it("saves the overlay position and explains Hidden", async () => {
    renderAt("/settings/general");
    const select = await screen.findByRole("combobox", { name: "Overlay position" });
    expect(select).toHaveValue("bottom_center");
    await userEvent.selectOptions(select, "top_right");
    await waitFor(() => expect(lastSaved()?.overlay.position).toBe("top_right"));
    await userEvent.selectOptions(select, "hidden");
    await waitFor(() => expect(lastSaved()?.overlay.position).toBe("hidden"));
    expect(await screen.findByText("You'll still see the state in the tray icon.")).toBeVisible();
  });

  it("pasting options save valid values", async () => {
    renderAt("/settings/general");
    await userEvent.click(await screen.findByText("Pasting"));
    await userEvent.selectOptions(
      screen.getByRole("combobox", { name: "Paste method" }),
      "shift_insert",
    );
    await waitFor(() => expect(lastSaved()?.insertion.method).toBe("shift_insert"));
    const wait = screen.getByRole("spinbutton", { name: "Wait before pasting (ms)" });
    await userEvent.clear(wait);
    await userEvent.type(wait, "150");
    // Nothing is saved while typing (no 1, no 15); leaving the field saves 150.
    expect(lastSaved()?.insertion.pasteDelayMs).not.toBe(15);
    await userEvent.tab();
    await waitFor(() => expect(lastSaved()?.insertion.pasteDelayMs).toBe(150));
    await userEvent.click(screen.getByRole("switch", { name: "Restore my clipboard afterwards" }));
    await waitFor(() => expect(lastSaved()?.insertion.restoreClipboard).toBe(false));
  });

  it("an out-of-range delay shows an error and is not saved", async () => {
    renderAt("/settings/general");
    await userEvent.click(await screen.findByText("Pasting"));
    const wait = screen.getByRole("spinbutton", { name: "Wait before pasting (ms)" });
    fireEvent.change(wait, { target: { value: "900" } });
    fireEvent.blur(wait);
    expect(await screen.findByText(/Enter a number from 0 to 500/)).toBeInTheDocument();
    const restore = screen.getByRole("spinbutton", { name: "Restore clipboard after (ms)" });
    fireEvent.change(restore, { target: { value: "50" } });
    expect(await screen.findByText(/Enter a number from 100 to 2000/)).toBeInTheDocument();
    expect(cmd.updateSettings).not.toHaveBeenCalled();
  });

  it("a refused change (e.g. hotkey taken by Windows) is shown and not applied", async () => {
    cmd.updateSettings.mockRejectedValue(
      new Error("Windows refused to change launch at login: denied"),
    );
    renderAt("/settings/general");
    await userEvent.click(await screen.findByRole("switch", { name: "Launch at login" }));
    await waitFor(() =>
      expect(useToasts.getState().toasts.map((t) => t.message)).toContain(
        "Windows refused to change launch at login: denied",
      ),
    );
    expect(screen.getByRole("switch", { name: "Launch at login" })).not.toBeChecked();
  });

  it("error loading settings with retry", async () => {
    cmd.getSettings.mockRejectedValueOnce(new Error("Database is busy"));
    renderAt("/settings/general");
    expect(await screen.findByText("Couldn't load settings")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("combobox", { name: "Theme" })).toBeInTheDocument();
  });
});

describe("AudioSettingsPage (S13)", () => {
  it("sound cues: switch, volume and preview", async () => {
    renderAt("/settings/audio");
    const sw = await screen.findByRole("switch", { name: "Sound cues" });
    expect(sw).toBeChecked();
    await userEvent.click(screen.getByRole("button", { name: "Play" }));
    expect(cmd.previewCue).toHaveBeenCalledWith("start");
    const slider = screen.getByRole("slider", { name: "Volume" });
    fireEvent.change(slider, { target: { value: "80" } });
    fireEvent.pointerUp(slider);
    await waitFor(() => expect(lastSaved()?.sounds.volume).toBe(80));
    await userEvent.click(sw);
    await waitFor(() => expect(lastSaved()?.sounds.enabled).toBe(false));
  });

  it("shows the microphone picker and live meter", async () => {
    renderAt("/settings/audio");
    expect(screen.getByRole("heading", { level: 1, name: "Audio" })).toBeInTheDocument();
    expect(await screen.findByRole("combobox", { name: "Microphone" })).toBeInTheDocument();
    expect(screen.getByRole("meter", { name: "Microphone level" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Test for 3 seconds" })).toBeInTheDocument();
    expect(cmd.startMicTest).toHaveBeenCalled();
  });
});

describe("SettingsSync", () => {
  it("applies the saved theme and follows settings_changed", async () => {
    cmd.getSettings.mockResolvedValue({ ...SETTINGS, ui: { ...SETTINGS.ui, theme: "dark" } });
    render(
      <QueryClientProvider client={createQueryClient()}>
        <SettingsSync />
      </QueryClientProvider>,
    );
    await waitFor(() => expect(useAppStore.getState().theme).toBe("dark"));
    act(() =>
      handlers.get("settings_changed")?.({ ...SETTINGS, ui: { ...SETTINGS.ui, theme: "light" } }),
    );
    expect(useAppStore.getState().theme).toBe("light");
  });
});
