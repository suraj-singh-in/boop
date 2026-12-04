import type { CatalogueEntry } from "@/lib/ipc/generated/CatalogueEntry";
import type { InstalledModel } from "@/lib/ipc/generated/InstalledModel";
import type { Tier } from "@/lib/ipc/generated/Tier";
import { languageTag } from "@/pages/onboarding/modelChoice";

export type LanguageFilter = "all" | "english" | "multilingual";
export type TierFilter = "all" | Tier;

/** Catalogue models not installed yet, filtered by language and tier, smallest first. */
export function availableModels(
  catalogue: CatalogueEntry[],
  installed: InstalledModel[],
  language: LanguageFilter,
  tier: TierFilter,
): CatalogueEntry[] {
  const have = new Set(installed.filter((m) => m.status === "installed").map((m) => m.artifactId));
  return catalogue
    .filter((e) => !have.has(e.id))
    .filter((e) => {
      if (language === "all") return true;
      const english = languageTag(e) === "English";
      return language === "english" ? english : !english;
    })
    .filter((e) => tier === "all" || e.tier === tier)
    .sort((a, b) => a.sizeBytes - b.sizeBytes);
}

/** "0.08× real time" — lower is faster; under 1 means faster than speech. */
export function rtfLabel(rtf: number | undefined): string {
  if (rtf === undefined || !Number.isFinite(rtf)) return "Not measured";
  return `${rtf < 0.1 ? rtf.toFixed(2) : rtf.toFixed(1)}× real time`;
}

export function statusLabel(m: InstalledModel): string {
  switch (m.status) {
    case "installed":
      return m.isActive ? "In use" : "Ready";
    case "missing":
      return "File missing";
    case "incompatible":
      return "Can't be used";
  }
}

/** "custom:ggml-medium-q5_0.bin" → "Custom: medium-q5_0". */
export function customName(id: string): string {
  const stem = id.replace(/^custom:/, "").replace(/\.bin$/i, "");
  return `Custom: ${stem.replace(/^ggml-/, "")}`;
}

/** Name from the catalogue, "Custom: …" for a file the user added, or the id otherwise. */
export function modelName(id: string, catalogue: CatalogueEntry[] | undefined): string {
  if (id.startsWith("custom:")) return customName(id);
  return catalogue?.find((e) => e.id === id)?.displayName ?? id;
}

/** "About 0.08× real time on Vulkan — a 10-second dictation takes about 0.8 s." (MODEL_STRATEGY §5) */
export function describeSpeed(rtf: number, backend: string): string {
  if (!Number.isFinite(rtf) || rtf < 0) return "Speed unknown.";
  const factor = rtf < 1 ? rtf.toFixed(2) : rtf.toFixed(1);
  const secs = rtf * 10;
  const secsText = secs < 10 ? secs.toFixed(1) : secs.toFixed(0);
  const on = backend === "cpu" ? "the processor" : backendLabel(backend);
  const slow = rtf >= 1 ? " That is slower than real time; a smaller model will feel faster." : "";
  return `About ${factor}× real time on ${on} — a 10-second dictation takes about ${secsText} s.${slow}`;
}

/** "Vulkan", "CUDA", "Processor" for a stored backend name. */
export function backendLabel(b: string | undefined): string {
  if (!b) return "—";
  const names: Record<string, string> = {
    cpu: "Processor",
    vulkan: "Vulkan",
    cuda: "CUDA",
    metal: "Metal",
  };
  return names[b] ?? b;
}
