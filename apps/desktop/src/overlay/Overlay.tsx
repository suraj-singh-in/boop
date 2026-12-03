import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import type { AudioLevel } from "@/lib/ipc/generated/AudioLevel";
import type { CaptureState } from "@/lib/ipc/generated/CaptureState";
import { OverlayView } from "./OverlayView";

const REDUCED_MOTION = "(prefers-reduced-motion: reduce)";

function useReducedMotion(): boolean {
  const [reduced, setReduced] = useState(() => window.matchMedia(REDUCED_MOTION).matches);
  useEffect(() => {
    const mq = window.matchMedia(REDUCED_MOTION);
    const onChange = () => setReduced(mq.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);
  return reduced;
}

/** Overlay window root: renders capture events. Rust shows and hides the window. */
export function Overlay() {
  const [state, setState] = useState<CaptureState>({ status: "idle" });
  const [level, setLevel] = useState(0);
  const reducedMotion = useReducedMotion();

  useEffect(() => {
    const offState = listen<CaptureState>("capture_state_changed", (e) => setState(e.payload));
    const offLevel = listen<AudioLevel>("audio_level", (e) => setLevel(e.payload.rms));
    return () => {
      void offState.then((f) => f());
      void offLevel.then((f) => f());
    };
  }, []);

  return <OverlayView state={state} level={level} reducedMotion={reducedMotion} />;
}
