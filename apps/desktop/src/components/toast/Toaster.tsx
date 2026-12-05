import { useEffect } from "react";
import { CircleAlert, CircleCheck, Info, TriangleAlert, X } from "lucide-react";
import { useT } from "@/i18n";
import { useToasts, type Toast } from "./toastStore";

const ICON = {
  info: Info,
  success: CircleCheck,
  warning: TriangleAlert,
  error: CircleAlert,
} as const;

const TONE = {
  info: "text-text",
  success: "text-success",
  warning: "text-warning",
  error: "text-danger",
} as const;

function ToastItem({ toast }: { toast: Toast }) {
  const t = useT();
  const dismiss = useToasts((s) => s.dismiss);
  useEffect(() => {
    if (toast.durationMs <= 0) return;
    const t = window.setTimeout(() => dismiss(toast.id), toast.durationMs);
    return () => window.clearTimeout(t);
  }, [toast.id, toast.durationMs, dismiss]);

  const Icon = ICON[toast.kind];
  return (
    <li
      role={toast.kind === "error" ? "alert" : "status"}
      className="toast-in flex w-80 items-start gap-3 rounded-card border border-border bg-surface p-3 text-sm shadow-card"
    >
      <Icon aria-hidden="true" className={`mt-0.5 h-4 w-4 shrink-0 ${TONE[toast.kind]}`} />
      <p className="min-w-0 flex-1 text-text">{toast.message}</p>
      {toast.action && (
        <button
          type="button"
          className="shrink-0 font-medium text-primary hover:underline"
          onClick={() => {
            toast.action?.onClick();
            dismiss(toast.id);
          }}
        >
          {toast.action.label}
        </button>
      )}
      <button
        type="button"
        aria-label={t("components.dismiss")}
        className="shrink-0 text-text-muted hover:text-text"
        onClick={() => dismiss(toast.id)}
      >
        <X aria-hidden="true" className="h-4 w-4" />
      </button>
    </li>
  );
}

/** Bottom-right stack of toasts. Mount once in the app shell. */
export function Toaster() {
  const t = useT();
  const toasts = useToasts((s) => s.toasts);
  return (
    <ol
      aria-label={t("components.notifications")}
      className="fixed right-4 bottom-4 z-50 flex flex-col gap-2"
    >
      {toasts.map((toast) => (
        <ToastItem key={toast.id} toast={toast} />
      ))}
    </ol>
  );
}
