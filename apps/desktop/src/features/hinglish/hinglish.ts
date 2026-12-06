import { useQuery } from "@tanstack/react-query";
import { SETTINGS_QUERY_KEY } from "@/app/queryKeys";
import { MODEL_KEYS } from "@/features/models/modelKeys";
import { getModelCatalogue, getSettings, listInstalledModels } from "@/lib/ipc/commands";
import type { CatalogueEntry } from "@/lib/ipc/generated/CatalogueEntry";
import type { InstalledModel } from "@/lib/ipc/generated/InstalledModel";

/** Language setting value for Hindi-English speech. */
export const HINGLISH = "hinglish";
/** Id of the built-in local speech provider; any other provider is an online one. */
export const LOCAL_SPEECH_PROVIDER = "whisper-local";

/** The catalogue model made for Hinglish (found by its languages, never by id). */
export function hinglishEntry(catalogue: CatalogueEntry[] | undefined): CatalogueEntry | undefined {
  return catalogue?.find((e) => e.languages.includes(HINGLISH));
}

/** True when an installed model in the catalogue lists Hinglish. */
export function hinglishInstalled(
  catalogue: CatalogueEntry[],
  installed: InstalledModel[],
): boolean {
  const ids = new Set(catalogue.filter((e) => e.languages.includes(HINGLISH)).map((e) => e.id));
  return installed.some((m) => m.status === "installed" && ids.has(m.artifactId));
}

export interface HinglishState {
  language: string | undefined;
  entry: CatalogueEntry | undefined;
  /** Hinglish is chosen, the local provider is active, and no Hinglish model is installed. */
  missing: boolean;
}

/** What the Hinglish offer and hint need, from the cached settings, catalogue and installed list. */
export function useHinglishState(): HinglishState {
  const settings = useQuery({ queryKey: SETTINGS_QUERY_KEY, queryFn: getSettings });
  const catalogue = useQuery({ queryKey: MODEL_KEYS.catalogue, queryFn: getModelCatalogue });
  const installed = useQuery({ queryKey: MODEL_KEYS.installed, queryFn: listInstalledModels });
  const language = settings.data?.language;
  const entry = hinglishEntry(catalogue.data);
  const missing =
    !!settings.data &&
    !!catalogue.data &&
    !!installed.data &&
    !!entry &&
    language === HINGLISH &&
    settings.data.activeSpeechProviderId === LOCAL_SPEECH_PROVIDER &&
    !hinglishInstalled(catalogue.data, installed.data);
  return { language, entry, missing };
}
