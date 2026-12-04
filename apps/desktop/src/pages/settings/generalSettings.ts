import type { SelectOption } from "@/components/ui/Select";

/** Spoken-language choices (Whisper codes). "auto" lets a multilingual model detect it. */
export const LANGUAGES: SelectOption[] = [
  { value: "en", label: "English" },
  { value: "auto", label: "Detect automatically" },
  { value: "hi", label: "Hindi" },
  { value: "hinglish", label: "Hinglish (Hindi + English, Roman script)" },
  { value: "es", label: "Spanish" },
  { value: "fr", label: "French" },
  { value: "de", label: "German" },
  { value: "pt", label: "Portuguese" },
  { value: "it", label: "Italian" },
  { value: "nl", label: "Dutch" },
  { value: "ja", label: "Japanese" },
  { value: "zh", label: "Chinese" },
];

/** Same key for dictation and notes would make one of them unusable. */
export function hotkeyConflict(candidate: string, other: string | undefined): string | null {
  if (!other) return null;
  return candidate.toLowerCase() === other.toLowerCase()
    ? "Already used by the other hotkey. Pick a different one."
    : null;
}

/** The notes hotkey must be a key combination (or a lone F-key), never a hold key. */
export function noteHotkeyProblem(candidate: string, dictate: string): string | null {
  if (!candidate.includes("+") && !/^F\d{1,2}$/i.test(candidate)) {
    return "The notes hotkey must be a key combination, such as Ctrl+Alt+N.";
  }
  return hotkeyConflict(candidate, dictate);
}
