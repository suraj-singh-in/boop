import { create } from "zustand";
import type { CaptureState } from "@/lib/ipc/generated/CaptureState";
import type { Language } from "@/i18n/language";
import type { Theme } from "@/lib/ipc/generated/Theme";

/**
 * Client-only UI state. Server data (settings, history, models) lives in TanStack
 * Query caches, not here; this store holds what the UI itself owns plus the latest
 * values pushed by backend events.
 */
export interface AppState {
  theme: Theme;
  setTheme: (theme: Theme) => void;
  /** Interface language (`ui.appLanguage`); also sets `<html lang>`. */
  language: Language;
  setLanguage: (language: Language) => void;
  /** Latest `capture_state_changed` payload. */
  capture: CaptureState;
  setCapture: (state: CaptureState) => void;
  /** The "Download the Hinglish model?" dialog is open (opened by a switch to Hinglish or a hint). */
  hinglishOfferOpen: boolean;
  setHinglishOfferOpen: (open: boolean) => void;
}

export const useAppStore = create<AppState>((set) => ({
  theme: "system",
  setTheme: (theme) => set({ theme }),
  language: "en",
  setLanguage: (language) => {
    if (typeof document !== "undefined") document.documentElement.lang = language;
    set({ language });
  },
  capture: { status: "idle" },
  setCapture: (capture) => set({ capture }),
  hinglishOfferOpen: false,
  setHinglishOfferOpen: (hinglishOfferOpen) => set({ hinglishOfferOpen }),
}));
