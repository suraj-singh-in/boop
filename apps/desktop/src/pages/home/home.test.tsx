import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, RouterProvider } from "react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import type { HistoryEntry, Note, SpeechProviderInfo } from "@/lib/ipc/commands";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";
import type { UsageStats } from "@/lib/ipc/generated/UsageStats";
import {
  clockTime,
  groupByDay,
  formatCount,
  formatSaved,
  greeting,
  homeTiles,
  startOfWeek,
  timeSavedMs,
} from "./homeStats";
import { HomePage } from "./HomePage";

const cmd = vi.hoisted(() => ({
  getUsageStats: vi.fn<(since: string) => Promise<UsageStats>>(),
  searchHistory: vi.fn<() => Promise<HistoryEntry[]>>(),
  listSpeechProviders: vi.fn<() => Promise<SpeechProviderInfo[]>>(),
  createNote: vi.fn<() => Promise<Note>>(),
  getSettings: vi.fn<() => Promise<AppSettings>>(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);

let emitCompleted: (() => void) | null = null;
vi.mock("@/lib/ipc/events", () => ({
  onEvent: (_n: string, h: () => void) => {
    emitCompleted = h;
    return Promise.resolve(() => undefined);
  },
}));

const STATS: UsageStats = { wordsDictated: 1234, dictationMs: 300_000, dictations: 20, notes: 3 };

const LOCAL: SpeechProviderInfo = {
  id: "whisper-local",
  kind: "whisper_local",
  displayName: "Whisper (this computer)",
  preset: null,
  baseUrl: null,
  model: null,
  location: "local",
  hasKey: false,
  keyMask: null,
  isActive: true,
  disclosureAccepted: true,
};

function entry(n: number, extra: Partial<HistoryEntry> = {}): HistoryEntry {
  return {
    transcriptId: `t${n}`,
    sessionId: `s${n}`,
    mode: "dictation",
    startedAt: new Date(Date.now() - n * 60_000 * 10).toISOString(),
    durationMs: 3000,
    processingLocation: "local",
    snippet: `Dictation number ${n}`,
    ...extra,
  };
}

function renderHome() {
  const router = createMemoryRouter(
    [
      { path: "/", element: <HomePage /> },
      { path: "*", element: <p>elsewhere</p> },
    ],
    { initialEntries: ["/"] },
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
  cmd.getUsageStats.mockResolvedValue(STATS);
  cmd.searchHistory.mockResolvedValue([entry(1), entry(2, { processingLocation: "cloud" })]);
  cmd.listSpeechProviders.mockResolvedValue([LOCAL]);
  cmd.getSettings.mockResolvedValue({
    hotkeys: { dictate: "CapsLock", command: "Ctrl+Alt+Space", mode: "hold" },
  } as unknown as AppSettings);
  cmd.createNote.mockResolvedValue({
    id: "n9",
    sessionId: null,
    title: "Untitled note",
    bodyMarkdown: "",
    transcriptId: null,
    createdAt: "",
    updatedAt: "",
  });
});

describe("homeStats", () => {
  it("week starts on Monday 00:00 local time", () => {
    // Thursday 4 Dec 2026, 15:30 → Monday 30 Nov 2026.
    const s = startOfWeek(new Date(2026, 11, 4, 15, 30));
    expect([s.getFullYear(), s.getMonth(), s.getDate(), s.getHours()]).toEqual([2026, 10, 30, 0]);
    // Sunday belongs to the week that started six days earlier.
    expect(startOfWeek(new Date(2026, 11, 6, 23)).getDate()).toBe(30);
    // Monday is its own start.
    expect(startOfWeek(new Date(2026, 11, 7, 0, 1)).getDate()).toBe(7);
  });

  it("time saved = words at 40 wpm minus speaking time, never negative", () => {
    expect(timeSavedMs(400, 60_000)).toBe(540_000); // 10 min typing − 1 min speaking
    expect(timeSavedMs(10, 600_000)).toBe(0);
    expect(timeSavedMs(0, 0)).toBe(0);
  });

  it("formats saved time and counts", () => {
    expect(formatSaved(59_000)).toBe("0 min");
    expect(formatSaved(12 * 60_000)).toBe("12 min");
    expect(formatSaved(60 * 60_000)).toBe("1 h");
    expect(formatSaved(65 * 60_000)).toBe("1 h 5 min");
    expect(formatCount(1234567)).toBe("1,234,567");
    expect(formatCount(12)).toBe("12");
  });

  it("greets by time of day", () => {
    expect(greeting(new Date(2026, 0, 1, 8))).toBe("Good morning");
    expect(greeting(new Date(2026, 0, 1, 13))).toBe("Good afternoon");
    expect(greeting(new Date(2026, 0, 1, 21))).toBe("Good evening");
    expect(greeting(new Date(2026, 0, 1, 2))).toBe("Good evening");
  });

  it("clock time is 12-hour with AM/PM", () => {
    expect(clockTime(new Date(2026, 0, 1, 0, 5).toISOString())).toBe("12:05 AM");
    expect(clockTime(new Date(2026, 0, 1, 16, 42).toISOString())).toBe("4:42 PM");
    expect(clockTime("nope")).toBe("");
  });

  it("groups rows under Today, Yesterday and Earlier", () => {
    const now = new Date(2026, 11, 4, 18, 0);
    const at = (d: number, h: number) => ({ startedAt: new Date(2026, 11, d, h).toISOString() });
    const groups = groupByDay([at(4, 9), at(4, 1), at(3, 23), at(1, 12), {}], now);
    expect(groups.map((g) => [g.label, g.items.length])).toEqual([
      ["Today", 2],
      ["Yesterday", 1],
      ["Earlier", 2],
    ]);
    expect(groupByDay([at(1, 1)], now).map((g) => g.label)).toEqual(["Earlier"]);
  });

  it("builds the three tiles", () => {
    // 1234 words / 40 wpm = 30.85 min, minus 5 min speaking = 25 min.
    expect(homeTiles(STATS)).toEqual({ words: "1,234", notes: "3", saved: "25 min" });
  });
});

describe("HomePage (S6)", () => {
  it("asks for totals since the start of this week and shows the tiles", async () => {
    renderHome();
    expect(await screen.findByText("1,234")).toBeInTheDocument();
    expect(screen.getByText("25 min")).toBeInTheDocument();
    expect(screen.getByText("(estimate vs typing at 40 wpm)")).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "This week" })).toHaveTextContent(
      "1,234 words this week",
    );
    const since = cmd.getUsageStats.mock.calls[0]?.[0] ?? "";
    expect(new Date(since).getTime()).toBe(startOfWeek(new Date()).getTime());
  });

  it("lists the 5 most recent items linking to their detail, with a cloud badge", async () => {
    const router = renderHome();
    expect(await screen.findByText("Dictation number 1")).toBeInTheDocument();
    expect(cmd.searchHistory).toHaveBeenCalledWith("", { limit: 5, offset: 0 });
    expect(screen.getByText("Cloud · online")).toBeInTheDocument();
    await userEvent.click(screen.getByText("Dictation number 2"));
    expect(router.state.location.pathname).toBe("/history/t2");
  });

  it("shows the command mode tip only when the hotkey is set", async () => {
    renderHome();
    expect(await screen.findByTestId("command-tip")).toHaveTextContent(
      "Command mode: select text, hold Ctrl + Alt + Space, and say what to do.",
    );
  });

  it("hides the command tip when command mode is off", async () => {
    cmd.getSettings.mockResolvedValue({
      hotkeys: { dictate: "CapsLock", command: null, mode: "hold" },
    } as unknown as AppSettings);
    renderHome();
    await screen.findByText("Dictation number 1");
    await waitFor(() => expect(cmd.getSettings).toHaveBeenCalled());
    expect(screen.queryByTestId("command-tip")).not.toBeInTheDocument();
  });

  it("empty history shows a hint", async () => {
    cmd.searchHistory.mockResolvedValue([]);
    renderHome();
    expect(await screen.findByText("Nothing dictated yet")).toBeInTheDocument();
  });

  it("history error with retry", async () => {
    cmd.searchHistory.mockRejectedValueOnce(new Error("Database is busy"));
    renderHome();
    expect(await screen.findByText("Couldn't load history")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByText("Dictation number 1")).toBeInTheDocument();
  });

  it("stats error is shown, tiles stay readable", async () => {
    cmd.getUsageStats.mockRejectedValue(new Error("Database is busy"));
    renderHome();
    expect(await screen.findByText(/Couldn't load this week's totals/)).toBeInTheDocument();
  });

  it("shows the active provider with a Local badge and Change", async () => {
    const router = renderHome();
    expect(await screen.findByText("Whisper (this computer)")).toBeInTheDocument();
    expect(screen.getByText("Local")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Change" }));
    expect(router.state.location.pathname).toBe("/settings/speech");
  });

  it("New note creates a note and opens it", async () => {
    const router = renderHome();
    await userEvent.click(screen.getByRole("button", { name: "New note" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/notes/n9"));
  });

  it("refreshes after a dictation completes", async () => {
    renderHome();
    await screen.findByText("Dictation number 1");
    expect(cmd.getUsageStats).toHaveBeenCalledTimes(1);
    act(() => emitCompleted?.());
    await waitFor(() => expect(cmd.getUsageStats).toHaveBeenCalledTimes(2));
    expect(cmd.searchHistory).toHaveBeenCalledTimes(2);
  });
});
