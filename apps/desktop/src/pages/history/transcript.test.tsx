import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, RouterProvider } from "react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import type { TranscriptExportFormat } from "@/lib/ipc/commands";
import type { TranscriptDocument } from "@/lib/ipc/generated/TranscriptDocument";
import { durationFromSegments, exportFileName, segmentTime, versions } from "./transcriptView";
import { TranscriptPage } from "./TranscriptPage";

const cmd = vi.hoisted(() => ({
  getTranscript: vi.fn<(id: string) => Promise<TranscriptDocument>>(),
  getSessionAudio: vi.fn(() => Promise.resolve(new ArrayBuffer(0))),
  updateTranscriptText: vi.fn<(id: string, t: string | null) => Promise<void>>(),
  deleteTranscript: vi.fn<(id: string) => Promise<void>>(),
  exportTranscript: vi.fn<(id: string, f: TranscriptExportFormat, p: string) => Promise<string>>(),
  listAiProviders: vi.fn(() => Promise.resolve([])),
  listAiResults: vi.fn(() => Promise.resolve([])),
  runTextAction: vi.fn(),
  cancelTextAction: vi.fn(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);
vi.mock("@/lib/ipc/events", () => ({ onEvent: () => Promise.resolve(() => undefined) }));

const save = vi.hoisted(() => vi.fn<() => Promise<string | null>>());
vi.mock("@tauri-apps/plugin-dialog", () => ({ save: () => save() }));

const DOC: TranscriptDocument = {
  id: "t1",
  sessionId: "s1",
  rawText: "um send the report to priya",
  normalizedText: "Send the report to Priya.",
  polishedText: "Please send the report to Priya.",
  language: "en",
  segments: [
    {
      id: "g2",
      sessionId: "s1",
      sequence: 1,
      text: "to Priya.",
      startMs: 1500,
      endMs: 4200,
      isFinal: true,
    },
    {
      id: "g1",
      sessionId: "s1",
      sequence: 0,
      text: "Send the report",
      startMs: 0,
      endMs: 1500,
      isFinal: true,
    },
  ],
  providerId: "whisper-local",
  modelId: "whisper-small-en",
  processingLocation: "local",
  createdAt: "2026-12-04T09:00:00.000Z",
};

const writeText = vi.fn<(t: string) => Promise<void>>();

function renderPage() {
  const router = createMemoryRouter(
    [
      { path: "/history/:id", element: <TranscriptPage /> },
      { path: "/history", element: <p>history list</p> },
    ],
    { initialEntries: ["/history/t1"] },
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
  cmd.getTranscript.mockResolvedValue(DOC);
  cmd.updateTranscriptText.mockResolvedValue();
  cmd.deleteTranscript.mockResolvedValue();
  cmd.exportTranscript.mockImplementation((_i, _f, p) => Promise.resolve(p));
  save.mockResolvedValue("C:\\Users\\me\\Documents\\report.srt");
  writeText.mockResolvedValue();
  Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
});

describe("transcriptView", () => {
  it("versions: current first, raw, then polished when present", () => {
    expect(versions(DOC, "x").map((v) => v.label)).toEqual(["Current", "Raw", "Polished"]);
    expect(
      versions({ ...DOC, editedText: "e", polishedText: undefined }, "e").map((v) => v.label),
    ).toEqual(["Edited", "Raw"]);
  });

  it("duration from the latest segment end, timestamps with tenths", () => {
    expect(durationFromSegments(DOC.segments)).toBe(4200);
    expect(durationFromSegments([])).toBeUndefined();
    expect(segmentTime(0)).toBe("0:00.0");
    expect(segmentTime(65_340)).toBe("1:05.3");
    expect(segmentTime(undefined)).toBe("");
  });

  it("export file names are short and Windows-safe", () => {
    expect(exportFileName("Send the report: Q3/Q4 to Priya today please now", "md")).toBe(
      "Send the report Q3 Q4 to.md",
    );
    expect(exportFileName("   ", "txt")).toBe("transcript.txt");
    expect(exportFileName("Ends with dots...", "srt")).toBe("Ends with dots.srt");
  });
});

describe("TranscriptPage (S8)", () => {
  it("shows the display text, metadata and collapsible segments in order", async () => {
    renderPage();
    const box = await screen.findByLabelText("Transcript text");
    expect(box).toHaveValue("Please send the report to Priya.");
    expect(screen.getByText("whisper-small-en")).toBeInTheDocument();
    expect(screen.getByText("0:04")).toBeInTheDocument();
    expect(screen.getByText("Local")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Show segments (2)" }));
    expect(screen.getByRole("button", { name: "Hide segments" })).toHaveAttribute(
      "aria-expanded",
      "true",
    );
    const items = within(screen.getByRole("list")).getAllByRole("listitem");
    expect(items[0]).toHaveTextContent("0:00–0:01Send the report");
    expect(items[1]).toHaveTextContent("0:01–0:04to Priya.");
  });

  it("switches between versions; non-current versions are read-only", async () => {
    renderPage();
    await screen.findByLabelText("Transcript text");
    await userEvent.click(screen.getByRole("radio", { name: "Raw" }));
    expect(screen.getByTestId("version-text")).toHaveTextContent("um send the report to priya");
    expect(screen.queryByLabelText("Transcript text")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("radio", { name: "Current" }));
    expect(screen.getByLabelText("Transcript text")).toBeInTheDocument();
  });

  it("Save is enabled only after a change and saves the edit", async () => {
    renderPage();
    const box = await screen.findByLabelText("Transcript text");
    const saveBtn = screen.getByRole("button", { name: "Save" });
    expect(saveBtn).toBeDisabled();
    await userEvent.clear(box);
    await userEvent.type(box, "Edited text.");
    expect(saveBtn).toBeEnabled();
    await userEvent.click(saveBtn);
    await waitFor(() =>
      expect(cmd.updateTranscriptText).toHaveBeenCalledWith("t1", "Edited text."),
    );
  });

  it("Discard changes restores the text", async () => {
    renderPage();
    const box = await screen.findByLabelText("Transcript text");
    await userEvent.type(box, " extra");
    await userEvent.click(screen.getByRole("button", { name: "Discard changes" }));
    expect(box).toHaveValue("Please send the report to Priya.");
  });

  it("Restore original clears an edit", async () => {
    cmd.getTranscript.mockResolvedValue({ ...DOC, editedText: "My edit." });
    renderPage();
    expect(await screen.findByLabelText("Transcript text")).toHaveValue("My edit.");
    expect(screen.getByRole("radio", { name: "Edited" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Restore original" }));
    await waitFor(() => expect(cmd.updateTranscriptText).toHaveBeenCalledWith("t1", null));
  });

  it("shows a save error", async () => {
    cmd.updateTranscriptText.mockRejectedValue(new Error("Text is too long."));
    renderPage();
    const box = await screen.findByLabelText("Transcript text");
    await userEvent.type(box, "!");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Text is too long.");
  });

  it("Copy copies what is in the editor", async () => {
    renderPage();
    const box = await screen.findByLabelText("Transcript text");
    await userEvent.type(box, "!");
    await userEvent.click(screen.getByRole("button", { name: "Copy" }));
    await waitFor(() =>
      expect(writeText).toHaveBeenCalledWith("Please send the report to Priya.!"),
    );
  });

  it("exports in the chosen format to the path from the save dialog", async () => {
    renderPage();
    await screen.findByLabelText("Transcript text");
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Export as" }), "srt");
    await userEvent.click(screen.getByRole("button", { name: "Export…" }));
    await waitFor(() =>
      expect(cmd.exportTranscript).toHaveBeenCalledWith(
        "t1",
        "srt",
        "C:\\Users\\me\\Documents\\report.srt",
      ),
    );
  });

  it("copies one segment line from the segments block", async () => {
    renderPage();
    await screen.findByLabelText("Transcript text");
    await userEvent.click(screen.getByRole("button", { name: "Show segments (2)" }));
    await userEvent.click(screen.getByRole("button", { name: "Copy line at 0:01" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith("to Priya."));
  });

  it("hides the segments block when there is only one segment", async () => {
    cmd.getTranscript.mockResolvedValue({ ...DOC, segments: DOC.segments.slice(0, 1) });
    renderPage();
    await screen.findByLabelText("Transcript text");
    expect(screen.queryByRole("button", { name: /segments/i })).not.toBeInTheDocument();
  });

  it("a cancelled save dialog exports nothing", async () => {
    save.mockResolvedValue(null);
    renderPage();
    await screen.findByLabelText("Transcript text");
    await userEvent.click(screen.getByRole("button", { name: "Export…" }));
    await waitFor(() => expect(save).toHaveBeenCalled());
    expect(cmd.exportTranscript).not.toHaveBeenCalled();
  });

  it("Delete confirms, deletes and returns to History", async () => {
    const router = renderPage();
    await screen.findByLabelText("Transcript text");
    await userEvent.click(screen.getByRole("button", { name: "Delete" }));
    const dialog = screen.getByRole("dialog", { name: "Delete this dictation?" });
    await userEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/history"));
    expect(cmd.deleteTranscript).toHaveBeenCalledWith("t1");
  });

  it("error state with retry and a way back", async () => {
    cmd.getTranscript.mockRejectedValueOnce(new Error("Transcript not found"));
    renderPage();
    expect(await screen.findByText("Couldn't open this transcript")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "History" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByLabelText("Transcript text")).toBeInTheDocument();
  });
});
