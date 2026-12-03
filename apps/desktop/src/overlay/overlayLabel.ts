import type { CaptureState } from "@/lib/ipc/generated/CaptureState";
import { formatDuration } from "@/lib/format/duration";

/** Label shown in the pill for each status (UI_SPEC §6). */
export function overlayLabel(state: CaptureState): string {
  const elapsed = formatDuration(state.elapsedMs ?? 0);
  switch (state.status) {
    case "starting":
    case "capturing":
      return state.mode === "note" ? `Note · ${elapsed}` : `Listening · ${elapsed}`;
    case "paused":
      return `Paused · ${elapsed}`;
    case "finalizing":
    case "processing":
      return "Transcribing…";
    case "inserting":
    case "completed":
      return "Inserted";
    case "cancelled":
      return "Cancelled";
    case "failed":
      return state.error?.message ?? "Something went wrong";
    case "idle":
      return "";
  }
}
