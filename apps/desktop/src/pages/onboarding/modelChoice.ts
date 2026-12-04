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

const TIER_TAG: Record<Tier, string> = { fast: "Fast", balanced: "Balanced", quality: "Quality" };

export function tierTag(tier: Tier): string {
  return TIER_TAG[tier];
}

/** "English" for English-only models, "Multilingual" otherwise. */
export function languageTag(entry: CatalogueEntry | undefined): string {
  if (!entry) return "English";
  return entry.languages.length === 1 && entry.languages[0] === "en" ? "English" : "Multilingual";
}

/**
 * Recommended first, then the distinct alternatives in UI_SPEC order. A model already
 * shown is not repeated under a second label.
 */
export function modelChoices(rec: Recommendation, catalogue: CatalogueEntry[]): ModelChoice[] {
  const byId = new Map(catalogue.map((e) => [e.id, e]));
  const variant = rec.languageVariant;
  const variantLabel =
    variant && languageTag(byId.get(variant.artifactId)) === "English"
      ? "English-only"
      : "Multilingual";
  const slots: Array<[ChoiceKind, string, ModelRecommendation | undefined]> = [
    ["recommended", "Recommended", rec.recommended],
    ["faster", "Faster", rec.faster],
    ["moreAccurate", "More accurate", rec.moreAccurate],
    ["smaller", "Smaller", rec.smaller],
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
): string {
  const backend = model.backend;
  if (backend === "cpu") return "Runs on your processor";
  const api = { vulkan: "Vulkan", cuda: "CUDA", metal: "Metal" }[backend];
  const gpu =
    hw?.gpus.find((g) => !g.integrated && g.backends.includes(backend)) ??
    hw?.gpus.find((g) => g.backends.includes(backend));
  return gpu ? `Runs on your ${gpu.name} with ${api}` : `Runs on your graphics card with ${api}`;
}

/** Inline folder error when the model cannot fit, else null. Unknown free space is not an error. */
export function spaceError(requiredBytes: number, freeBytes: number | undefined): string | null {
  if (freeBytes === undefined || freeBytes >= requiredBytes) return null;
  return `Not enough space: this model needs ${formatWindowsSize(requiredBytes)}, the folder's drive has ${formatWindowsSize(freeBytes)} free. Choose another folder.`;
}

/** Download size in the same units as the folder's free space. */
export function downloadSizeLabel(bytes: number): string {
  return formatWindowsSize(bytes);
}
