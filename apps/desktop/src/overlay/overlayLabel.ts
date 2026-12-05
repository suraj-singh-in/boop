import { keyDisplayName } from "@/components/ui/hotkeyFormat";
import { formatDuration } from "@/lib/format/duration";

export type OverlayPhase =
  "hidden" | "listening" | "note" | "paused" | "processing" | "inserted" | "copied" | "error";

/** Pill text per phase (UI_SPEC §6). Error text comes from the error itself. */
export function phaseLabel(phase: OverlayPhase, elapsedMs: number, error?: string): string {
  const elapsed = formatDuration(elapsedMs);
  switch (phase) {
    case "listening":
      return `Listening · ${elapsed}`;
    case "note":
      return `Note · ${elapsed}`;
    case "paused":
      return `Paused · ${elapsed}`;
    case "processing":
      return "Transcribing…";
    case "inserted":
      return "Inserted";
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
