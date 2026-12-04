import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Toaster } from "./Toaster";
import { MAX_TOASTS, toast, useToasts } from "./toastStore";

describe("Toaster", () => {
  beforeEach(() => useToasts.getState().clear());
  afterEach(() => vi.useRealTimers());

  it("shows a message and dismisses it", async () => {
    render(<Toaster />);
    act(() => {
      toast.info("Saved");
    });
    expect(screen.getByRole("status")).toHaveTextContent("Saved");
    await userEvent.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });

  it("errors use role=alert and stay until dismissed", () => {
    vi.useFakeTimers();
    render(<Toaster />);
    act(() => {
      toast.error("Microphone disconnected");
    });
    act(() => {
      vi.advanceTimersByTime(60_000);
    });
    expect(screen.getByRole("alert")).toHaveTextContent("Microphone disconnected");
  });

  it("info toasts auto-dismiss", () => {
    vi.useFakeTimers();
    render(<Toaster />);
    act(() => {
      toast.success("Copied");
    });
    act(() => {
      vi.advanceTimersByTime(4_100);
    });
    expect(screen.queryByText("Copied")).not.toBeInTheDocument();
  });

  it("runs the action and closes", async () => {
    const onClick = vi.fn();
    render(<Toaster />);
    act(() => {
      useToasts.getState().show({
        kind: "warning",
        message: "Transcript cancelled",
        action: { label: "Undo", onClick },
      });
    });
    await userEvent.click(screen.getByRole("button", { name: "Undo" }));
    expect(onClick).toHaveBeenCalledOnce();
    expect(screen.queryByText("Transcript cancelled")).not.toBeInTheDocument();
  });

  it(`keeps at most ${MAX_TOASTS}`, () => {
    render(<Toaster />);
    act(() => {
      for (let i = 0; i < 5; i++) toast.info(`t${i}`);
    });
    expect(screen.getAllByRole("status")).toHaveLength(MAX_TOASTS);
    expect(screen.queryByText("t0")).not.toBeInTheDocument();
    expect(screen.getByText("t4")).toBeInTheDocument();
  });
});
