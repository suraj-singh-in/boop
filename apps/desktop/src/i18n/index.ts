import { useCallback } from "react";
import { useAppStore } from "@/app/store";
import { en, type Messages } from "./en";
import { hi } from "./hi";
import type { Language } from "./language";

export { LANGUAGE_CODES, toLanguage, type Language } from "./language";

/** Every leaf path of the message tree, e.g. "nav.home". */
type Leaves<T, P extends string = ""> = {
  [K in keyof T & string]: T[K] extends string ? `${P}${K}` : Leaves<T[K], `${P}${K}.`>;
}[keyof T & string];

export type DottedKey = Leaves<typeof en>;
export type TranslateVars = Record<string, string | number>;
export type TFunction = (key: DottedKey, vars?: TranslateVars) => string;

const DICTIONARIES: Record<Language, Messages> = { en, hi };

function lookup(dict: Messages, key: string): string | undefined {
  let node: unknown = dict;
  for (const part of key.split(".")) {
    if (typeof node !== "object" || node === null) return undefined;
    node = (node as Record<string, unknown>)[part];
  }
  return typeof node === "string" && node !== "" ? node : undefined;
}

/** Replaces `{name}` with `vars.name`; unknown placeholders stay as written. */
function interpolate(text: string, vars?: TranslateVars): string {
  if (!vars) return text;
  return text.replace(/\{(\w+)\}/g, (whole, name: string) => {
    const v = vars[name];
    return v === undefined ? whole : String(v);
  });
}

/** Text for `key` in `language`; a missing or empty entry falls back to English. */
export function translate(language: Language, key: DottedKey, vars?: TranslateVars): string {
  const text = lookup(DICTIONARIES[language], key) ?? lookup(en, key) ?? key;
  return interpolate(text, vars);
}

/** Current app language (`ui.appLanguage`, mirrored in the store). */
export function useLanguage(): Language {
  return useAppStore((s) => s.language);
}

/** Translator bound to the current app language (`ui.appLanguage`, mirrored in the store). */
export function useT(): TFunction {
  const language = useAppStore((s) => s.language);
  return useCallback<TFunction>((key, vars) => translate(language, key, vars), [language]);
}
