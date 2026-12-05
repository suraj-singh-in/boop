import type { SelectOption } from "@/components/ui/Select";
import { translate, type DottedKey, type Language, type TFunction } from "@/i18n";

const englishT: TFunction = (key, vars) => translate("en", key, vars);

/** Spoken-language choices (Whisper codes). "auto" lets a multilingual model detect it. */
const LANGUAGE_ITEMS: ReadonlyArray<[string, DottedKey]> = [
  ["en", "settings.options.langEn"],
  ["auto", "settings.options.langAuto"],
  ["hi", "settings.options.langHi"],
  ["hinglish", "settings.options.langHinglish"],
  ["es", "settings.options.langEs"],
  ["fr", "settings.options.langFr"],
  ["de", "settings.options.langDe"],
  ["pt", "settings.options.langPt"],
  ["it", "settings.options.langIt"],
  ["nl", "settings.options.langNl"],
  ["ja", "settings.options.langJa"],
  ["zh", "settings.options.langZh"],
];

const OVERLAY_ITEMS: ReadonlyArray<[string, DottedKey]> = [
  ["bottom_center", "settings.options.posBottomCenter"],
  ["top_center", "settings.options.posTopCenter"],
  ["bottom_left", "settings.options.posBottomLeft"],
  ["bottom_right", "settings.options.posBottomRight"],
  ["top_left", "settings.options.posTopLeft"],
  ["top_right", "settings.options.posTopRight"],
  ["hidden", "settings.options.posHidden"],
];

const PASTE_ITEMS: ReadonlyArray<[string, DottedKey]> = [
  ["paste", "settings.options.pasteDefault"],
  ["shift_insert", "settings.options.pasteShiftInsert"],
  ["type", "settings.options.pasteType"],
];

function options(items: ReadonlyArray<[string, DottedKey]>, t: TFunction): SelectOption[] {
  return items.map(([value, key]) => ({ value, label: t(key) }));
}

export const languageOptions = (t: TFunction) => options(LANGUAGE_ITEMS, t);
export const overlayPositionOptions = (t: TFunction) => options(OVERLAY_ITEMS, t);
export const pasteMethodOptions = (t: TFunction) => options(PASTE_ITEMS, t);

/** English labels (tests and non-React callers). */
export const LANGUAGES: SelectOption[] = languageOptions(englishT);
export const OVERLAY_POSITIONS: SelectOption[] = overlayPositionOptions(englishT);
export const PASTE_METHODS: SelectOption[] = pasteMethodOptions(englishT);

/** Same key for dictation and notes would make one of them unusable. */
export function hotkeyConflict(
  candidate: string,
  other: string | undefined,
  lang: Language = "en",
): string | null {
  if (!other) return null;
  return candidate.toLowerCase() === other.toLowerCase()
    ? translate(lang, "settings.options.hotkeyInUse")
    : null;
}

/** The notes hotkey must be a key combination (or a lone F-key), never a hold key. */
export function noteHotkeyProblem(
  candidate: string,
  dictate: string,
  lang: Language = "en",
): string | null {
  if (!candidate.includes("+") && !/^F\d{1,2}$/i.test(candidate)) {
    return translate(lang, "settings.options.notesHotkeyCombo");
  }
  return hotkeyConflict(candidate, dictate, lang);
}

/** The command hotkey is a key combination (never a hold key) and differs from the other two. */
export function commandHotkeyProblem(
  candidate: string,
  dictate: string,
  note: string | undefined,
  lang: Language = "en",
): string | null {
  if (!candidate.includes("+")) return translate(lang, "settings.options.commandHotkeyCombo");
  return hotkeyConflict(candidate, dictate, lang) ?? hotkeyConflict(candidate, note, lang);
}

export const PASTE_DELAY_RANGE = { min: 0, max: 500 } as const;
export const RESTORE_DELAY_RANGE = { min: 100, max: 2000 } as const;

/** Parses a whole-number field; returns the value or an inline error message. */
export function parseRangedInt(
  raw: string,
  range: { min: number; max: number },
  lang: Language = "en",
): { value: number; error?: undefined } | { value?: undefined; error: string } {
  const text = raw.trim();
  if (!/^\d+$/.test(text)) {
    return { error: translate(lang, "settings.options.wholeNumberRange", range) };
  }
  const value = Number(text);
  if (value < range.min || value > range.max) {
    return { error: translate(lang, "settings.options.numberRange", range) };
  }
  return { value };
}
