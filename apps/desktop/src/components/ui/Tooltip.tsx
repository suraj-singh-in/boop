import { cloneElement, useCallback, useEffect, useId, useRef, useState } from "react";
import type { ReactElement } from "react";
import { markTooltipHidden, tooltipIsWarm } from "./tooltipWarmth";

export interface TooltipProps {
  content: string;
  /** Single focusable element that triggers the tooltip. */
  children: ReactElement<{ "aria-describedby"?: string }>;
  /** Delay before showing, in ms. */
  delayMs?: number;
}

/** Tooltip shown on hover and keyboard focus; Escape closes it. */
export function Tooltip({ content, children, delayMs = 300 }: TooltipProps) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const [instant, setInstant] = useState(false);
  const timer = useRef<number | undefined>(undefined);

  const clear = useCallback(() => {
    if (timer.current !== undefined) window.clearTimeout(timer.current);
    timer.current = undefined;
  }, []);
  const show = useCallback(() => {
    clear();
    const warm = tooltipIsWarm();
    setInstant(warm);
    if (delayMs <= 0 || warm) setOpen(true);
    else timer.current = window.setTimeout(() => setOpen(true), delayMs);
  }, [delayMs, clear]);
  const hide = useCallback(() => {
    clear();
    setOpen((was) => {
      if (was) markTooltipHidden();
      return false;
    });
  }, [clear]);

  useEffect(() => clear, [clear]);
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") hide();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [open, hide]);

  return (
    <span
      className="relative inline-flex"
      onMouseEnter={show}
      onMouseLeave={hide}
      onFocus={show}
      onBlur={hide}
    >
      {cloneElement(children, open ? { "aria-describedby": id } : {})}
      {open && (
        <span
          role="tooltip"
          id={id}
          data-instant={instant || undefined}
          className="tooltip-pop pointer-events-none absolute bottom-full left-1/2 z-50 mb-2 -translate-x-1/2 rounded-sm bg-strong px-2 py-1 text-xs whitespace-nowrap text-on-strong shadow-overlay"
        >
          {content}
        </span>
      )}
    </span>
  );
}
