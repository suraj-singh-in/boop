/** Human-readable size in SI units (1000-based), e.g. 547 MB. */
export function formatBytes(bytes: number): string {
  // Handle invalid or negative values
  if (!Number.isFinite(bytes) || bytes < 0) {
    return "—";
  }

  const units = ["B", "kB", "MB", "GB", "TB"];

  // Bytes below 1000 are shown as whole bytes
  if (bytes < 1000) {
    return `${bytes} B`;
  }

  // Scale the value to the largest unit where it is < 1000
  let value = bytes;
  let unitIndex = 0;
  while (value >= 1000 && unitIndex < units.length - 1) {
    value /= 1000;
    unitIndex++;
  }

  // Decide how many decimals to show
  const decimals = value >= 100 ? 0 : 1;
  let rounded: number;
  if (decimals === 0) {
    rounded = Math.round(value);
  } else {
    rounded = Math.round(value * 10) / 10;
  }

  // If rounding pushes the value to 1000, move to the next unit
  if (rounded >= 1000 && unitIndex < units.length - 1) {
    unitIndex++;
    rounded /= 1000;
  }

  return `${rounded} ${units[unitIndex]}`;
}

/**
 * Sizes in binary units labelled GB, matching what Windows shows
 * (a 16 GiB laptop reads "16 GB", not "17.2 GB").
 */
export function formatWindowsSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "—";
  const gib = bytes / 1024 ** 3;
  if (gib >= 1) return `${gib >= 10 ? Math.round(gib) : Math.round(gib * 10) / 10} GB`;
  return `${Math.round(bytes / 1024 ** 2)} MB`;
}
