/** Clock-style length: "12:34", or "1:02:05" from one hour. */
export function formatDuration(ms: number): string {
  if (ms < 0 || !Number.isFinite(ms)) {
    return "0:00";
  }

  const totalSeconds = Math.floor(ms / 1000);

  if (totalSeconds < 3600) {
    const minutes = Math.floor(totalSeconds / 60);
    const seconds = totalSeconds % 60;
    return `${minutes}:${seconds.toString().padStart(2, "0")}`;
  }

  const hours = Math.floor(totalSeconds / 3600);
  const remainder = totalSeconds % 3600;
  const minutes = Math.floor(remainder / 60);
  const seconds = remainder % 60;

  return `${hours}:${minutes.toString().padStart(2, "0")}:${seconds.toString().padStart(2, "0")}`;
}

/** Download time remaining, rounded up so it never shows less than is left. */
export function formatEta(seconds: number | null): string {
  if (seconds === null || !Number.isFinite(seconds) || seconds < 0) {
    return "Calculating…";
  }

  // Round up before choosing the unit so 59.5 s reads "1 min left", never "60 s left".
  const wholeSeconds = Math.max(1, Math.ceil(seconds));
  if (wholeSeconds < 60) {
    return `${wholeSeconds} s left`;
  }

  if (seconds < 3600) {
    const m = Math.ceil(seconds / 60);
    return m >= 60 ? "1 h left" : `${m} min left`;
  }

  const h = Math.floor(seconds / 3600);
  const remainder = seconds % 3600;
  const m = Math.ceil(remainder / 60);

  if (m === 60) {
    return `${h + 1} h left`;
  }

  if (m === 0) {
    return `${h} h left`;
  }

  return `${h} h ${m} min left`;
}
