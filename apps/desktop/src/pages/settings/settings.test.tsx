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
  getSettings: vi.fn<() => Promise<AppSettings>>(),
  updateSettings: vi.fn<(s: AppSettings) => Promise<AppSettings>>(),
  listInputDevices: vi.fn<() => Promise<InputDeviceInfo[]>>(),
  setInputDevice: vi.fn<(id: string | null) => Promise<void>>(),
  startMicTest: vi.fn<() => Promise<void>>(),
  stopMicTest: vi.fn<() => Promise<void>>(),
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
  hotkeys: { dictate: "CapsLock", note: "Ctrl+Alt+N", mode: "hold", holdMs: 300 },
  ui: { theme: "system", launchAtLogin: false, closeToTray: true, onboardingCompleted: true },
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
    expect(await screen.findByRole("img", { name: "Caps Lock" })).toBeInTheDocument();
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
