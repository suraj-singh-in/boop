export type SortDirection = "asc" | "desc";

/** Stable sort by a column value: numbers numerically, strings with natural order. */
export function sortRows<T>(
  rows: T[],
  value: ((row: T) => string | number) | undefined,
  direction: SortDirection,
): T[] {
  if (!value) return rows;
  const sign = direction === "asc" ? 1 : -1;
  return [...rows].sort((a, b) => {
    const x = value(a);
    const y = value(b);
    if (typeof x === "number" && typeof y === "number") return (x - y) * sign;
    return String(x).localeCompare(String(y), undefined, { numeric: true }) * sign;
  });
}
