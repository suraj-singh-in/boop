/** Custom words (T-101): parse, merge and validate the vocabulary list. */

export const MAX_WORDS = 200;
export const MAX_WORD_LENGTH = 48;

/** Splits pasted text on commas and line breaks; trims and drops empty pieces. */
export function parseWords(input: string): string[] {
  return input
    .split(/[,\n\r]+/)
    .map((w) => w.trim())
    .filter((w) => w.length > 0);
}

export interface MergeResult {
  words: string[];
  added: number;
  /** Inline message when something was refused; null when all went well. */
  error: string | null;
}

/** Adds `incoming` to `current`: skips duplicates (case-insensitive), too-long words and overflow. */
export function mergeWords(current: string[], incoming: string[]): MergeResult {
  const words = [...current];
  const seen = new Set(current.map((w) => w.toLowerCase()));
  let added = 0;
  let tooLong = 0;
  let overflow = false;
  for (const w of incoming) {
    const key = w.toLowerCase();
    if (seen.has(key)) continue;
    if ([...w].length > MAX_WORD_LENGTH) {
      tooLong += 1;
      continue;
    }
    if (words.length >= MAX_WORDS) {
      overflow = true;
      continue;
    }
    seen.add(key);
    words.push(w);
    added += 1;
  }
  let error: string | null = null;
  if (tooLong > 0) {
    error = `Words can be at most ${MAX_WORD_LENGTH} characters. ${tooLong === 1 ? "One was" : `${tooLong} were`} skipped.`;
  } else if (overflow) {
    error = `You can keep up to ${MAX_WORDS} custom words. Remove some to add more.`;
  }
  return { words, added, error };
}

/** Removes one word (exact match). */
export function removeWord(current: string[], word: string): string[] {
  return current.filter((w) => w !== word);
}
