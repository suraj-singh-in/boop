import { translate, type Language } from "@/i18n";

/** Typed notes are saved this long after the last keystroke. */
export const AUTOSAVE_MS = 1000;

/** Same limit as the backend (`create_note` / `update_note`). */
export const MAX_TITLE_CHARS = 200;

export type SaveStatus = "saved" | "pending" | "saving" | "error";

export function saveLabel(s: SaveStatus, lang: Language = "en"): string {
  switch (s) {
    case "saved":
      return translate(lang, "noteEditor.saved");
    case "pending":
      return translate(lang, "noteEditor.unsaved");
    case "saving":
      return translate(lang, "noteEditor.saving");
    case "error":
      return translate(lang, "noteEditor.saveFailed");
  }
}

/** What AI actions work on: the recording's transcript and the typed notes. */
export function noteAiText(transcript: string, typed: string): string {
  const parts: string[] = [];
  if (transcript.trim()) parts.push(`Transcript:\n${transcript.trim()}`);
  if (typed.trim()) parts.push(`Typed notes:\n${typed.trim()}`);
  return parts.join("\n\n");
}

/** Adds an AI result below the typed notes, separated by a blank line. */
export function appendToNotes(body: string, addition: string): string {
  const b = body.replace(/\s+$/, "");
  return b ? `${b}\n\n${addition.trim()}\n` : `${addition.trim()}\n`;
}
