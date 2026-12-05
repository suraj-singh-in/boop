import { useCallback, useEffect, useReducer, useState } from "react";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";
import { useAppStore } from "@/app/store";
import { toLanguage } from "@/i18n/language";
import {
  startCapture,
  cancelCapture,
  getSettings,
  pauseCapture,
  resumeCapture,
  stopCapture,
} from "@/lib/ipc/commands";
import { onEvent } from "@/lib/ipc/events";
import { useReducedMotion } from "@/lib/useReducedMotion";
import { IdleBar } from "./IdleBar";
import { OverlayView } from "./OverlayView";
import { INSERTED_VISIBLE_MS, initialOverlayModel, overlayReducer } from "./overlayModel";
import { openMainWindow } from "./openMain";

const TICK_MS = 1000;

/** Run a command and swallow failures: the pill reacts to backend events, not to errors here. */
function quiet(run: () => Promise<void>): void {
  void run().catch(() => undefined);
}

/** Overlay window root: renders capture events. Rust shows and hides the window. */
export function Overlay() {
  const [model, dispatch] = useReducer(overlayReducer, initialOverlayModel);
  const reducedMotion = useReducedMotion();
  const setLanguage = useAppStore((s) => s.setLanguage);
  // Mini bar: shown between dictations; Rust tells us when the cursor is over it.
  const [hovered, setHovered] = useState(false);
  const [bar, setBar] = useState({ on: true, hotkey: "CapsLock", top: false });

  // The pill lives in its own window, so it follows the interface language itself.
  useEffect(() => {
    const apply = (s: AppSettings) => {
      setLanguage(toLanguage(s.ui.appLanguage));
      setBar({
        on: s.overlay.miniBar ?? true,
        hotkey: s.hotkeys.dictate,
        top: s.overlay.position.startsWith("top"),
      });
    };
    getSettings()
      .then(apply)
      .catch(() => undefined);
    const off = onEvent("settings_changed", apply);
    const offHover = onEvent("overlay_hover", (h) => setHovered(h));
    return () => {
      void off.then((f) => f()).catch(() => undefined);
      void offHover.then((f) => f()).catch(() => undefined);
    };
  }, [setLanguage]);
  const { phase } = model;

  useEffect(() => {
    const offs = [
      onEvent("capture_state_changed", (payload) => dispatch({ type: "capture_state", payload })),
      onEvent("audio_level", (payload) => dispatch({ type: "audio_level", payload })),
      onEvent("insertion_result", (payload) => dispatch({ type: "insertion_result", payload })),
    ];
    return () => {
      for (const off of offs) void off.then((f) => f());
    };
  }, []);

  // "Inserted" and "Copied" fade out after 1.5 s.
  useEffect(() => {
    if (phase !== "inserted" && phase !== "copied") return;
    const id = setTimeout(() => dispatch({ type: "hide" }), INSERTED_VISIBLE_MS);
    return () => clearTimeout(id);
  }, [phase]);

  // Keep the clock moving between backend elapsed updates.
  useEffect(() => {
    if (phase !== "listening" && phase !== "note") return;
    const id = setInterval(() => dispatch({ type: "tick", ms: TICK_MS }), TICK_MS);
    return () => clearInterval(id);
  }, [phase]);

  const cancel = useCallback(() => quiet(cancelCapture), []);

  // The overlay window never takes focus, so Escape only reaches this handler once the user
  // has clicked into the pill. The global hotkey remains the primary way to cancel.
  useEffect(() => {
    if (phase !== "listening" && phase !== "processing") return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") cancel();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [phase, cancel]);

  // The window is taller than the pill (room for the hover hint): pin content to the
  // screen edge the overlay sits on.
  return (
    <div
      className={`flex h-full w-full flex-col items-center ${bar.top ? "justify-start" : "justify-end"}`}
    >
      {phase === "hidden" ? (
        bar.on && (
          <IdleBar
            hovered={hovered}
            hotkey={bar.hotkey}
            top={bar.top}
            onDictate={() => quiet(() => startCapture("dictation").then(() => undefined))}
            onNote={() => quiet(() => startCapture("note").then(() => undefined))}
          />
        )
      ) : (
        <OverlayView
          model={model}
          reducedMotion={reducedMotion}
          onCancel={cancel}
          onPause={() => quiet(pauseCapture)}
          onResume={() => quiet(resumeCapture)}
          onStop={() => quiet(stopCapture)}
          onOpenMain={() => void openMainWindow()}
        />
      )}
    </div>
  );
}
