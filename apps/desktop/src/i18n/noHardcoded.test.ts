import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import { describe, expect, it } from "vitest";

const SRC = resolve(__dirname, "..");

/** Words that are the same in every language (brand and product names, units). */
const ALLOWED = new Set([
  "SayAI",
  "Whisper",
  "Ollama",
  "Claude",
  "Anthropic",
  "Groq",
  "OpenAI",
  "GPU",
  "CPU",
  "RAM",
  "OS",
  "Vulkan",
  "CUDA",
  "Metal",
  "API",
  "URL",
  "MB",
  "GB",
  "ms",
  "AM",
  "PM",
]);

const KEYWORDS = new Set(["else", "return", "default", "break", "continue", "try", "finally"]);

/** A JSX child line that is only words: "Save", "Nothing here yet.", "Hold the key, then speak." */
function isTextLine(code: string): boolean {
  if (KEYWORDS.has(code)) return false;
  if (!/^[\p{L}][\p{L}\p{N} .,!?'’…—·:%-]*$/u.test(code)) return false;
  if (/[a-z][A-Z]/.test(code)) return false; // camelCase: code, not prose
  const words = code.split(/\s+/);
  if (words.length === 1) return /^\p{Lu}\p{Ll}+$/u.test(code);
  return /^\p{Lu}/u.test(code) || /[.!?…]$/.test(code);
}

function listTsx(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const full = join(dir, name);
    if (statSync(full).isDirectory()) return listTsx(full);
    return full.endsWith(".tsx") && !full.endsWith(".test.tsx") ? [full] : [];
  });
}

/** True when `text` has a letter and is more than an allowed brand word. */
function isUserText(text: string): boolean {
  const trimmed = text.trim();
  if (!/\p{L}/u.test(trimmed)) return false;
  // Identifiers such as MAX_TITLE_CHARS (a comparison, not a tag end).
  if (/^[A-Za-z0-9_]+$/.test(trimmed) && trimmed.includes("_")) return false;
  // URLs, e.g. an example address in a placeholder.
  if (trimmed.includes("://")) return false;
  const words = trimmed.split(/[\s/,·|+-]+/).filter((w) => /\p{L}/u.test(w));
  return words.some((w) => !ALLOWED.has(w.replace(/[^\p{L}\p{N}]/gu, "")));
}

const ATTRIBUTE = /\b(label|aria-label|title|placeholder)="([^"]*)"/g;
// Text between a closing ">" and the next "<" or "{" on a JSX line.
const JSX_TEXT = />([^<>{}=;()]*[\p{L}][^<>{}=;()]*)(?=<|$)/gu;

function offenders(file: string): string[] {
  const out: string[] = [];
  const lines = readFileSync(file, "utf8").split(/\r?\n/);
  lines.forEach((line, i) => {
    const code = line.trim();
    // Skip comments and import lines.
    if (code.startsWith("//") || code.startsWith("*") || code.startsWith("/*")) return;
    if (code.startsWith("import ")) return;
    for (const m of line.matchAll(ATTRIBUTE)) {
      if (isUserText(m[2] ?? "")) out.push(`${i + 1}: ${m[1]}="${m[2]}"`);
    }
    // Plain text on its own line (JSX children), e.g. `  Save`.
    if (isTextLine(code)) {
      if (isUserText(code)) out.push(`${i + 1}: ${code}`);
    }
    // Inline text such as `<h2>Title</h2>`.
    for (const m of line.matchAll(JSX_TEXT)) {
      const text = m[1] ?? "";
      // An arrow `=>` or a generic's `>` is not a tag end.
      if (/=$/.test(line.slice(0, m.index ?? 0))) continue;
      if (isUserText(text)) out.push(`${i + 1}: ${text.trim()}`);
    }
  });
  return out;
}

describe("no hard-coded UI text in pages and features", () => {
  it("allows only brand names and symbols", () => {
    const files = [...listTsx(join(SRC, "pages")), ...listTsx(join(SRC, "features"))];
    expect(files.length).toBeGreaterThan(10);
    const found = files.flatMap((f) =>
      offenders(f).map((o) => `${relative(SRC, f).replaceAll("\\", "/")}:${o}`),
    );
    expect(found, `Move these into i18n/en.ts and use t():\n${found.join("\n")}`).toEqual([]);
  });

  it("flags text and attributes (sanity check of the scanner)", () => {
    expect(isUserText("Save")).toBe(true);
    expect(isUserText("SayAI")).toBe(false);
    expect(isUserText("Whisper · GPU")).toBe(false);
    expect(isUserText("×")).toBe(false);
    expect(isUserText("https://example.com/v1")).toBe(false);
  });
});
