import type { AudioLevel } from "@/lib/ipc/generated/AudioLevel";
import type { CaptureMode } from "@/lib/ipc/generated/CaptureMode";
import type { CaptureState } from "@/lib/ipc/generated/CaptureState";
import type { InsertionResultEvent } from "@/lib/ipc/generated/InsertionResultEvent";
import { shortFor } from "@/lib/errors";
import { phaseLabel, type OverlayPhase } from "./overlayLabel";

export const MAX_LEVELS = 24;
export const INSERTED_VISIBLE_MS = 1500;

export interface OverlayModel {
  phase: OverlayPhase;
  label: string;
  mode: CaptureMode;
  elapsedMs: number;
  /** "Local" or "Cloud · {provider}". */
  providerBadge: string;
  error?: string;
  /** Last 24 rms values, oldest first. */
  levels: number[];
}

export type OverlayEvent =
  | { type: "capture_state"; payload: CaptureState }
  | { type: "audio_level"; payload: AudioLevel }
  | { type: "insertion_result"; payload: InsertionResultEvent }
  /** Local clock tick while recording. */
  | { type: "tick"; ms: number }
  | { type: "hide" };

export const initialOverlayModel: OverlayModel = {
  phase: "hidden",
  label: "",
  mode: "dictation",
  elapsedMs: 0,
  providerBadge: "Local",
  levels: [],
};

const FALLBACK_ERROR = "Something went wrong";

function badge(state: CaptureState, previous: string): string {
  if (state.processingLocation === "cloud") return `Cloud · ${state.providerId ?? "online"}`;
  if (state.processingLocation === "local") return "Local";
  return previous;
}

function build(
  prev: OverlayModel,
  phase: OverlayPhase,
  patch: Partial<OverlayModel> = {},
): OverlayModel {
  const next = { ...prev, ...patch, phase };
  return { ...next, label: phaseLabel(phase, next.elapsedMs, next.error, next.mode) };
}

function hidden(prev: OverlayModel): OverlayModel {
  return { ...initialOverlayModel, providerBadge: prev.providerBadge };
}

function onCaptureState(prev: OverlayModel, s: CaptureState): OverlayModel {
  const mode = s.mode ?? prev.mode;
  const providerBadge = badge(s, prev.providerBadge);
  const elapsedMs = s.elapsedMs ?? prev.elapsedMs;
  switch (s.status) {
    case "idle":
    case "cancelled":
      return hidden(prev);
    case "starting":
    case "capturing": {
      const fresh = prev.phase === "hidden" || prev.phase === "inserted" || prev.phase === "copied";
      return build(prev, mode === "note" ? "note" : "listening", {
        mode,
        providerBadge,
        elapsedMs: fresh && s.elapsedMs === undefined ? 0 : elapsedMs,
        levels: fresh ? [] : prev.levels,
        error: undefined,
      });
    }
    case "paused":
      return build(prev, "paused", { mode, providerBadge, elapsedMs });
    case "finalizing":
    case "processing":
    case "inserting":
      return build(prev, "processing", { mode, providerBadge, elapsedMs, levels: [] });
    case "completed":
      // A later insertion_result (copied / failed) still overrides this.
      if (prev.phase === "processing") {
        return mode === "note" ? hidden(prev) : build(prev, "inserted", { mode, providerBadge });
      }
      return prev;
    case "failed": {
      const error = s.error ? shortFor(s.error) : FALLBACK_ERROR;
      return build(prev, "error", { mode, providerBadge, error, levels: [] });
    }
  }
}

function onInsertion(prev: OverlayModel, r: InsertionResultEvent): OverlayModel {
  switch (r.outcome) {
    case "pasted":
    case "typed":
      return build(prev, "inserted", { error: undefined, levels: [] });
    case "copied_only":
      return build(prev, "copied", { error: undefined, levels: [] });
    case "skipped_self_focused":
      return hidden(prev);
    case "failed":
      return build(prev, "error", {
        error: r.error ? shortFor(r.error) : FALLBACK_ERROR,
        levels: [],
      });
  }
}

/** Pure reducer: backend events in, pill view model out (UI_SPEC §6). */
export function overlayReducer(prev: OverlayModel, event: OverlayEvent): OverlayModel {
  switch (event.type) {
    case "capture_state":
      return onCaptureState(prev, event.payload);
    case "insertion_result":
      return onInsertion(prev, event.payload);
    case "audio_level": {
      if (prev.phase !== "listening" && prev.phase !== "note") return prev;
      const levels = [...prev.levels, event.payload.rms].slice(-MAX_LEVELS);
      return { ...prev, levels };
    }
    case "tick":
      if (prev.phase !== "listening" && prev.phase !== "note") return prev;
      return build(prev, prev.phase, { elapsedMs: prev.elapsedMs + event.ms });
    case "hide":
      return hidden(prev);
  }
}
