import { QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import type { Note, NoteListItem } from "@/lib/ipc/commands";
import type { CaptureState } from "@/lib/ipc/generated/CaptureState";
import type { TranscriptDocument } from "@/lib/ipc/generated/TranscriptDocument";
import type { TranscriptFinal } from "@/lib/ipc/generated/TranscriptFinal";
import { appendToNotes, noteAiText, saveLabel } from "./noteEditor";
import { NoteEditorPage } from "./NoteEditorPage";
import { NotesPage } from "./NotesPage";
import { mergeSegment, phaseOf } from "./useNoteRecording";

const cmd = vi.hoisted(() => ({
  listNotes: vi.fn<(q?: string) => Promise<NoteListItem[]>>(),
  createNote: vi.fn<() => Promise<Note>>(),
  getNote: vi.fn<(id: string) => Promise<Note>>(),
  updateNote: vi.fn<(id: string, t: string, b: string) => Promise<Note>>(),
  deleteNote: vi.fn<(id: string) => Promise<void>>(),
  getTranscript: vi.fn<(id: string) => Promise<TranscriptDocument>>(),
  startCapture: vi.fn<(mode: string, noteId?: string) => Promise<{ sessionId: string }>>(),
  getCaptureState: vi.fn<() => Promise<CaptureState>>(),
  pauseCapture: vi.fn<() => Promise<void>>(),
  resumeCapture: vi.fn<() => Promise<void>>(),
  stopCapture: vi.fn<() => Promise<void>>(),
  listAiProviders: vi.fn(() =>
    Promise.resolve([
      {
        id: "ollama",
        kind: "openai_compatible_chat",
        displayName: "Ollama",
        baseUrl: null,
        cleanupModel: "a",
        generalModel: "b",
        location: "local",
        hasKey: false,
        keyMask: null,
        isActive: true,
        disclosureAccepted: true,
      },
    ]),
  ),
  listAiResults: vi.fn(() => Promise.resolve([])),
  runTextAction: vi.fn(() => Promise.resolve("ai-1")),
  cancelTextAction: vi.fn(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);

const handlers = new Map<string, (p: unknown) => void>();
vi.mock("@/lib/ipc/events", () => ({
  onEvent: (name: string, h: (p: unknown) => void) => {
    handlers.set(name, h);
    return Promise.resolve(() => handlers.delete(name));
  },
}));
const emitState = (s: CaptureState) => act(() => handlers.get("capture_state_changed")?.(s));
const emitFinal = (t: TranscriptFinal) => act(() => handlers.get("transcript_final")?.(t));

const NOTE: Note = {
  id: "n1",
  sessionId: null,
  title: "Standup",
  bodyMarkdown: "- ship T-072",
  transcriptId: null,
  createdAt: "2026-12-04T09:00:00.000Z",
  updatedAt: "2026-12-04T09:00:00.000Z",
};

const seg = (sequence: number, text: string, startMs: number) => ({
  id: `g${sequence}`,
  sessionId: "rec-1",
  sequence,
  text,
  startMs,
  isFinal: true,
});

const writeText = vi.fn<(t: string) => Promise<void>>();

function renderAt(path: string) {
  const router = createMemoryRouter(
    [
      { path: "/notes", element: <NotesPage /> },
      { path: "/notes/:id", element: <NoteEditorPage /> },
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
  vi.clearAllMocks();
  handlers.clear();
  cmd.listNotes.mockImplementation((q) =>
    Promise.resolve(
      q
        ? []
        : [
            { id: "n1", title: "Standup", preview: "ship T-072", updatedAt: NOTE.updatedAt },
            { id: "n2", title: "Ideas", preview: "", updatedAt: NOTE.updatedAt },
          ],
    ),
  );
  cmd.createNote.mockResolvedValue({ ...NOTE, id: "n-new", title: "Untitled note" });
  cmd.getNote.mockResolvedValue(NOTE);
  cmd.updateNote.mockImplementation((id, title, bodyMarkdown) =>
    Promise.resolve({ ...NOTE, id, title, bodyMarkdown }),
  );
  cmd.deleteNote.mockResolvedValue();
  cmd.startCapture.mockResolvedValue({ sessionId: "rec-1" });
  cmd.getCaptureState.mockResolvedValue({
    sessionId: "rec-1",
    mode: "note",
    status: "capturing",
    processingLocation: "local",
    elapsedMs: 0,
  });
  cmd.pauseCapture.mockResolvedValue();
  cmd.resumeCapture.mockResolvedValue();
  cmd.stopCapture.mockResolvedValue();
  writeText.mockResolvedValue();
  Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
});

afterEach(() => vi.useRealTimers());

describe("helpers", () => {
  it("maps capture status to recorder phase", () => {
    expect(phaseOf("capturing")).toBe("recording");
    expect(phaseOf("paused")).toBe("paused");
    expect(phaseOf("processing")).toBe("finishing");
    expect(phaseOf("completed")).toBe("idle");
  });

  it("merges segments in order without duplicates", () => {
    const a = mergeSegment([], seg(1, "b", 1000));
    const b = mergeSegment(a, seg(0, "a", 0));
    expect(b.map((s) => s.text)).toEqual(["a", "b"]);
    expect(mergeSegment(b, seg(1, "b again", 1000))).toBe(b);
  });

  it("AI text combines transcript and typed notes; results append below", () => {
    expect(noteAiText("we met", "- ship")).toBe("Transcript:\nwe met\n\nTyped notes:\n- ship");
    expect(noteAiText("", "  ")).toBe("");
    expect(appendToNotes("- ship\n\n", "## Summary")).toBe("- ship\n\n## Summary\n");
    expect(appendToNotes("", "x")).toBe("x\n");
  });

  it("save labels", () => {
    expect(saveLabel("saved")).toBe("Saved");
    expect(saveLabel("error")).toMatch(/Couldn't save/);
  });
});

describe("NotesPage (S9)", () => {
  it("lists notes linking to the editor", async () => {
    const { router } = renderAt("/notes");
    expect(await screen.findByText("Standup")).toBeInTheDocument();
    expect(screen.getByText("Empty note")).toBeInTheDocument();
    await userEvent.click(screen.getByText("Ideas"));
    expect(router.state.location.pathname).toBe("/notes/n2");
  });

  it("searches after typing", async () => {
    renderAt("/notes");
    await screen.findByText("Standup");
    await userEvent.type(screen.getByRole("searchbox", { name: "Search notes" }), "budget");
    expect(await screen.findByText("No matches")).toBeInTheDocument();
    expect(cmd.listNotes).toHaveBeenLastCalledWith("budget", { limit: 100 });
  });

  it("empty state offers New note", async () => {
    cmd.listNotes.mockResolvedValue([]);
    const { router } = renderAt("/notes");
    expect(await screen.findByText("No notes yet")).toBeInTheDocument();
    await userEvent.click(screen.getAllByRole("button", { name: "New note" })[1] as HTMLElement);
    await waitFor(() => expect(router.state.location.pathname).toBe("/notes/n-new"));
  });

  it("error state with retry", async () => {
    cmd.listNotes.mockRejectedValueOnce(new Error("Database is busy"));
    renderAt("/notes");
    expect(await screen.findByText("Couldn't load notes")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByText("Standup")).toBeInTheDocument();
  });
});

describe("NoteEditorPage (S10)", () => {
  it("loads title and body", async () => {
    renderAt("/notes/n1");
    expect(await screen.findByLabelText("Title")).toHaveValue("Standup");
    expect(screen.getByLabelText("Your notes")).toHaveValue("- ship T-072");
    expect(screen.getByTestId("save-status")).toHaveTextContent("Saved");
  });

  it("autosaves 1 s after the last change", async () => {
    renderAt("/notes/n1");
    const body = await screen.findByLabelText("Your notes");
    vi.useFakeTimers();
    fireEvent.change(body, { target: { value: "- ship T-072\n- review" } });
    expect(screen.getByTestId("save-status")).toHaveTextContent("Unsaved changes");
    act(() => vi.advanceTimersByTime(900));
    fireEvent.change(screen.getByLabelText("Title"), { target: { value: "Daily standup" } });
    act(() => vi.advanceTimersByTime(900));
    expect(cmd.updateNote).not.toHaveBeenCalled();
    await act(async () => {
      vi.advanceTimersByTime(200);
    });
    expect(cmd.updateNote).toHaveBeenCalledTimes(1);
    expect(cmd.updateNote).toHaveBeenCalledWith("n1", "Daily standup", "- ship T-072\n- review");
    vi.useRealTimers();
    await waitFor(() => expect(screen.getByTestId("save-status")).toHaveTextContent("Saved"));
  });

  it("does not save a title over 200 characters", async () => {
    renderAt("/notes/n1");
    const title = await screen.findByLabelText("Title");
    vi.useFakeTimers();
    fireEvent.change(title, { target: { value: "x".repeat(201) } });
    expect(screen.getByRole("alert")).toHaveTextContent("under 200 characters");
    act(() => vi.advanceTimersByTime(2000));
    expect(cmd.updateNote).not.toHaveBeenCalled();
  });

  it("shows a save error and keeps the text", async () => {
    cmd.updateNote.mockRejectedValue(new Error("disk full"));
    renderAt("/notes/n1");
    const body = await screen.findByLabelText("Your notes");
    fireEvent.change(body, { target: { value: "new text" } });
    await waitFor(
      () => expect(screen.getByTestId("save-status")).toHaveTextContent("Couldn't save"),
      {
        timeout: 3000,
      },
    );
    expect(body).toHaveValue("new text");
  });

  it("saves pending changes when leaving the page", async () => {
    const { unmount } = renderAt("/notes/n1");
    const body = await screen.findByLabelText("Your notes");
    fireEvent.change(body, { target: { value: "left quickly" } });
    unmount();
    expect(cmd.updateNote).toHaveBeenCalledWith("n1", "Standup", "left quickly");
  });

  it("records into this note: live segments, elapsed, pause/resume/stop", async () => {
    renderAt("/notes/n1");
    await userEvent.click(await screen.findByRole("button", { name: "Record" }));
    expect(cmd.startCapture).toHaveBeenCalledWith("note", "n1");
    expect(await screen.findByRole("button", { name: "Pause" })).toBeInTheDocument();
    expect(screen.getAllByText("Local").length).toBeGreaterThanOrEqual(2);

    emitState({ sessionId: "rec-1", mode: "note", status: "capturing", elapsedMs: 65_000 });
    expect(screen.getByTestId("elapsed")).toHaveTextContent("1:05");
    emitFinal({ sessionId: "rec-1", segment: seg(1, "second part", 4000) });
    emitFinal({ sessionId: "rec-1", segment: seg(0, "first part", 0) });
    emitFinal({ sessionId: "other-session", segment: seg(2, "not mine", 9000) });
    const items = screen.getAllByRole("listitem");
    expect(items.map((i) => i.textContent)).toEqual(["0:00.0first part", "0:04.0second part"]);

    await userEvent.click(screen.getByRole("button", { name: "Pause" }));
    expect(cmd.pauseCapture).toHaveBeenCalled();
    emitState({ sessionId: "rec-1", mode: "note", status: "paused", elapsedMs: 70_000 });
    expect(screen.getByTestId("elapsed")).toHaveTextContent("Paused · 1:10");
    await userEvent.click(screen.getByRole("button", { name: "Resume" }));
    expect(cmd.resumeCapture).toHaveBeenCalled();
    emitState({ sessionId: "rec-1", mode: "note", status: "capturing", elapsedMs: 70_000 });
    await userEvent.click(screen.getByRole("button", { name: "Stop" }));
    expect(cmd.stopCapture).toHaveBeenCalled();

    emitState({ sessionId: "rec-1", mode: "note", status: "processing" });
    expect(screen.getByRole("button", { name: "Finishing…" })).toBeInTheDocument();
    cmd.getNote.mockResolvedValue({ ...NOTE, sessionId: "rec-1", transcriptId: "t-rec-1" });
    emitState({ sessionId: "rec-1", mode: "note", status: "completed" });
    await waitFor(() => expect(cmd.getNote).toHaveBeenCalledTimes(2));
    expect(await screen.findByRole("button", { name: "Record again" })).toBeInTheDocument();
    // The live text stays until the page is reopened.
    expect(screen.getByText("first part")).toBeInTheDocument();
  });

  it("shows the title and text a recording gave an untitled, empty note", async () => {
    cmd.getNote.mockResolvedValue({ ...NOTE, title: "Untitled note", bodyMarkdown: "" });
    renderAt("/notes/n1");
    expect(await screen.findByLabelText("Title")).toHaveValue("Untitled note");
    await userEvent.click(screen.getByRole("button", { name: "Record" }));
    emitState({ sessionId: "rec-1", mode: "note", status: "capturing", elapsedMs: 1_000 });
    // The backend filled the blank note when the recording was saved.
    cmd.getNote.mockResolvedValue({
      ...NOTE,
      title: "Note 2026-12-04",
      bodyMarkdown: "Ship the build on Friday.",
      sessionId: "rec-1",
      transcriptId: "t-rec-1",
    });
    emitState({ sessionId: "rec-1", mode: "note", status: "completed" });
    await waitFor(() => expect(screen.getByLabelText("Title")).toHaveValue("Note 2026-12-04"));
    expect(screen.getByLabelText("Your notes")).toHaveValue("Ship the build on Friday.");
    // Showing it is not an edit: nothing is written back.
    expect(cmd.updateNote).not.toHaveBeenCalled();
  });

  it("shows a recording error (e.g. no model)", async () => {
    cmd.startCapture.mockRejectedValue(new Error("No speech model is installed."));
    renderAt("/notes/n1");
    await userEvent.click(await screen.findByRole("button", { name: "Record" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("No speech model is installed.");
    expect(screen.getByRole("button", { name: "Record" })).toBeInTheDocument();
  });

  it("shows the saved transcript of the last recording and copies a line", async () => {
    cmd.getNote.mockResolvedValue({ ...NOTE, transcriptId: "t9" });
    cmd.getTranscript.mockResolvedValue({
      id: "t9",
      sessionId: "s9",
      rawText: "",
      normalizedText: "",
      segments: [seg(0, "saved line", 1200)],
      providerId: "whisper-local",
      processingLocation: "local",
      createdAt: "",
    });
    renderAt("/notes/n1");
    expect(await screen.findByText("saved line")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Copy line at 0:01.2" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith("saved line"));
  });

  it("AI results can be inserted into the typed notes (then autosaved)", async () => {
    renderAt("/notes/n1");
    const summarize = await screen.findByRole("button", { name: "Summarize" });
    await waitFor(() => expect(summarize).toBeEnabled());
    await userEvent.click(summarize);
    await waitFor(() => expect(cmd.runTextAction).toHaveBeenCalled());
    expect(cmd.runTextAction).toHaveBeenCalledWith(
      expect.objectContaining({
        sourceType: "note",
        sourceId: "n1",
        text: "Typed notes:\n- ship T-072",
      }),
    );
    act(() => handlers.get("ai_completed")?.({ requestId: "ai-1", text: "## Summary\n- Shipped" }));
    await userEvent.click(screen.getByRole("button", { name: "Insert into note" }));
    expect(screen.getByLabelText("Your notes")).toHaveValue(
      "- ship T-072\n\n## Summary\n- Shipped\n",
    );
  });

  it("delete asks, deletes and returns to the list", async () => {
    const { router } = renderAt("/notes/n1");
    await screen.findByLabelText("Title");
    await userEvent.click(screen.getByRole("button", { name: "Delete" }));
    const dialog = screen.getByRole("dialog", { name: "Delete this note?" });
    await userEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/notes"));
    expect(cmd.deleteNote).toHaveBeenCalledWith("n1");
  });

  it("error state with retry", async () => {
    cmd.getNote.mockRejectedValueOnce(new Error("Note not found"));
    renderAt("/notes/n1");
    expect(await screen.findByText("Couldn't open this note")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByLabelText("Title")).toBeInTheDocument();
  });
});
