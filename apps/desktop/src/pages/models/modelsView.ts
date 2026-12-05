import { translate, type Language } from "@/i18n";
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

/** "12× faster than real time" — plain language for the real-time factor (lower is faster). */
export function rtfLabel(rtf: number | undefined, lang: Language = "en"): string {
  if (rtf === undefined || !Number.isFinite(rtf) || rtf <= 0) {
    return translate(lang, "models.notMeasured");
  }
  const times = (x: number) => (x >= 10 ? String(Math.round(x)) : String(Number(x.toFixed(1))));
  if (rtf < 1) return translate(lang, "models.rtfFaster", { factor: times(1 / rtf) });
  return translate(lang, "models.rtfSlower", { factor: times(rtf) });
}

export function statusLabel(m: InstalledModel, lang: Language = "en"): string {
  switch (m.status) {
    case "installed":
      return translate(lang, m.isActive ? "models.inUse" : "models.ready");
    case "missing":
      return translate(lang, "models.fileMissing");
    case "incompatible":
      return translate(lang, "models.cantBeUsed");
  }
}

/** "custom:ggml-medium-q5_0.bin" → "Custom: medium-q5_0". */
export function customName(id: string, lang: Language = "en"): string {
  const stem = id.replace(/^custom:/, "").replace(/\.bin$/i, "");
  return translate(lang, "models.customName", { name: stem.replace(/^ggml-/, "") });
}

/** Name from the catalogue, "Custom: …" for a file the user added, or the id otherwise. */
export function modelName(
  id: string,
  catalogue: CatalogueEntry[] | undefined,
  lang: Language = "en",
): string {
  if (id.startsWith("custom:")) return customName(id, lang);
  return catalogue?.find((e) => e.id === id)?.displayName ?? id;
}

/** "About 0.08× real time on Vulkan — a 10-second dictation takes about 0.8 s." (MODEL_STRATEGY §5) */
export function describeSpeed(rtf: number, backend: string, lang: Language = "en"): string {
  if (!Number.isFinite(rtf) || rtf < 0) return translate(lang, "models.speedUnknown");
  const factor = rtf < 1 ? rtf.toFixed(2) : rtf.toFixed(1);
  const secs = rtf * 10;
  const secsText = secs < 10 ? secs.toFixed(1) : secs.toFixed(0);
  const on =
    backend === "cpu" ? translate(lang, "models.theProcessor") : backendLabel(backend, lang);
  const slow = rtf >= 1 ? translate(lang, "models.slowerThanRealTime") : "";
  return translate(lang, "models.speedSummary", { factor, on, secs: secsText, slow });
}

/** "Vulkan", "CUDA", "Processor" for a stored backend name. */
export function backendLabel(b: string | undefined, lang: Language = "en"): string {
  if (!b) return "—";
  const names: Record<string, string> = {
    cpu: translate(lang, "models.processor"),
    vulkan: "Vulkan",
    cuda: "CUDA",
    metal: "Metal",
  };
  return names[b] ?? b;
}
