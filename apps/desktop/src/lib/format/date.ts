import { translate, type DottedKey, type Language } from "@/i18n";

const MONTH_KEYS = [
  "jan",
  "feb",
  "mar",
  "apr",
  "may",
  "jun",
  "jul",
  "aug",
  "sep",
  "oct",
  "nov",
  "dec",
] as const;

const WEEKDAY_KEYS = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"] as const;

type Tr = (key: DottedKey, vars?: Record<string, string | number>) => string;

/**
 * "Just now", "5 min ago", "Today at 2:05 PM", "Yesterday at 9:30 AM", weekday, or "3 Dec [2025]".
 * Local time. With `withTime`, the weekday and date forms also get the time ("Monday, 2:05 PM").
 */
export function formatRelativeDate(
  iso: string,
  now: Date,
  lang: Language = "en",
  withTime = false,
): string {
  const t: Tr = (key, vars) => translate(lang, key, vars);
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) {
    return "";
  }

  const diffMs = now.getTime() - d.getTime();

  // Future dates
  const at = (s: string) => (withTime ? `${s}, ${clock(d)}` : s);
  if (diffMs < 0) {
    return at(formatAbsolute(d, now, t));
  }

  if (diffMs < 60_000) {
    return t("format.justNow");
  }

  if (diffMs < 3_600_000) {
    const minutes = Math.floor(diffMs / 60_000);
    return t("format.minAgo", { minutes });
  }

  const midnightNow = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const midnightThen = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const dayDiff = Math.round((midnightNow - midnightThen) / 86_400_000);

  if (dayDiff === 0) {
    return t("format.todayAt", { time: clock(d) });
  }

  if (dayDiff === 1) {
    return t("format.yesterdayAt", { time: clock(d) });
  }

  if (dayDiff > 0 && dayDiff < 7) {
    return at(t(`format.weekday.${WEEKDAY_KEYS[d.getDay()] ?? "sun"}`));
  }

  return at(formatAbsolute(d, now, t));
}

function formatAbsolute(d: Date, now: Date, t: Tr): string {
  const sameYear = d.getFullYear() === now.getFullYear();
  const day = d.getDate();
  const month = t(`format.month.${MONTH_KEYS[d.getMonth()] ?? "jan"}`);
  if (sameYear) {
    return `${day} ${month}`;
  }
  return `${day} ${month} ${d.getFullYear()}`;
}

function clock(d: Date): string {
  const h = d.getHours();
  const m = d.getMinutes().toString().padStart(2, "0");
  return `${h % 12 === 0 ? 12 : h % 12}:${m} ${h < 12 ? "AM" : "PM"}`;
}

/** "5 Dec 2026, 9:05 AM" — full local date and time. "" for a bad date. */
export function formatDateTime(iso: string, lang: Language = "en"): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) {
    return "";
  }
  const month = translate(lang, `format.month.${MONTH_KEYS[d.getMonth()] ?? "jan"}`);
  return `${d.getDate()} ${month} ${d.getFullYear()}, ${clock(d)}`;
}

/** "9:05 AM" — the one clock format used across the app. "" for a bad date. */
export function clockTime(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? "" : clock(d);
}
