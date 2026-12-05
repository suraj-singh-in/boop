import { translate, type Language } from "@/i18n";
import type { SpeechProviderInfo, SpeechProviderInput } from "@/lib/ipc/commands";

export type PresetId = SpeechProviderInput["preset"];

export interface PresetInfo {
  id: PresetId;
  label: string;
  /** Empty for Custom: the user types it. */
  baseUrl: string;
  model: string;
  /** Shown in the D1 disclosure; the user opens it themselves. */
  privacyUrl: string | null;
}

/** Mirrors `sayai_stt::openai_compat::PRESETS` (the backend fills these in when left empty). */
export const PRESETS: PresetInfo[] = [
  {
    id: "groq",
    label: "Groq",
    baseUrl: "https://api.groq.com/openai/v1",
    model: "whisper-large-v3-turbo",
    privacyUrl: "https://groq.com/privacy-policy/",
  },
  {
    id: "openai",
    label: "OpenAI",
    baseUrl: "https://api.openai.com/v1",
    model: "whisper-1",
    privacyUrl: "https://openai.com/policies/privacy-policy/",
  },
  { id: "custom", label: "Custom (OpenAI-compatible)", baseUrl: "", model: "", privacyUrl: null },
];

export function presetInfo(id: string | null | undefined): PresetInfo {
  return PRESETS.find((p) => p.id === id) ?? (PRESETS[2] as PresetInfo);
}

export type ProviderStatus = "ready" | "needs_key" | "needs_confirmation";

export function providerStatus(p: SpeechProviderInfo): ProviderStatus {
  if (p.location === "local") return "ready";
  if (!p.hasKey) return "needs_key";
  if (!p.disclosureAccepted) return "needs_confirmation";
  return "ready";
}

const STATUS_KEYS = {
  ready: "settings.speech.statusReady",
  needs_key: "settings.speech.statusNeedsKey",
  needs_confirmation: "settings.speech.statusNeedsOk",
} as const;

export function statusLabel(status: ProviderStatus, lang: Language = "en"): string {
  return translate(lang, STATUS_KEYS[status]);
}

export const STATUS_LABEL: Record<ProviderStatus, string> = {
  ready: statusLabel("ready"),
  needs_key: statusLabel("needs_key"),
  needs_confirmation: statusLabel("needs_confirmation"),
};

/** Service name for a preset; only Custom needs words. */
export function presetLabel(id: string | null | undefined, lang: Language = "en"): string {
  const p = presetInfo(id);
  return p.id === "custom" ? translate(lang, "settings.speech.customPreset") : p.label;
}

/** Host of a base URL for the disclosure ("api.groq.com"), or the text itself if unparsable. */
export function hostOf(url: string | null | undefined): string {
  if (!url) return "";
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

export interface ProviderForm {
  id?: string;
  preset: PresetId;
  displayName: string;
  baseUrl: string;
  model: string;
  apiKey: string;
}

export function emptyForm(preset: PresetId = "groq"): ProviderForm {
  const p = presetInfo(preset);
  return {
    preset,
    displayName: p.id === "custom" ? "" : p.label,
    baseUrl: p.baseUrl,
    model: p.model,
    apiKey: "",
  };
}

export function formFrom(p: SpeechProviderInfo): ProviderForm {
  const preset = presetInfo(p.preset).id;
  return {
    id: p.id,
    preset,
    displayName: p.displayName,
    baseUrl: p.baseUrl ?? "",
    model: p.model ?? "",
    apiKey: "",
  };
}

/** First problem with the form, or null. A new provider needs a key; an edit may keep it. */
export function formError(f: ProviderForm, lang: Language = "en"): string | null {
  if (!f.displayName.trim()) return translate(lang, "settings.speech.formNameRequired");
  if (f.preset === "custom") {
    if (!/^https?:\/\/\S+$/i.test(f.baseUrl.trim()))
      return translate(lang, "settings.speech.formUrlRequired");
    if (!f.model.trim()) return translate(lang, "settings.speech.formModelRequired");
  }
  if (!f.id && !f.apiKey.trim()) return translate(lang, "settings.speech.formKeyRequired");
  return null;
}

/** What is sent to the backend. The key is sent only when typed (empty keeps the stored one). */
export function toInput(f: ProviderForm): SpeechProviderInput {
  const custom = f.preset === "custom";
  return {
    ...(f.id ? { id: f.id } : {}),
    preset: f.preset,
    displayName: f.displayName.trim(),
    ...(custom ? { baseUrl: f.baseUrl.trim() } : {}),
    model: f.model.trim(),
    ...(f.apiKey.trim() ? { apiKey: f.apiKey.trim() } : {}),
  };
}
