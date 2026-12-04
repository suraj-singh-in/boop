import { create } from "zustand";
import type { CaptureState } from "@/lib/ipc/generated/CaptureState";
import type { Theme } from "@/lib/ipc/generated/Theme";

/**
 * Client-only UI state. Server data (settings, history, models) lives in TanStack
 * Query caches, not here; this store holds what the UI itself owns plus the latest
 * values pushed by backend events.
 */
export interface AppState {
  theme: Theme;
  setTheme: (theme: Theme) => void;
  /** Latest `capture_state_changed` payload. */
  capture: CaptureState;
  setCapture: (state: CaptureState) => void;
  /** Mirrors settings.localOnly so the sidebar can show the badge without a query. */
  localOnly: boolean;
  setLocalOnly: (on: boolean) => void;
}

export const useAppStore = create<AppState>((set) => ({
  theme: "system",
  setTheme: (theme) => set({ theme }),
  capture: { status: "idle" },
  setCapture: (capture) => set({ capture }),
  localOnly: false,
  setLocalOnly: (localOnly) => set({ localOnly }),
}));
