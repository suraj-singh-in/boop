import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { CaptureState } from "@/lib/ipc/generated/CaptureState";
import { OverlayView } from "./OverlayView";
import { overlayLabel } from "./overlayLabel";

const state = (s: Partial<CaptureState>): CaptureState => ({ status: "idle", ...s });

describe("overlayLabel", () => {
  it.each([
    [{ status: "capturing", mode: "dictation", elapsedMs: 4000 }, "Listening · 0:04"],
    [{ status: "capturing", mode: "note", elapsedMs: 751_000 }, "Note · 12:31"],
    [{ status: "paused", mode: "note", elapsedMs: 751_000 }, "Paused · 12:31"],
    [{ status: "processing" }, "Transcribing…"],
    [{ status: "completed" }, "Inserted"],
    [{ status: "cancelled" }, "Cancelled"],
  ] as const)("%o → %s", (s, label) => {
    expect(overlayLabel(state(s))).toBe(label);
  });

  it("shows the error message when failed", () => {
    expect(
      overlayLabel(
        state({
          status: "failed",
          error: {
            code: "INPUT_DEVICE_UNAVAILABLE",
            message: "Microphone disconnected",
            retryable: true,
            details: {},
          },
        }),
      ),
    ).toBe("Microphone disconnected");
  });
});

describe("OverlayView", () => {
  it("renders nothing when idle", () => {
    const { container } = render(<OverlayView state={state({})} level={0} />);
    expect(container).toBeEmptyDOMElement();
  });

  it("shows recording dot, waveform and Local badge while listening", () => {
    render(
      <OverlayView
        state={state({ status: "capturing", mode: "dictation", processingLocation: "local" })}
        level={0.2}
      />,
    );
    expect(screen.getByRole("status")).toHaveTextContent("Listening · 0:00");
    expect(screen.getByTestId("rec-dot")).toBeInTheDocument();
    expect(screen.getByTestId("waveform")).toBeInTheDocument();
    expect(screen.getByText("Local")).toBeInTheDocument();
  });

  it("marks cloud processing with the provider name", () => {
    render(
      <OverlayView
        state={state({ status: "processing", processingLocation: "cloud", providerId: "groq" })}
        level={0}
      />,
    );
    expect(screen.getByText("Cloud · groq")).toBeInTheDocument();
  });

  it("respects reduced motion", () => {
    render(<OverlayView state={state({ status: "capturing" })} level={1} reducedMotion />);
    expect(screen.getByTestId("rec-dot").className).not.toContain("animate-pulse");
  });
});
