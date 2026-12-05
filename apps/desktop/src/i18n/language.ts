/** Interface languages SayAI ships (T-115). Stored as `ui.appLanguage`. */
export type Language = "en" | "hi";

export const LANGUAGE_CODES: readonly Language[] = ["en", "hi"];

/** Unknown or missing values fall back to English. */
export function toLanguage(value: string | undefined): Language {
  return value === "hi" ? "hi" : "en";
}
