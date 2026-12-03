const SHORT_MONTHS = [
  "Jan",
  "Feb",
  "Mar",
  "Apr",
  "May",
  "Jun",
  "Jul",
  "Aug",
  "Sep",
  "Oct",
  "Nov",
  "Dec",
];

const WEEKDAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/** "Just now", "5 min ago", "Today at 14:05", "Yesterday at 09:30", weekday, or "3 Dec [2025]". Local time, locale-independent. */
export function formatRelativeDate(iso: string, now: Date): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) {
    return "";
  }

  const diffMs = now.getTime() - d.getTime();

  // Future dates
  if (diffMs < 0) {
    return formatAbsolute(d, now);
  }

  if (diffMs < 60_000) {
    return "Just now";
  }

  if (diffMs < 3_600_000) {
    const minutes = Math.floor(diffMs / 60_000);
    return `${minutes} min ago`;
  }

  const midnightNow = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const midnightThen = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const dayDiff = Math.round((midnightNow - midnightThen) / 86_400_000);

  if (dayDiff === 0) {
    return `Today at ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }

  if (dayDiff === 1) {
    return `Yesterday at ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }

  if (dayDiff > 0 && dayDiff < 7) {
    return weekdayName(d.getDay());
  }

  return formatAbsolute(d, now);
}

function formatAbsolute(d: Date, now: Date): string {
  const sameYear = d.getFullYear() === now.getFullYear();
  const day = d.getDate();
  const month = SHORT_MONTHS[d.getMonth()] ?? "";
  if (sameYear) {
    return `${day} ${month}`;
  }
  return `${day} ${month} ${d.getFullYear()}`;
}

function weekdayName(dayIndex: number): string {
  return WEEKDAYS[dayIndex] ?? "";
}

function pad(n: number): string {
  return n.toString().padStart(2, "0");
}
