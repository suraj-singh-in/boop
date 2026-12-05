import { useMemo, useRef, useState, type ReactNode } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { ArrowDown, ArrowUp } from "lucide-react";
import { useT } from "@/i18n";
import { cx } from "./cx";
import { FOCUS_RING } from "./fieldStyles";
import { sortRows, type SortDirection } from "./sortRows";

export interface TableColumn<T> {
  id: string;
  header: string;
  cell: (row: T) => ReactNode;
  /** Present when the column can be sorted. */
  sortValue?: (row: T) => string | number;
  align?: "left" | "right";
  className?: string;
}

export interface TableProps<T> {
  columns: TableColumn<T>[];
  rows: T[];
  rowKey: (row: T) => string;
  /** Read by screen readers only. */
  caption: string;
  emptyMessage?: ReactNode;
  initialSort?: { columnId: string; direction: SortDirection };
  onRowClick?: (row: T) => void;
  /** Height of the scroll area when virtualised, in px. */
  maxHeight?: number;
}

/** Above this many rows only the visible rows are rendered. */
const VIRTUALIZE_AFTER = 50;
const ROW_HEIGHT = 40;

/** Sortable data table; virtualises rows when there are more than 50. */
export function Table<T>({
  columns,
  rows,
  rowKey,
  caption,
  emptyMessage,
  initialSort,
  onRowClick,
  maxHeight = 480,
}: TableProps<T>) {
  const t = useT();
  const [sort, setSort] = useState(initialSort ?? null);
  const sorted = useMemo(() => {
    const col = columns.find((c) => c.id === sort?.columnId);
    return sortRows(rows, col?.sortValue, sort?.direction ?? "asc");
  }, [rows, columns, sort]);

  const virtual = sorted.length > VIRTUALIZE_AFTER;
  const scrollRef = useRef<HTMLDivElement>(null);
  // eslint-disable-next-line react-hooks/incompatible-library -- useVirtualizer is fine here.
  const virtualizer = useVirtualizer({
    count: virtual ? sorted.length : 0,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 8,
    // Gives a first window of rows before layout is measured (also jsdom).
    initialRect: { width: 800, height: maxHeight },
  });

  const toggle = (id: string) =>
    setSort((s) =>
      s?.columnId === id
        ? { columnId: id, direction: s.direction === "asc" ? "desc" : "asc" }
        : { columnId: id, direction: "asc" },
    );

  const items = virtual ? virtualizer.getVirtualItems() : null;
  const visible = items
    ? items.flatMap((i) => {
        const row = sorted[i.index];
        return row === undefined ? [] : [{ row, index: i.index }];
      })
    : sorted.map((row, index) => ({ row, index }));
  const padTop = items?.[0]?.start ?? 0;
  const padBottom = items ? virtualizer.getTotalSize() - (items[items.length - 1]?.end ?? 0) : 0;

  return (
    <div
      ref={scrollRef}
      data-testid="table-scroll"
      className="overflow-auto rounded-card border border-border"
      style={virtual ? { maxHeight } : undefined}
    >
      <table className="w-full border-collapse text-sm" aria-rowcount={sorted.length + 1}>
        <caption className="sr-only">{caption}</caption>
        <thead className="sticky top-0 bg-surface-muted">
          <tr>
            {columns.map((c) => {
              const active = sort?.columnId === c.id ? sort : null;
              const ariaSort = active
                ? active.direction === "asc"
                  ? "ascending"
                  : "descending"
                : "none";
              return (
                <th
                  key={c.id}
                  scope="col"
                  aria-sort={c.sortValue ? ariaSort : undefined}
                  className={cx(
                    "px-3 py-2 font-medium text-text-muted",
                    c.align === "right" ? "text-right" : "text-left",
                  )}
                >
                  {c.sortValue ? (
                    <button
                      type="button"
                      onClick={() => toggle(c.id)}
                      className={cx("inline-flex items-center gap-1 rounded-sm", FOCUS_RING)}
                    >
                      {c.header}
                      {active &&
                        (active.direction === "asc" ? (
                          <ArrowUp aria-hidden="true" className="h-3 w-3" />
                        ) : (
                          <ArrowDown aria-hidden="true" className="h-3 w-3" />
                        ))}
                    </button>
                  ) : (
                    c.header
                  )}
                </th>
              );
            })}
          </tr>
        </thead>
        <tbody>
          {sorted.length === 0 && (
            <tr>
              <td colSpan={columns.length} className="px-3 py-6 text-center text-text-muted">
                {emptyMessage ?? t("components.tableEmpty")}
              </td>
            </tr>
          )}
          {padTop > 0 && (
            <tr aria-hidden="true" style={{ height: padTop }}>
              <td colSpan={columns.length} />
            </tr>
          )}
          {visible.map(({ row, index }) => (
            <tr
              key={rowKey(row)}
              aria-rowindex={index + 2}
              onClick={onRowClick ? () => onRowClick(row) : undefined}
              className={cx(
                "border-t border-border",
                onRowClick && "cursor-pointer hover:bg-selected",
              )}
              style={virtual ? { height: ROW_HEIGHT } : undefined}
            >
              {columns.map((c) => (
                <td
                  key={c.id}
                  className={cx(
                    "px-3 py-2 text-text",
                    c.align === "right" && "text-right",
                    c.className,
                  )}
                >
                  {c.cell(row)}
                </td>
              ))}
            </tr>
          ))}
          {padBottom > 0 && (
            <tr aria-hidden="true" style={{ height: padBottom }}>
              <td colSpan={columns.length} />
            </tr>
          )}
        </tbody>
      </table>
    </div>
  );
}
