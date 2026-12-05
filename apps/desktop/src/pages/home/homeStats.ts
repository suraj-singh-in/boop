import { translate, type Language } from "@/i18n";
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
export function formatSaved(ms: number, lang: Language = "en"): string {
  const totalMin = Math.floor(ms / 60_000);
  if (totalMin < 60) return translate(lang, "format.minutes", { m: totalMin });
  const h = Math.floor(totalMin / 60);
  const m = totalMin % 60;
  return m === 0
    ? translate(lang, "format.hours", { h })
    : translate(lang, "format.hoursMinutes", { h, m });
}

/** Thousands separators without depending on the OS locale. */
export function formatCount(n: number): string {
  return Math.round(n)
    .toString()
    .replace(/\B(?=(\d{3})+(?!\d))/g, ",");
}

/** Message key for the greeting at `now` (before 5 am still counts as evening). */
export function greetingKey(
  now: Date,
): "home.goodMorning" | "home.goodAfternoon" | "home.goodEvening" {
  const h = now.getHours();
  if (h < 5) return "home.goodEvening";
  if (h < 12) return "home.goodMorning";
  if (h < 18) return "home.goodAfternoon";
  return "home.goodEvening";
}

/** English greeting (kept for tests and non-React callers). */
export function greeting(now: Date): string {
  return translate("en", greetingKey(now));
}

export interface HomeTiles {
  words: string;
  notes: string;
  saved: string;
}

export function homeTiles(s: UsageStats, lang: Language = "en"): HomeTiles {
  return {
    words: formatCount(s.wordsDictated),
    notes: formatCount(s.notes),
    saved: formatSaved(timeSavedMs(s.wordsDictated, s.dictationMs), lang),
  };
}

export { clockTime } from "@/lib/format/date";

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
