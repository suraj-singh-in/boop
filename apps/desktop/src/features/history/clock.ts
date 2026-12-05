/** Seconds as m:ss (e.g. 65 → "1:05"). Non-finite or negative values read as 0:00. */
export function clock(seconds: number): string {
  const total = Number.isFinite(seconds) && seconds > 0 ? Math.floor(seconds) : 0;
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
}
