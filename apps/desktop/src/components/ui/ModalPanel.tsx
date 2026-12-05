import { useEffect, useId, useRef } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import { X } from "lucide-react";
import { useT } from "@/i18n";
import { cx } from "./cx";

export interface ModalPanelProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: string;
  footer?: ReactNode;
  children?: ReactNode;
  /** Layout: centred dialog or right-hand drawer. */
  placement: "center" | "right";
}

const FOCUSABLE =
  'a[href],button:not([disabled]),input:not([disabled]),select:not([disabled]),textarea:not([disabled]),[tabindex]:not([tabindex="-1"])';

/** Shared modal core for Dialog and Drawer: labelled, Escape-closable, focus-trapped. */
export function ModalPanel({
  open,
  onOpenChange,
  title,
  description,
  footer,
  children,
  placement,
}: ModalPanelProps) {
  const t = useT();
  const titleId = useId();
  const descId = useId();
  const panel = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const first = panel.current?.querySelector<HTMLElement>(FOCUSABLE);
    (first ?? panel.current)?.focus();
    return () => opener?.focus();
  }, [open]);

  if (!open) return null;

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") {
      e.stopPropagation();
      onOpenChange(false);
      return;
    }
    if (e.key !== "Tab") return;
    const items = Array.from(panel.current?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? []);
    const first = items[0];
    const last = items[items.length - 1];
    if (!first || !last) {
      e.preventDefault();
      return;
    }
    const active = document.activeElement;
    if (e.shiftKey && (active === first || active === panel.current)) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && active === last) {
      e.preventDefault();
      first.focus();
    }
  };

  const right = placement === "right";
  return (
    <div
      className={cx(
        "dialog-backdrop fixed inset-0 z-40 flex bg-strong/40",
        right ? "justify-end" : "items-center justify-center p-6",
      )}
      onKeyDown={onKeyDown}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onOpenChange(false);
      }}
    >
      <div
        ref={panel}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        aria-describedby={description ? descId : undefined}
        tabIndex={-1}
        className={cx(
          "flex flex-col gap-4 border border-border bg-surface p-6 shadow-overlay outline-none",
          right
            ? "drawer-panel fixed top-0 right-0 h-full w-[420px] max-w-full overflow-y-auto"
            : "dialog-panel max-h-full w-full max-w-md overflow-y-auto rounded-card",
        )}
      >
        <div className="flex items-start justify-between gap-4">
          <div className="min-w-0">
            <h2 id={titleId} className="text-lg font-semibold text-text">
              {title}
            </h2>
            {description && (
              <p id={descId} className="mt-1 text-sm text-text-muted">
                {description}
              </p>
            )}
          </div>
          <button
            type="button"
            aria-label={t("components.close")}
            onClick={() => onOpenChange(false)}
            className="shrink-0 rounded-sm p-1 text-text-muted hover:text-text focus-visible:outline-2 focus-visible:outline-primary"
          >
            <X aria-hidden="true" className="h-4 w-4" />
          </button>
        </div>
        {children != null && <div className="text-sm text-text">{children}</div>}
        {footer != null && <div className="mt-2 flex justify-end gap-2">{footer}</div>}
      </div>
    </div>
  );
}
