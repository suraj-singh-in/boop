import type { UsageStats } from "@/lib/ipc/generated/UsageStats";

/** Typing speed used for the "time saved" estimate (UI_SPEC §7 S6). */
export const TYPING_WPM = 40;

/** Monday 00:00 local time of the week containing `now`. */
export function startOfWeek(now: Date): Date {
  const d = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const sinceMonday = (d.getDay() + 6) % 7;
  d.setDate(d.getDate() - sinceMonday);
  return d;
}

/** Estimated time saved: typing the words at 40 wpm minus the time spent speaking. Never negative. */
export function timeSavedMs(words: number, dictationMs: number): number {
  const typingMs = (words / TYPING_WPM) * 60_000;
  return Math.max(0, Math.round(typingMs - dictationMs));
}

/** "0 min", "12 min", "1 h 5 min". */
export function formatSaved(ms: number): string {
  const totalMin = Math.floor(ms / 60_000);
  if (totalMin < 60) return `${totalMin} min`;
  const h = Math.floor(totalMin / 60);
  const m = totalMin % 60;
  return m === 0 ? `${h} h` : `${h} h ${m} min`;
}

/** Thousands separators without depending on the OS locale. */
export function formatCount(n: number): string {
  return Math.round(n)
    .toString()
    .replace(/\B(?=(\d{3})+(?!\d))/g, ",");
}

export function greeting(now: Date): string {
  const h = now.getHours();
  if (h < 5) return "Good evening";
  if (h < 12) return "Good morning";
  if (h < 18) return "Good afternoon";
  return "Good evening";
}

export interface HomeTiles {
  words: string;
  notes: string;
  saved: string;
}

export function homeTiles(s: UsageStats): HomeTiles {
  return {
    words: formatCount(s.wordsDictated),
    notes: formatCount(s.notes),
    saved: formatSaved(timeSavedMs(s.wordsDictated, s.dictationMs)),
  };
}

/** "4:42 PM" — local clock time, locale-independent (as in the Figma Home list). */
export function clockTime(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const h = d.getHours();
  const m = String(d.getMinutes()).padStart(2, "0");
  return `${h % 12 === 0 ? 12 : h % 12}:${m} ${h < 12 ? "AM" : "PM"}`;
}

export interface DayGroup<T> {
  label: "Today" | "Yesterday" | "Earlier";
  items: T[];
}

/** Groups newest-first rows under Today / Yesterday / Earlier (local days); empty groups are dropped. */
export function groupByDay<T extends { startedAt?: string }>(rows: T[], now: Date): DayGroup<T>[] {
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const yesterday = today - 86_400_000;
  const groups: DayGroup<T>[] = [
    { label: "Today", items: [] },
    { label: "Yesterday", items: [] },
    { label: "Earlier", items: [] },
  ];
  for (const r of rows) {
    const t = r.startedAt ? Date.parse(r.startedAt) : NaN;
    const g = t >= today ? 0 : t >= yesterday ? 1 : 2;
    groups[g]?.items.push(r);
  }
  return groups.filter((g) => g.items.length > 0);
}
