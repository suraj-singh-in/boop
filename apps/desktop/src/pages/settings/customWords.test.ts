import { describe, expect, it } from "vitest";
import { MAX_WORDS, MAX_WORD_LENGTH, mergeWords, parseWords, removeWord } from "./customWords";

describe("parseWords", () => {
  it("splits on commas and new lines, trims, drops empties", () => {
    expect(parseWords(" SayAI, Kubernetes\r\n\n  Priya ,, ")).toEqual([
      "SayAI",
      "Kubernetes",
      "Priya",
    ]);
  });
  it("returns nothing for blank input", () => {
    expect(parseWords("  \n , ")).toEqual([]);
  });
});

describe("mergeWords", () => {
  it("appends new words in order", () => {
    expect(mergeWords(["A"], ["B", "C"])).toEqual({
      words: ["A", "B", "C"],
      added: 2,
      error: null,
    });
  });
  it("ignores duplicates case-insensitively, keeping the first spelling", () => {
    const r = mergeWords(["SayAI"], ["sayai", "Foo", "FOO"]);
    expect(r.words).toEqual(["SayAI", "Foo"]);
    expect(r.added).toBe(1);
    expect(r.error).toBeNull();
  });
  it("skips words over the length limit with a message", () => {
    const r = mergeWords([], ["x".repeat(MAX_WORD_LENGTH + 1), "ok"]);
    expect(r.words).toEqual(["ok"]);
    expect(r.error).toMatch(/at most 48/);
  });
  it("accepts a word of exactly the limit", () => {
    expect(mergeWords([], ["x".repeat(MAX_WORD_LENGTH)]).error).toBeNull();
  });
  it("stops at the total limit with a message", () => {
    const current = Array.from({ length: MAX_WORDS }, (_, i) => `w${i}`);
    const r = mergeWords(current, ["extra"]);
    expect(r.words).toHaveLength(MAX_WORDS);
    expect(r.added).toBe(0);
    expect(r.error).toMatch(/up to 200/);
  });
});

describe("removeWord", () => {
  it("removes only the named word", () => {
    expect(removeWord(["a", "b", "c"], "b")).toEqual(["a", "c"]);
  });
});
