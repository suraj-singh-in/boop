import type { CaptureState } from "@/lib/ipc/generated/CaptureState";
import { overlayLabel } from "./overlayLabel";

export interface OverlayViewProps {
  state: CaptureState;
  /** Latest linear RMS level 0..1 (from `audio_level`). */
  level: number;
  reducedMotion?: boolean;
}

const BAR_WEIGHTS = [0.45, 0.75, 1, 0.7, 0.5];

/** Capture pill: status icon, label and provider badge. Never takes focus. */
export function OverlayView({ state, level, reducedMotion = false }: OverlayViewProps) {
  if (state.status === "idle") return null;
  const recording = state.status === "starting" || state.status === "capturing";
  const cloud = state.processingLocation === "cloud";
  const label = overlayLabel(state);

  return (
    <div
      role="status"
      aria-live="polite"
      className="flex h-14 w-[280px] items-center gap-3 rounded-full bg-overlay px-4 text-sm text-on-overlay shadow-overlay"
    >
      <span aria-hidden="true" className="flex h-6 w-6 items-center justify-center">
        {recording && (
          <span
            data-testid="rec-dot"
            className={`h-2.5 w-2.5 rounded-full bg-overlay-recording ${reducedMotion ? "" : "animate-pulse"}`}
          />
        )}
        {state.status === "paused" && <span className="h-2.5 w-2.5 rounded-full bg-text-muted" />}
        {(state.status === "processing" || state.status === "finalizing") && (
          <span
            className={`h-4 w-4 rounded-full border-2 border-on-overlay/30 border-t-on-overlay ${reducedMotion ? "" : "animate-spin"}`}
          />
        )}
        {(state.status === "inserting" || state.status === "completed") && <span>✓</span>}
        {state.status === "failed" && <span>⚠</span>}
      </span>

      {recording && (
        <span aria-hidden="true" data-testid="waveform" className="flex h-6 items-center gap-0.5">
          {BAR_WEIGHTS.map((w, i) => {
            const h = reducedMotion ? 0.4 : Math.max(0.15, Math.min(1, level * 4 * w));
            return (
              <span
                key={i}
                className="w-1 rounded-full bg-on-overlay"
                style={{ height: `${Math.round(h * 24)}px` }}
              />
            );
          })}
        </span>
      )}

      <span className="min-w-0 flex-1 truncate">{label}</span>

      <span
        className={`rounded-full px-2 py-0.5 text-xs ${cloud ? "bg-cloud text-white" : "bg-on-overlay/15"}`}
      >
        {cloud ? `Cloud · ${state.providerId ?? "online"}` : "Local"}
      </span>
    </div>
  );
}
