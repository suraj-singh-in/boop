import { keyDisplayName } from "@/components/ui/hotkeyFormat";
import type { CaptureMode } from "@/lib/ipc/generated/CaptureMode";
import { formatDuration } from "@/lib/format/duration";

export type OverlayPhase =
  "hidden" | "listening" | "note" | "paused" | "processing" | "inserted" | "copied" | "error";

/** Pill text per phase (UI_SPEC §6). Error text comes from the error itself. */
export function phaseLabel(
  phase: OverlayPhase,
  elapsedMs: number,
  error?: string,
  mode?: CaptureMode,
): string {
  const elapsed = formatDuration(elapsedMs);
  const command = mode === "command";
  switch (phase) {
    case "listening":
      return command ? `Command · ${elapsed}` : `Listening · ${elapsed}`;
    case "note":
      return `Note · ${elapsed}`;
    case "paused":
      return `Paused · ${elapsed}`;
    case "processing":
      return command ? "Working on it…" : "Transcribing…";
    case "inserted":
      return command ? "Done" : "Inserted";
    case "copied":
      return "Copied — press Ctrl+V";
    case "error":
      return error ?? "Something went wrong";
    case "hidden":
      return "";
  }
}

/** "Caps Lock", "Ctrl + Alt + D". */
export function hotkeyLabel(hotkey: string): string {
  return hotkey
    .split("+")
    .filter((t) => t !== "")
    .map(keyDisplayName)
    .join(" + ");
}
