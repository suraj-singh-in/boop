import { translate, type DottedKey, type Language } from "@/i18n";
import type { CatalogueEntry } from "@/lib/ipc/generated/CatalogueEntry";
import type { HardwareProfile } from "@/lib/ipc/generated/HardwareProfile";
import type { ModelRecommendation } from "@/lib/ipc/generated/ModelRecommendation";
import type { Recommendation } from "@/lib/ipc/generated/Recommendation";
import type { Tier } from "@/lib/ipc/generated/Tier";
import { formatWindowsSize } from "@/lib/format/bytes";

export type ChoiceKind = "recommended" | "faster" | "moreAccurate" | "smaller" | "languageVariant";

export interface ModelChoice {
  kind: ChoiceKind;
  label: string;
  model: ModelRecommendation;
}

const TIER_KEYS = {
  fast: "models.fast",
  balanced: "models.balanced",
  quality: "models.quality",
} as const satisfies Record<Tier, DottedKey>;

export function tierTag(tier: Tier, lang: Language = "en"): string {
  return translate(lang, TIER_KEYS[tier]);
}

/** "English" for English-only models, "Multilingual" otherwise. */
export function languageTag(entry: CatalogueEntry | undefined, lang: Language = "en"): string {
  const english = !entry || (entry.languages.length === 1 && entry.languages[0] === "en");
  return translate(lang, english ? "models.english" : "models.multilingual");
}

/**
 * Recommended first, then the distinct alternatives in UI_SPEC order. A model already
 * shown is not repeated under a second label.
 */
export function modelChoices(
  rec: Recommendation,
  catalogue: CatalogueEntry[],
  lang: Language = "en",
): ModelChoice[] {
  const byId = new Map(catalogue.map((e) => [e.id, e]));
  const variant = rec.languageVariant;
  const variantLabel =
    variant && languageTag(byId.get(variant.artifactId)) === "English"
      ? translate(lang, "onboarding.model.labelEnglishOnly")
      : translate(lang, "models.multilingual");
  const slots: Array<[ChoiceKind, string, ModelRecommendation | undefined]> = [
    ["recommended", translate(lang, "onboarding.model.labelRecommended"), rec.recommended],
    ["faster", translate(lang, "onboarding.model.labelFaster"), rec.faster],
    ["moreAccurate", translate(lang, "onboarding.model.labelMoreAccurate"), rec.moreAccurate],
    ["smaller", translate(lang, "onboarding.model.labelSmaller"), rec.smaller],
    ["languageVariant", variantLabel, variant],
  ];
  const seen = new Set<string>();
  const out: ModelChoice[] = [];
  for (const [kind, label, model] of slots) {
    if (!model || seen.has(model.artifactId)) continue;
    seen.add(model.artifactId);
    out.push({ kind, label, model });
  }
  return out;
}

/** "Runs on your NVIDIA GeForce RTX 3050 Laptop GPU with Vulkan" / "Runs on your processor". */
export function backendSentence(
  model: ModelRecommendation,
  hw: HardwareProfile | undefined,
  lang: Language = "en",
): string {
  const backend = model.backend;
  if (backend === "cpu") return translate(lang, "onboarding.model.runsOnProcessor");
  const api = { vulkan: "Vulkan", cuda: "CUDA", metal: "Metal" }[backend];
  const gpu =
    hw?.gpus.find((g) => !g.integrated && g.backends.includes(backend)) ??
    hw?.gpus.find((g) => g.backends.includes(backend));
  return gpu
    ? translate(lang, "onboarding.model.runsOnGpu", { gpu: gpu.name, api })
    : translate(lang, "onboarding.model.runsOnCard", { api });
}

/** Inline folder error when the model cannot fit, else null. Unknown free space is not an error. */
export function spaceError(
  requiredBytes: number,
  freeBytes: number | undefined,
  lang: Language = "en",
): string | null {
  if (freeBytes === undefined || freeBytes >= requiredBytes) return null;
  return translate(lang, "onboarding.model.notEnoughSpace", {
    required: formatWindowsSize(requiredBytes),
    free: formatWindowsSize(freeBytes),
  });
}

/** Download size in the same units as the folder's free space. */
export function downloadSizeLabel(bytes: number): string {
  return formatWindowsSize(bytes);
}
