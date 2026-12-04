import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import type { HistoryEntry, PageArg } from "@/lib/ipc/commands";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";
import type { TranscriptDocument } from "@/lib/ipc/generated/TranscriptDocument";
import {
  dateFloor,
  displayText,
  filterEntries,
  highlightParts,
  NO_FILTERS,
  shortDuration,
  rowSnippet,
} from "./historyView";
import { HistoryPage } from "./HistoryPage";

const cmd = vi.hoisted(() => ({
  searchHistory: vi.fn<(q: string, p?: PageArg) => Promise<HistoryEntry[]>>(),
  getSettings: vi.fn<() => Promise<AppSettings>>(),
  getTranscript: vi.fn<(id: string) => Promise<TranscriptDocument>>(),
  deleteTranscript: vi.fn<(id: string) => Promise<void>>(),
  deleteAllHistory: vi.fn<() => Promise<number>>(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);

const NOW = new Date();
const ago = (ms: number) => new Date(NOW.getTime() - ms).toISOString();
const DAY = 86_400_000;

const E1: HistoryEntry = {
  transcriptId: "t1",
  sessionId: "s1",
  mode: "dictation",
  startedAt: ago(60_000),
  durationMs: 4200,
  processingLocation: "local",
  snippet: "Send the report to Priya",
};
const E2: HistoryEntry = {
  transcriptId: "t2",
  sessionId: "s2",
  mode: "note",
  startedAt: ago(3 * DAY),
  durationMs: 125_000,
  processingLocation: "cloud",
  snippet: "Weekly planning meeting notes",
};
const E3: HistoryEntry = {
  transcriptId: "t3",
  sessionId: "s3",
  mode: "dictation",
  startedAt: ago(20 * DAY),
  durationMs: 2000,
  processingLocation: "local",
  snippet: "Old dictation",
};

const DOC = {
  id: "t1",
  sessionId: "s1",
  rawText: "send the report to priya",
  normalizedText: "Send the report to Priya.",
  editedText: "Send the final report to Priya.",
  segments: [],
  providerId: "whisper-local",
  processingLocation: "local",
  createdAt: "",
} as TranscriptDocument;

function renderPage() {
  const router = createMemoryRouter(
    [
      { path: "/history", element: <HistoryPage /> },
      { path: "*", element: <p>elsewhere</p> },
    ],
    { initialEntries: ["/history"] },
  );
  render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
  return router;
}

const writeText = vi.fn<(t: string) => Promise<void>>();

beforeEach(() => {
  vi.clearAllMocks();
  cmd.searchHistory.mockImplementation((q) =>
    Promise.resolve(
      q === ""
        ? [E1, E2, E3]
        : q === "report"
          ? [{ ...E1, snippet: "Send the [report] to Priya" }]
          : [],
    ),
  );
  cmd.getSettings.mockResolvedValue({
    hotkeys: { dictate: "CapsLock", mode: "hold" },
  } as AppSettings);
  cmd.getTranscript.mockResolvedValue(DOC);
  cmd.deleteTranscript.mockResolvedValue();
  cmd.deleteAllHistory.mockResolvedValue(3);
  writeText.mockResolvedValue();
  Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
});

afterEach(() => vi.useRealTimers());

const textRows = () =>
  screen
    .getAllByRole("row")
    .slice(1)
    .map((r) => within(r).getAllByRole("cell")[0]?.textContent);

describe("historyView", () => {
  it("filters by mode, location and date; missing fields never match a set filter", () => {
    const all = [E1, E2, E3, { transcriptId: "x", snippet: "hit without session" }];
    expect(filterEntries(all, NO_FILTERS, NOW)).toHaveLength(4);
    expect(filterEntries(all, { ...NO_FILTERS, mode: "note" }, NOW)).toEqual([E2]);
    expect(filterEntries(all, { ...NO_FILTERS, where: "local" }, NOW)).toEqual([E1, E3]);
    expect(filterEntries(all, { ...NO_FILTERS, date: "7d" }, NOW)).toEqual([E1, E2]);
    expect(filterEntries(all, { ...NO_FILTERS, date: "30d", where: "cloud" }, NOW)).toEqual([E2]);
  });

  it("today starts at local midnight", () => {
    const now = new Date(2026, 11, 4, 15, 0);
    expect(dateFloor("today", now)).toBe(new Date(2026, 11, 4).getTime());
    expect(dateFloor("any", now)).toBeNull();
  });

  it("splits FTS snippets into highlighted parts", () => {
    expect(highlightParts("send the [report] to [Priya]")).toEqual([
      { text: "send the ", match: false },
      { text: "report", match: true },
      { text: " to ", match: false },
      { text: "Priya", match: true },
    ]);
    expect(highlightParts("plain")).toEqual([{ text: "plain", match: false }]);
  });

  it("display text prefers the edit, then polished, then normalised", () => {
    expect(displayText(DOC)).toBe("Send the final report to Priya.");
    expect(displayText({ ...DOC, editedText: " ", polishedText: "Polished." })).toBe("Polished.");
    expect(displayText({ ...DOC, editedText: undefined })).toBe("Send the report to Priya.");
  });

  it("formats durations", () => {
    expect(shortDuration(4200)).toBe("0:04");
    expect(shortDuration(125_000)).toBe("2:05");
    expect(shortDuration(undefined)).toBe("");
  });
});

describe("HistoryPage (S7)", () => {
  it("lists history newest first with duration and badges", async () => {
    renderPage();
    expect(await screen.findByText("Send the report to Priya")).toBeInTheDocument();
    expect(cmd.searchHistory).toHaveBeenCalledWith("", { limit: 200, offset: 0 });
    expect(textRows()).toEqual([
      "Send the report to Priya",
      "Weekly planning meeting notes",
      "Old dictation",
    ]);
    expect(screen.getByText("0:04")).toBeInTheDocument();
    expect(screen.getByText("Note")).toBeInTheDocument();
    expect(screen.getByText("Cloud · online")).toBeInTheDocument();
  });

  it("debounces search by 200 ms and highlights matches", async () => {
    renderPage();
    await screen.findByText("Old dictation");
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    await user.type(screen.getByRole("searchbox", { name: "Search" }), "report");
    expect(cmd.searchHistory).not.toHaveBeenCalledWith("report", expect.anything());
    act(() => vi.advanceTimersByTime(200));
    await waitFor(() =>
      expect(cmd.searchHistory).toHaveBeenCalledWith("report", { limit: 200, offset: 0 }),
    );
    expect(cmd.searchHistory).not.toHaveBeenCalledWith("rep", expect.anything());
    const mark = await screen.findByText("report", { selector: "mark" });
    expect(mark).toBeInTheDocument();
  });

  it("no results for a search, and filters with a clear button", async () => {
    renderPage();
    await screen.findByText("Old dictation");
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Type" }), "note");
    expect(textRows()).toEqual(["Weekly planning meeting notes"]);
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Where" }), "local");
    expect(screen.getByText("No matches")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Clear filters" }));
    expect(textRows()).toHaveLength(3);
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Date" }), "7d");
    expect(textRows()).toEqual(["Send the report to Priya", "Weekly planning meeting notes"]);
  });

  it("empty history names the configured hotkey", async () => {
    cmd.searchHistory.mockResolvedValue([]);
    renderPage();
    expect(await screen.findByText("Nothing here yet")).toBeInTheDocument();
    expect(await screen.findByText("Hold Caps Lock anywhere to dictate.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Delete all history…" })).not.toBeInTheDocument();
  });

  it("error state with retry", async () => {
    cmd.searchHistory.mockRejectedValueOnce(new Error("Database is busy"));
    renderPage();
    expect(await screen.findByText("Couldn't load history")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByText("Old dictation")).toBeInTheDocument();
  });

  it("row click and Open go to the detail page", async () => {
    const router = renderPage();
    await userEvent.click(await screen.findByText("Old dictation"));
    expect(router.state.location.pathname).toBe("/history/t3");
  });

  it("Copy copies the full display text without opening the row", async () => {
    const router = renderPage();
    await screen.findByText("Old dictation");
    await userEvent.click(
      screen.getAllByRole("button", { name: /^Copy dictation from / })[0] as HTMLElement,
    );
    await waitFor(() => expect(writeText).toHaveBeenCalledWith("Send the final report to Priya."));
    expect(cmd.getTranscript).toHaveBeenCalledWith("t1");
    expect(router.state.location.pathname).toBe("/history");
  });

  it("Delete asks first, then deletes and refreshes", async () => {
    renderPage();
    await screen.findByText("Old dictation");
    await userEvent.click(
      screen.getAllByRole("button", { name: /^Delete dictation from / })[2] as HTMLElement,
    );
    const dialog = screen.getByRole("dialog", { name: "Delete this dictation?" });
    expect(dialog).toHaveTextContent("Old dictation");
    await userEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(cmd.deleteTranscript).toHaveBeenCalledWith("t3"));
    await waitFor(() => expect(cmd.searchHistory).toHaveBeenCalledTimes(2));
  });

  it("Delete all needs the typed word", async () => {
    renderPage();
    await screen.findByText("Old dictation");
    await userEvent.click(screen.getByRole("button", { name: "Delete all history…" }));
    const dialog = screen.getByRole("dialog", { name: "Delete all history?" });
    const confirm = within(dialog).getByRole("button", { name: "Delete all" });
    expect(confirm).toBeDisabled();
    await userEvent.type(within(dialog).getByLabelText("Type DELETE to confirm"), "delete");
    expect(confirm).toBeDisabled();
    await userEvent.clear(within(dialog).getByLabelText("Type DELETE to confirm"));
    await userEvent.type(within(dialog).getByLabelText("Type DELETE to confirm"), "DELETE");
    await userEvent.click(confirm);
    await waitFor(() => expect(cmd.deleteAllHistory).toHaveBeenCalledTimes(1));
  });

  it("Load more fetches the next page of 200", async () => {
    const page1 = Array.from({ length: 200 }, (_, i) => ({ ...E1, transcriptId: `p${i}` }));
    cmd.searchHistory.mockImplementation((_q, p) =>
      Promise.resolve(p?.offset === 0 ? page1 : [{ ...E3, transcriptId: "last" }]),
    );
    renderPage();
    await userEvent.click(await screen.findByRole("button", { name: "Load more" }));
    await waitFor(() =>
      expect(cmd.searchHistory).toHaveBeenCalledWith("", { limit: 200, offset: 200 }),
    );
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "Load more" })).not.toBeInTheDocument(),
    );
  });
});

describe("rowSnippet", () => {
  it("drops search marks, squeezes spaces and shortens long text", () => {
    expect(rowSnippet("hello [world]  again")).toBe("hello world again");
    expect(rowSnippet("a".repeat(50))).toBe(`${"a".repeat(40)}…`);
  });
});
