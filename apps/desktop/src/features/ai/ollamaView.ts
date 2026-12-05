import type { OllamaProgress } from "@/lib/ipc/generated/OllamaProgress";

/** "800 MB" / "3.3 GB" for a download size given in megabytes. */
export function sizeLabel(mb: number): string {
  return mb >= 1000 ? `${(mb / 1000).toFixed(1)} GB` : `${mb} MB`;
}

/** 0..100, or undefined while the total is unknown (indeterminate bar). */
export function progressPercent(p: OllamaProgress | null): number | undefined {
  if (!p || !p.total) return undefined;
  return Math.min(100, (p.completed / p.total) * 100);
}

/** Same rule as the Rust side: letters, digits and . : - _ / only, 1 to 64 characters. */
export function isValidModelName(name: string): boolean {
  return /^[A-Za-z0-9.:\-_/]{1,64}$/.test(name);
}

/** Installed models that can write text (embedding-only models can't), sorted. */
export function chatModels(installed: string[]): string[] {
  return installed.filter((m) => !/embed/i.test(m)).sort((a, b) => a.localeCompare(b));
}

/** Ollama lists an untagged pull as `name:latest`. */
export function hasModel(installed: string[], name: string): boolean {
  return installed.includes(name) || (!name.includes(":") && installed.includes(`${name}:latest`));
}
