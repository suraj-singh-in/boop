import { QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import type { AudioLevel } from "@/lib/ipc/generated/AudioLevel";
import type { InputDeviceInfo } from "@/lib/ipc/generated/InputDeviceInfo";
import { micVerdict } from "./micCheck";
import { MicPage } from "./MicPage";
import { WelcomePage } from "./WelcomePage";

const cmd = vi.hoisted(() => ({
  listInputDevices: vi.fn<() => Promise<InputDeviceInfo[]>>(),
  getSettings: vi.fn(),
  setInputDevice: vi.fn<(id: string | null) => Promise<void>>(),
  startMicTest: vi.fn<() => Promise<void>>(),
  stopMicTest: vi.fn<() => Promise<void>>(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);

let emitLevel: ((l: AudioLevel) => void) | null = null;
const unlisten = vi.fn();
vi.mock("@/lib/ipc/events", () => ({
  onEvent: (_name: string, handler: (l: AudioLevel) => void) => {
    emitLevel = handler;
    return Promise.resolve(unlisten);
  },
}));

const DEVICES: InputDeviceInfo[] = [
  { id: "usb-1", name: "USB Mic", isDefault: false },
  { id: "realtek", name: "Realtek Array", isDefault: true },
];

function renderAt(path: string, element: React.ReactNode) {
  const router = createMemoryRouter(
    [
      { path, element },
      { path: "*", element: <p>elsewhere</p> },
    ],
    { initialEntries: [path] },
  );
  const view = render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
  return { router, ...view };
}

beforeEach(() => {
  emitLevel = null;
  cmd.listInputDevices.mockResolvedValue(DEVICES);
  cmd.getSettings.mockResolvedValue({ inputDeviceId: undefined });
  cmd.setInputDevice.mockResolvedValue();
  cmd.startMicTest.mockResolvedValue();
  cmd.stopMicTest.mockResolvedValue();
});

afterEach(() => {
  vi.useRealTimers();
  vi.clearAllMocks();
});

describe("micVerdict", () => {
  it("classifies silence, speech and clipping", () => {
    expect(micVerdict(0, 0)).toBe("silent");
    expect(micVerdict(0.003, 0.01)).toBe("silent"); // about -50 dBFS
    expect(micVerdict(0.05, 0.3)).toBe("heard");
    expect(micVerdict(0.5, 1)).toBe("too_loud");
  });
});

describe("WelcomePage (S1)", () => {
  it("explains local vs online and goes to the mic step", async () => {
    const { router } = renderAt("/onboarding/welcome", <WelcomePage />);
    expect(screen.getByRole("heading", { level: 1, name: "Welcome to SayAI" })).toBeInTheDocument();
    expect(screen.getByText("Step 1 of 6")).toBeInTheDocument();
    expect(
      screen.getByText("Your voice stays on this computer unless you choose an online provider."),
    ).toBeInTheDocument();
    expect(screen.getByText("On this computer (default)")).toBeInTheDocument();
    expect(screen.getByText("Online provider (optional)")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Get started" }));
    expect(router.state.location.pathname).toBe("/onboarding/mic");
  });
});

describe("MicPage (S2)", () => {
  it("lists devices with Windows default selected and starts the live meter", async () => {
    renderAt("/onboarding/mic", <MicPage />);
    const select = await screen.findByRole("combobox", { name: "Microphone" });
    expect(select).toHaveValue("");
    expect(screen.getByRole("option", { name: "Realtek Array (default)" })).toBeInTheDocument();
    expect(cmd.startMicTest).toHaveBeenCalledTimes(1);
  });

  it("preselects the saved device", async () => {
    cmd.getSettings.mockResolvedValue({ inputDeviceId: "usb-1" });
    renderAt("/onboarding/mic", <MicPage />);
    await waitFor(() =>
      expect(screen.getByRole("combobox", { name: "Microphone" })).toHaveValue("usb-1"),
    );
  });

  it("meter follows audio_level events", async () => {
    renderAt("/onboarding/mic", <MicPage />);
    const meter = await screen.findByRole("meter", { name: "Microphone level" });
    expect(meter).toHaveAttribute("aria-valuenow", "0");
    act(() => emitLevel?.({ rms: 0.1, peak: 0.2 }));
    expect(Number(meter.getAttribute("aria-valuenow"))).toBeGreaterThan(50);
  });

  it("choosing a device saves it and restarts the meter", async () => {
    renderAt("/onboarding/mic", <MicPage />);
    const select = await screen.findByRole("combobox", { name: "Microphone" });
    await userEvent.selectOptions(select, "usb-1");
    await waitFor(() => expect(cmd.startMicTest).toHaveBeenCalledTimes(2));
    expect(cmd.setInputDevice).toHaveBeenCalledWith("usb-1");
    expect(cmd.stopMicTest).toHaveBeenCalledTimes(1);
    await userEvent.selectOptions(select, "");
    await waitFor(() => expect(cmd.setInputDevice).toHaveBeenLastCalledWith(null));
  });

  it("shows an error when the device cannot be selected", async () => {
    cmd.setInputDevice.mockRejectedValue(new Error("Device is busy"));
    renderAt("/onboarding/mic", <MicPage />);
    await userEvent.selectOptions(await screen.findByRole("combobox"), "usb-1");
    expect(await screen.findByText("Device is busy")).toBeInTheDocument();
  });

  it("3 s test reports when it heard speech", async () => {
    renderAt("/onboarding/mic", <MicPage />);
    const button = await screen.findByRole("button", { name: "Test for 3 seconds" });
    vi.useFakeTimers();
    fireEvent.click(button);
    expect(screen.getByRole("button", { name: /Listening for 3 seconds/ })).toBeDisabled();
    act(() => emitLevel?.({ rms: 0.08, peak: 0.4 }));
    act(() => vi.advanceTimersByTime(3000));
    expect(screen.getByRole("status")).toHaveTextContent("We heard you.");
  });

  it("3 s test reports silence", async () => {
    renderAt("/onboarding/mic", <MicPage />);
    const button = await screen.findByRole("button", { name: "Test for 3 seconds" });
    vi.useFakeTimers();
    fireEvent.click(button);
    act(() => emitLevel?.({ rms: 0.0001, peak: 0.001 }));
    act(() => vi.advanceTimersByTime(3000));
    expect(screen.getByRole("status")).toHaveTextContent("We didn't hear anything.");
  });

  it("levels before the test starts do not count", async () => {
    renderAt("/onboarding/mic", <MicPage />);
    const button = await screen.findByRole("button", { name: "Test for 3 seconds" });
    act(() => emitLevel?.({ rms: 0.2, peak: 0.5 }));
    vi.useFakeTimers();
    fireEvent.click(button);
    act(() => vi.advanceTimersByTime(3000));
    expect(screen.getByRole("status")).toHaveTextContent("We didn't hear anything.");
  });

  it("shows the meter error when the microphone cannot start", async () => {
    cmd.startMicTest.mockRejectedValue(new Error("Microphone access is blocked"));
    renderAt("/onboarding/mic", <MicPage />);
    expect(await screen.findByRole("alert")).toHaveTextContent("Microphone access is blocked");
  });

  it("empty state when no microphone is found, with scan again", async () => {
    cmd.listInputDevices.mockResolvedValueOnce([]);
    renderAt("/onboarding/mic", <MicPage />);
    expect(await screen.findByText("No microphone found")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Scan again" }));
    expect(await screen.findByRole("combobox", { name: "Microphone" })).toBeInTheDocument();
  });

  it("error state when devices cannot be listed", async () => {
    cmd.listInputDevices.mockRejectedValue(new Error("Audio service unavailable"));
    renderAt("/onboarding/mic", <MicPage />);
    expect(await screen.findByText("Couldn't list microphones")).toBeInTheDocument();
    expect(screen.getByText("Audio service unavailable")).toBeInTheDocument();
  });

  it("stops the meter when leaving, and navigates back/continue", async () => {
    const { router, unmount } = renderAt("/onboarding/mic", <MicPage />);
    await screen.findByRole("combobox");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(router.state.location.pathname).toBe("/onboarding/hardware");
    await waitFor(() => expect(cmd.stopMicTest).toHaveBeenCalled());
    await waitFor(() => expect(unlisten).toHaveBeenCalled());
    unmount();
  });
});
