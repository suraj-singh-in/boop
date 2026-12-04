/** Typed notes are saved this long after the last keystroke. */
export const AUTOSAVE_MS = 1000;

/** Same limit as the backend (`create_note` / `update_note`). */
export const MAX_TITLE_CHARS = 200;

export type SaveStatus = "saved" | "pending" | "saving" | "error";

export function saveLabel(s: SaveStatus): string {
  switch (s) {
    case "saved":
      return "Saved";
    case "pending":
      return "Unsaved changes";
    case "saving":
      return "Saving…";
    case "error":
      return "Couldn't save. Your text is kept here; keep typing to retry.";
  }
}
