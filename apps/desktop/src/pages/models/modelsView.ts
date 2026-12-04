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

/** Name from the catalogue, or the id for a model the catalogue no longer lists. */
export function modelName(id: string, catalogue: CatalogueEntry[] | undefined): string {
  return catalogue?.find((e) => e.id === id)?.displayName ?? id;
}
