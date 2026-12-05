import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { EventMap } from "@/lib/ipc/events";

type Handler = (payload: never) => void;
const handlers = new Map<string, Handler>();

vi.mock("@/lib/ipc/events", () => ({
  onEvent: (name: string, handler: Handler) => {
    handlers.set(name, handler);
    return Promise.resolve(() => handlers.delete(name));
  },
}));

const cmds = vi.hoisted(() => ({
  getSettings: vi.fn(() => Promise.reject(new Error("no settings in this test"))),
  cancelCapture: vi.fn(() => Promise.resolve()),
  stopCapture: vi.fn(() => Promise.resolve()),
  pauseCapture: vi.fn(() => Promise.resolve()),
  resumeCapture: vi.fn(() => Promise.resolve()),
}));
vi.mock("@/lib/ipc/commands", () => cmds);

vi.mock("./openMain", () => ({ openMainWindow: vi.fn(() => Promise.resolve()) }));

import { Overlay } from "./Overlay";

function fire<K extends keyof EventMap>(name: K, payload: EventMap[K]) {
  act(() => (handlers.get(name) as unknown as (p: EventMap[K]) => void)(payload));
}

beforeEach(() => {
  handlers.clear();
  Object.values(cmds).forEach((m) => m.mockClear());
  window.matchMedia = ((query: string) => ({
    matches: false,
    media: query,
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  })) as unknown as typeof window.matchMedia;
});

afterEach(() => vi.useRealTimers());

describe("Overlay", () => {
  it("is empty until an event arrives, then follows capture states", () => {
    const { container } = render(<Overlay />);
    // Idle: no pill, only the mini bar.
    expect(container.querySelector("[data-phase]")).toBeNull();
    expect(screen.getByTestId("idle-bar")).toBeInTheDocument();
    fire("capture_state_changed", { status: "capturing", mode: "dictation", elapsedMs: 4000 });
    expect(screen.getByRole("status")).toHaveTextContent("Listening · 0:04");
    fire("audio_level", { rms: 0.3, peak: 0.4 });
    fire("capture_state_changed", { status: "processing" });
    expect(screen.getByRole("status")).toHaveTextContent("Transcribing…");
  });

  it("cancel button and Escape call cancelCapture while listening", async () => {
    render(<Overlay />);
    fire("capture_state_changed", { status: "capturing", mode: "dictation" });
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(cmds.cancelCapture).toHaveBeenCalledTimes(1);
    await userEvent.keyboard("{Escape}");
    expect(cmds.cancelCapture).toHaveBeenCalledTimes(2);
  });

  it("Escape cancels while processing but not while paused", async () => {
    render(<Overlay />);
    fire("capture_state_changed", { status: "processing" });
    await userEvent.keyboard("{Escape}");
    expect(cmds.cancelCapture).toHaveBeenCalledTimes(1);
    fire("capture_state_changed", { status: "paused", mode: "note" });
    await userEvent.keyboard("{Escape}");
    expect(cmds.cancelCapture).toHaveBeenCalledTimes(1);
  });

  it("note controls call pause, resume and stop", async () => {
    render(<Overlay />);
    fire("capture_state_changed", { status: "capturing", mode: "note" });
    await userEvent.click(screen.getByRole("button", { name: "Pause" }));
    expect(cmds.pauseCapture).toHaveBeenCalledTimes(1);
    fire("capture_state_changed", { status: "paused", mode: "note" });
    await userEvent.click(screen.getByRole("button", { name: "Resume" }));
    expect(cmds.resumeCapture).toHaveBeenCalledTimes(1);
    await userEvent.click(screen.getByRole("button", { name: "Stop" }));
    expect(cmds.stopCapture).toHaveBeenCalledTimes(1);
  });

  it("swallows command failures", async () => {
    cmds.cancelCapture.mockImplementationOnce(() => Promise.reject(new Error("x")));
    render(<Overlay />);
    fire("capture_state_changed", { status: "capturing" });
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.getByRole("status")).toBeInTheDocument();
  });

  it("shows Inserted then hides after 1.5 s", () => {
    vi.useFakeTimers();
    const { container } = render(<Overlay />);
    fire("capture_state_changed", { status: "processing" });
    fire("insertion_result", { sessionId: "s", outcome: "pasted" });
    expect(screen.getByRole("status")).toHaveTextContent("Inserted");
    act(() => void vi.advanceTimersByTime(1400));
    expect(screen.getByRole("status")).toBeInTheDocument();
    act(() => void vi.advanceTimersByTime(200));
    // Idle: no pill, only the mini bar.
    expect(container.querySelector("[data-phase]")).toBeNull();
    expect(screen.getByTestId("idle-bar")).toBeInTheDocument();
  });

  it("copied_only shows the hint and also fades", () => {
    vi.useFakeTimers();
    const { container } = render(<Overlay />);
    fire("insertion_result", { sessionId: "s", outcome: "copied_only" });
    expect(screen.getByRole("status")).toHaveTextContent("Copied — press Ctrl+V");
    act(() => void vi.advanceTimersByTime(1500));
    // Idle: no pill, only the mini bar.
    expect(container.querySelector("[data-phase]")).toBeNull();
    expect(screen.getByTestId("idle-bar")).toBeInTheDocument();
  });

  it("error stays visible and exposes Open SayAI", () => {
    vi.useFakeTimers();
    render(<Overlay />);
    fire("insertion_result", {
      sessionId: "s",
      outcome: "failed",
      error: {
        code: "TEXT_INSERTION_BLOCKED",
        message: "Could not insert",
        retryable: false,
        details: {},
      },
    });
    act(() => void vi.advanceTimersByTime(5000));
    expect(screen.getByRole("status")).toHaveTextContent("Couldn't paste here");
    expect(screen.getByRole("button", { name: "Open SayAI" })).toBeInTheDocument();
  });

  it("clock ticks once a second while listening", () => {
    vi.useFakeTimers();
    render(<Overlay />);
    fire("capture_state_changed", { status: "capturing", mode: "dictation", elapsedMs: 0 });
    act(() => void vi.advanceTimersByTime(3000));
    expect(screen.getByRole("status")).toHaveTextContent("Listening · 0:03");
  });
});
