import { translate, type Language } from "@/i18n";
import type { AiProviderInfo, AiProviderInput } from "@/lib/ipc/commands";

export interface AiForm {
  id?: string;
  kind: AiProviderInput["kind"];
  displayName: string;
  baseUrl: string;
  cleanupModel: string;
  generalModel: string;
  apiKey: string;
}

/** API_CONTRACTS §3.2 defaults; editable. */
export function claudeForm(): AiForm {
  return {
    kind: "anthropic",
    displayName: "Claude",
    baseUrl: "",
    cleanupModel: "claude-haiku-5-5",
    generalModel: "claude-sonnet-5-5",
    apiKey: "",
  };
}

export function aiFormFrom(p: AiProviderInfo): AiForm {
  return {
    id: p.id,
    kind: p.kind,
    displayName: p.displayName,
    baseUrl: p.baseUrl ?? "",
    cleanupModel: p.cleanupModel,
    generalModel: p.generalModel,
    apiKey: "",
  };
}

export function aiFormError(f: AiForm, lang: Language = "en"): string | null {
  if (!f.cleanupModel.trim() || !f.generalModel.trim()) {
    return translate(lang, "settings.ai.formModelsRequired");
  }
  if (f.kind === "openai_compatible_chat" && !/^https?:\/\/\S+$/i.test(f.baseUrl.trim())) {
    return translate(lang, "settings.ai.formAddressRequired");
  }
  if (f.kind === "anthropic" && !f.id && !f.apiKey.trim()) {
    return translate(lang, "settings.ai.formKeyRequired");
  }
  return null;
}

/** What is sent; the key only when typed. */
export function toAiInput(f: AiForm): AiProviderInput {
  return {
    ...(f.id ? { id: f.id } : {}),
    kind: f.kind,
    displayName: f.displayName.trim(),
    ...(f.kind === "openai_compatible_chat" ? { baseUrl: f.baseUrl.trim() } : {}),
    cleanupModel: f.cleanupModel.trim(),
    generalModel: f.generalModel.trim(),
    ...(f.apiKey.trim() ? { apiKey: f.apiKey.trim() } : {}),
  };
}

/** UI_SPEC S15: warn when polish would send dictations online (or can't run). */
export function polishWarning(
  p: AiProviderInfo | undefined,
  localOnly: boolean,
  lang: Language = "en",
): string | null {
  if (!p || p.location !== "cloud") return null;
  if (localOnly) return translate(lang, "settings.ai.polishLocalOnly");
  return translate(lang, "settings.ai.polishSent", {
    name: p.kind === "anthropic" ? "Anthropic" : p.displayName,
  });
}
