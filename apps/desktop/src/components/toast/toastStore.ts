import { create } from "zustand";

export type ToastKind = "info" | "success" | "warning" | "error";

export interface Toast {
  id: number;
  kind: ToastKind;
  message: string;
  /** Optional single action, e.g. "Undo" or "Open settings". */
  action?: { label: string; onClick: () => void };
  /** ms before auto-dismiss; 0 keeps it until closed. Errors stay by default. */
  durationMs: number;
}

interface ToastState {
  toasts: Toast[];
  show: (t: Omit<Toast, "id" | "durationMs"> & { durationMs?: number }) => number;
  dismiss: (id: number) => void;
  clear: () => void;
}

/** At most this many toasts are visible; older ones drop off first. */
export const MAX_TOASTS = 3;

let nextId = 1;

export const useToasts = create<ToastState>((set) => ({
  toasts: [],
  show: (t) => {
    const id = nextId++;
    const durationMs = t.durationMs ?? (t.kind === "error" ? 0 : 4000);
    set((s) => ({ toasts: [...s.toasts, { ...t, id, durationMs }].slice(-MAX_TOASTS) }));
    return id;
  },
  dismiss: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
  clear: () => set({ toasts: [] }),
}));

/** Shorthand outside React components. */
export const toast = {
  info: (message: string) => useToasts.getState().show({ kind: "info", message }),
  success: (message: string) => useToasts.getState().show({ kind: "success", message }),
  warning: (message: string) => useToasts.getState().show({ kind: "warning", message }),
  error: (message: string, action?: Toast["action"]) =>
    useToasts.getState().show({ kind: "error", message, action }),
};
