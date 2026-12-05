import { useAppStore } from "@/app/store";
import { en } from "@/i18n/en";
import { translate, type DottedKey } from "@/i18n";
import type { ErrorCode } from "@/lib/ipc/generated/ErrorCode";
import type { SayAIError } from "@/lib/ipc/generated/SayAIError";

export interface ErrorFix {
  label: string;
  /** App route that fixes it. */
  to: string;
}

export interface ErrorCopy {
  /** A few words for the capture pill (280 px), e.g. "Microphone disconnected". English. */
  short: string;
  /** What happened and what to do (UI_SPEC §11), used when the backend text isn't for people. English. */
  text: string;
  /**
   * The backend message is written for the user for this code (it names the folder, the
   * provider, the limit…), so it is shown instead of `text` when present.
   */
  useBackendMessage: boolean;
  /** The capture pill shows the backend message instead of `short` (it says what to do). */
  shortFromBackend?: boolean;
  fix?: ErrorFix;
}

interface FixMeta {
  labelKey: DottedKey;
  /** English label (also the `ERROR_COPY` value). */
  label: string;
  to: string;
}

const SETTINGS_AUDIO: FixMeta = {
  labelKey: "errors.fix.audio",
  label: en.errors.fix.audio,
  to: "/settings/audio",
};
const MODELS: FixMeta = {
  labelKey: "errors.fix.models",
  label: en.errors.fix.models,
  to: "/models",
};
const SPEECH: FixMeta = {
  labelKey: "errors.fix.speech",
  label: en.errors.fix.speech,
  to: "/settings/speech",
};
const PRIVACY: FixMeta = {
  labelKey: "errors.fix.privacy",
  label: en.errors.fix.privacy,
  to: "/settings/privacy",
};
const AI: FixMeta = { labelKey: "errors.fix.ai", label: en.errors.fix.ai, to: "/settings/ai" };

type CodeKey = Exclude<keyof typeof en.errors, "fix" | "generic" | "genericShort">;

/** Per code: whether the backend message is shown, and which screen fixes it. The words live in `en.errors`. */
const META: Record<
  CodeKey,
  { useBackendMessage: boolean; shortFromBackend?: boolean; fix?: FixMeta }
> = {
  MIC_PERMISSION_DENIED: { useBackendMessage: false, fix: SETTINGS_AUDIO },
  INPUT_DEVICE_UNAVAILABLE: { useBackendMessage: false, fix: SETTINGS_AUDIO },
  AUDIO_STREAM_FAILED: { useBackendMessage: false, fix: SETTINGS_AUDIO },
  AUDIO_BUFFER_OVERFLOW: { useBackendMessage: false },
  CAPTURE_ALREADY_ACTIVE: { useBackendMessage: true },
  CAPTURE_TOO_SHORT: { useBackendMessage: false },
  MODEL_NOT_INSTALLED: { useBackendMessage: false, fix: MODELS },
  MODEL_INCOMPATIBLE: { useBackendMessage: false, fix: MODELS },
  MODEL_LOAD_FAILED: { useBackendMessage: false, fix: MODELS },
  MODEL_FILE_MISSING: { useBackendMessage: true, fix: MODELS },
  INSUFFICIENT_DISK_SPACE: { useBackendMessage: true, fix: MODELS },
  MODEL_ROOT_NOT_WRITABLE: { useBackendMessage: true, fix: MODELS },
  INVALID_PATH: { useBackendMessage: true },
  MODEL_DOWNLOAD_FAILED: { useBackendMessage: false, fix: MODELS },
  MODEL_CHECKSUM_MISMATCH: { useBackendMessage: false, fix: MODELS },
  CATALOGUE_INVALID: { useBackendMessage: false },
  SETTINGS_INVALID: { useBackendMessage: true },
  DOWNLOAD_CANCELLED: { useBackendMessage: false, fix: MODELS },
  DOWNLOAD_INTERRUPTED: { useBackendMessage: false, fix: MODELS },
  INVALID_EXPORT: { useBackendMessage: true },
  CLOUD_DISCLOSURE_REQUIRED: { useBackendMessage: false, fix: SPEECH },
  STT_PROVIDER_TIMEOUT: { useBackendMessage: false, fix: SPEECH },
  STT_PROVIDER_UNAVAILABLE: { useBackendMessage: false, fix: SPEECH },
  STT_PROVIDER_REJECTED: { useBackendMessage: true, fix: SPEECH },
  TEXT_INSERTION_BLOCKED: { useBackendMessage: false },
  TEXT_INSERTION_SELF_FOCUSED: { useBackendMessage: false },
  CLOUD_PROVIDER_AUTH_FAILED: { useBackendMessage: false, fix: SPEECH },
  CLOUD_PROVIDER_RATE_LIMITED: { useBackendMessage: false },
  AI_PROVIDER_UNAVAILABLE: { useBackendMessage: true, fix: AI },
  AI_PROVIDER_TIMEOUT: { useBackendMessage: false, fix: AI },
  SECRET_STORE_UNAVAILABLE: { useBackendMessage: false },
  LOCAL_ONLY_POLICY_BLOCKED: { useBackendMessage: false, fix: PRIVACY },
  VOICE_COMMAND_FAILED: { useBackendMessage: true, shortFromBackend: true },
  DB_ERROR: { useBackendMessage: false },
  INTERNAL: { useBackendMessage: false },
};

/** Every `ErrorCode` → English user copy and the screen that fixes it. One table for the whole app. */
export const ERROR_COPY: Record<ErrorCode, ErrorCopy> = Object.fromEntries(
  (Object.keys(META) as CodeKey[]).map((code) => {
    const meta = META[code];
    const copy: ErrorCopy = {
      short: en.errors[code].short,
      text: en.errors[code].text,
      useBackendMessage: meta.useBackendMessage,
      ...(meta.shortFromBackend ? { shortFromBackend: true } : {}),
      ...(meta.fix ? { fix: { label: meta.fix.label, to: meta.fix.to } } : {}),
    };
    return [code, copy];
  }),
) as Record<ErrorCode, ErrorCopy>;

const known = (code: string): code is CodeKey => Object.prototype.hasOwnProperty.call(META, code);

const lang = () => useAppStore.getState().language;

/** User text for a backend error: its own message where that is written for people. */
export function copyFor(err: SayAIError): string {
  if (!known(err.code)) return err.message || translate(lang(), "errors.generic");
  const own = err.message.trim();
  if (META[err.code].useBackendMessage && own) return own;
  return translate(lang(), `errors.${err.code}.text` as DottedKey);
}

/** The screen that fixes this error, if any. */
export function fixFor(err: SayAIError): ErrorFix | undefined {
  if (!known(err.code)) return undefined;
  const fix = META[err.code].fix;
  return fix ? { label: translate(lang(), fix.labelKey), to: fix.to } : undefined;
}

/** A few words for the capture pill. */
export function shortFor(err: SayAIError): string {
  if (!known(err.code)) return translate(lang(), "errors.genericShort");
  if (META[err.code].shortFromBackend && err.message.trim()) return err.message.trim();
  return translate(lang(), `errors.${err.code}.short` as DottedKey);
}
