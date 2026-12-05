import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { phaseLabel } from "./overlayLabel";
import { initialOverlayModel, type OverlayModel } from "./overlayModel";
import { OverlayView } from "./OverlayView";

const model = (m: Partial<OverlayModel>): OverlayModel => {
  const merged = { ...initialOverlayModel, ...m };
  return {
    ...merged,
    label: m.label ?? phaseLabel(merged.phase, merged.elapsedMs, merged.error, merged.mode),
  };
};

const bars = () => [...document.querySelectorAll<HTMLElement>("[data-bar]")];

const controls = () =>
  ["Stop and insert", "Cancel", "Pause", "Resume", "Stop"].filter((n) =>
    screen.queryByRole("button", { name: n }),
  );

const scaleOf = (b: HTMLElement | undefined) =>
  `${Math.round(Number(/scaleY\(([\d.]+)\)/.exec(b?.style.transform ?? "")?.[1] ?? NaN) * 100)}%`;

describe("phaseLabel", () => {
  it("covers every phase", () => {
    expect(phaseLabel("listening", 4000)).toBe("Listening · 0:04");
    expect(phaseLabel("note", 751_000)).toBe("Note · 12:31");
    expect(phaseLabel("paused", 751_000)).toBe("Paused · 12:31");
    expect(phaseLabel("processing", 0)).toBe("Transcribing…");
    expect(phaseLabel("inserted", 0)).toBe("Inserted");
    expect(phaseLabel("copied", 0)).toBe("Copied — press Ctrl+V");
    expect(phaseLabel("error", 0, "Boom")).toBe("Boom");
    expect(phaseLabel("hidden", 0)).toBe("");
  });
});

describe("OverlayView", () => {
  it("renders nothing when hidden", () => {
    const { container } = render(<OverlayView model={model({})} />);
    expect(container).toBeEmptyDOMElement();
  });

  it("listening: red dot, waveform, Local badge, Stop and Cancel", () => {
    render(<OverlayView model={model({ phase: "listening", elapsedMs: 4000 })} />);
    expect(screen.getByRole("status")).toHaveTextContent("Listening · 0:04");
    expect(screen.getByTestId("rec-dot")).toBeInTheDocument();
    expect(bars()).toHaveLength(24);
    expect(screen.getByText("Local")).toBeInTheDocument();
    expect(controls()).toEqual(["Stop and insert", "Cancel"]);
  });

  it("waveform bars follow levels", () => {
    render(<OverlayView model={model({ phase: "listening", levels: [0.25] })} />);
    const b = bars();
    expect(scaleOf(b[23])).toBe("100%");
    expect(scaleOf(b[0])).toBe("8%");
  });

  it("note: Pause and Stop, no waveform", () => {
    render(<OverlayView model={model({ phase: "note", mode: "note", elapsedMs: 751_000 })} />);
    expect(screen.getByRole("status")).toHaveTextContent("Note · 12:31");
    expect(controls()).toEqual(["Pause", "Stop"]);
    expect(bars()).toHaveLength(0);
  });

  it("paused: grey dot, Resume and Stop", () => {
    render(<OverlayView model={model({ phase: "paused", mode: "note", elapsedMs: 751_000 })} />);
    expect(screen.getByRole("status")).toHaveTextContent("Paused · 12:31");
    expect(screen.getByTestId("paused-dot")).toBeInTheDocument();
    expect(screen.queryByTestId("rec-dot")).not.toBeInTheDocument();
    expect(controls()).toEqual(["Resume", "Stop"]);
  });

  it("processing: spinner, Transcribing and Cancel", () => {
    render(<OverlayView model={model({ phase: "processing" })} />);
    expect(screen.getByRole("status")).toHaveTextContent("Transcribing…");
    expect(screen.getByTestId("spinner")).toBeInTheDocument();
    expect(controls()).toEqual(["Cancel"]);
  });

  it("inserted: check icon, no controls", () => {
    render(<OverlayView model={model({ phase: "inserted" })} />);
    expect(screen.getByRole("status")).toHaveTextContent("Inserted");
    expect(screen.getByTestId("icon-inserted")).toBeInTheDocument();
    expect(controls()).toEqual([]);
  });

  it("command mode: Command label, Working on it, Done", () => {
    const { rerender } = render(
      <OverlayView model={model({ phase: "listening", mode: "command", elapsedMs: 4000 })} />,
    );
    expect(screen.getByRole("status")).toHaveTextContent("Command · 0:04");
    rerender(<OverlayView model={model({ phase: "processing", mode: "command" })} />);
    expect(screen.getByRole("status")).toHaveTextContent("Working on it…");
    rerender(<OverlayView model={model({ phase: "inserted", mode: "command" })} />);
    expect(screen.getByRole("status")).toHaveTextContent("Done");
    expect(phaseLabel("listening", 4000, undefined, "command")).toBe("Command · 0:04");
    expect(phaseLabel("processing", 0, undefined, "command")).toBe("Working on it…");
    expect(phaseLabel("inserted", 0, undefined, "command")).toBe("Done");
  });

  it("copied: clipboard icon and hint", () => {
    render(<OverlayView model={model({ phase: "copied" })} />);
    expect(screen.getByRole("status")).toHaveTextContent("Copied — press Ctrl+V");
    expect(screen.getByTestId("icon-copied")).toBeInTheDocument();
  });

  it("error: warning icon, message and Open Boop", async () => {
    const onOpenMain = vi.fn();
    render(
      <OverlayView
        model={model({ phase: "error", error: "Microphone disconnected" })}
        onOpenMain={onOpenMain}
      />,
    );
    expect(screen.getByRole("status")).toHaveTextContent("Microphone disconnected");
    expect(screen.getByTestId("icon-error")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Open Boop" }));
    expect(onOpenMain).toHaveBeenCalledTimes(1);
  });

  it("shows the cloud provider badge", () => {
    render(<OverlayView model={model({ phase: "processing", providerBadge: "Cloud · groq" })} />);
    expect(screen.getByTestId("provider-badge")).toHaveTextContent("Cloud · groq");
  });

  it("buttons call their handlers", async () => {
    const h = { onCancel: vi.fn(), onPause: vi.fn(), onResume: vi.fn(), onStop: vi.fn() };
    const { rerender } = render(<OverlayView model={model({ phase: "listening" })} {...h} />);
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    rerender(<OverlayView model={model({ phase: "note" })} {...h} />);
    await userEvent.click(screen.getByRole("button", { name: "Pause" }));
    await userEvent.click(screen.getByRole("button", { name: "Stop" }));
    rerender(<OverlayView model={model({ phase: "paused" })} {...h} />);
    await userEvent.click(screen.getByRole("button", { name: "Resume" }));
    expect(h.onCancel).toHaveBeenCalledTimes(1);
    expect(h.onPause).toHaveBeenCalledTimes(1);
    expect(h.onStop).toHaveBeenCalledTimes(1);
    expect(h.onResume).toHaveBeenCalledTimes(1);
  });

  it("respects reduced motion", () => {
    const { rerender } = render(
      <OverlayView model={model({ phase: "listening" })} reducedMotion />,
    );
    expect(screen.getByTestId("rec-dot").className).not.toContain("animate-pulse");
    rerender(<OverlayView model={model({ phase: "processing" })} reducedMotion />);
    expect(screen.getByTestId("spinner").getAttribute("class")).not.toContain("animate-spin");
    rerender(<OverlayView model={model({ phase: "processing" })} />);
    expect(screen.getByTestId("spinner").getAttribute("class")).toContain("animate-spin");
  });
});
