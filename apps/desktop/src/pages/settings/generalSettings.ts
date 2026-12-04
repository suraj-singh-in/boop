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

export const OVERLAY_POSITIONS: SelectOption[] = [
  { value: "bottom_center", label: "Bottom centre" },
  { value: "top_center", label: "Top centre" },
  { value: "bottom_left", label: "Bottom left" },
  { value: "bottom_right", label: "Bottom right" },
  { value: "top_left", label: "Top left" },
  { value: "top_right", label: "Top right" },
  { value: "hidden", label: "Hidden" },
];

export const PASTE_METHODS: SelectOption[] = [
  { value: "paste", label: "Ctrl+V (default)" },
  { value: "shift_insert", label: "Shift+Insert (for terminals and older apps)" },
  { value: "type", label: "Type the text (slower, for apps that block pasting)" },
];

export const PASTE_DELAY_RANGE = { min: 0, max: 500 } as const;
export const RESTORE_DELAY_RANGE = { min: 100, max: 2000 } as const;

/** Parses a whole-number field; returns the value or an inline error message. */
export function parseRangedInt(
  raw: string,
  range: { min: number; max: number },
): { value: number; error?: undefined } | { value?: undefined; error: string } {
  const text = raw.trim();
  if (!/^\d+$/.test(text)) {
    return { error: `Enter a whole number from ${range.min} to ${range.max}.` };
  }
  const value = Number(text);
  if (value < range.min || value > range.max) {
    return { error: `Enter a number from ${range.min} to ${range.max}.` };
  }
  return { value };
}
