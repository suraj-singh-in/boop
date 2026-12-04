import type { HistoryEntry } from "@/lib/ipc/commands";
import type { TranscriptDocument } from "@/lib/ipc/generated/TranscriptDocument";

export type ModeFilter = "all" | "dictation" | "note";
export type WhereFilter = "all" | "local" | "cloud";
export type DateFilter = "any" | "today" | "7d" | "30d";

export interface HistoryFilters {
  mode: ModeFilter;
  where: WhereFilter;
  date: DateFilter;
}

export const NO_FILTERS: HistoryFilters = { mode: "all", where: "all", date: "any" };

const DAY_MS = 86_400_000;

/** Earliest start time allowed by the date filter (local midnight for "today"). */
export function dateFloor(date: DateFilter, now: Date): number | null {
  switch (date) {
    case "any":
      return null;
    case "today":
      return new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
    case "7d":
      return now.getTime() - 7 * DAY_MS;
    case "30d":
      return now.getTime() - 30 * DAY_MS;
  }
}

/** Client-side filters over loaded rows. A row missing a field never matches a set filter. */
export function filterEntries(
  entries: HistoryEntry[],
  f: HistoryFilters,
  now: Date,
): HistoryEntry[] {
  const floor = dateFloor(f.date, now);
  return entries.filter((e) => {
    if (f.mode !== "all" && e.mode !== f.mode) return false;
    if (f.where !== "all" && e.processingLocation !== f.where) return false;
    if (floor !== null) {
      const t = e.startedAt ? Date.parse(e.startedAt) : NaN;
      if (!(t >= floor)) return false;
    }
    return true;
  });
}

export function hasFilters(f: HistoryFilters): boolean {
  return f.mode !== "all" || f.where !== "all" || f.date !== "any";
}

export interface TextPart {
  text: string;
  match: boolean;
}

/** Splits a search snippet whose matches are wrapped in `[` `]` (FTS5 `snippet()`). */
export function highlightParts(snippet: string): TextPart[] {
  const parts: TextPart[] = [];
  const re = /\[([^\]]+)\]/g;
  let last = 0;
  for (let m = re.exec(snippet); m !== null; m = re.exec(snippet)) {
    if (m.index > last) parts.push({ text: snippet.slice(last, m.index), match: false });
    parts.push({ text: m[1] ?? "", match: true });
    last = m.index + m[0].length;
  }
  if (last < snippet.length) parts.push({ text: snippet.slice(last), match: false });
  return parts;
}

/** The text a user sees for a transcript: their edit, else the polished, else the normalised text. */
export function displayText(doc: TranscriptDocument): string {
  const pick = (t: string | undefined | null) => (t && t.trim() !== "" ? t : null);
  return pick(doc.editedText) ?? pick(doc.polishedText) ?? doc.normalizedText;
}

/** "0:42" style duration for the list, empty when unknown. */
export function shortDuration(ms: number | undefined): string {
  if (ms === undefined) return "";
  const s = Math.round(ms / 1000);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** Search waits this long after the last keystroke. */
export const SEARCH_DEBOUNCE_MS = 200;

/** First few words of a row, for button names that must tell rows apart. */
export function rowSnippet(snippet: string): string {
  const plain = highlightParts(snippet)
    .map((p) => p.text)
    .join("")
    .replace(/\s+/g, " ")
    .trim();
  return plain.length > 40 ? `${plain.slice(0, 40).trimEnd()}…` : plain;
}
