import type { ErrorCode } from "@/lib/ipc/generated/ErrorCode";
import type { SayAIError } from "@/lib/ipc/generated/SayAIError";

export interface ErrorFix {
  label: string;
  /** App route that fixes it. */
  to: string;
}

export interface ErrorCopy {
  /** A few words for the capture pill (280 px), e.g. "Microphone disconnected". */
  short: string;
  /** What happened and what to do (UI_SPEC §11), used when the backend text isn't for people. */
  text: string;
  /**
   * The backend message is written for the user for this code (it names the folder, the
   * provider, the limit…), so it is shown instead of `text` when present.
   */
  useBackendMessage: boolean;
  fix?: ErrorFix;
}

const SETTINGS_AUDIO: ErrorFix = { label: "Open Audio settings", to: "/settings/audio" };
const MODELS: ErrorFix = { label: "Open Models", to: "/models" };
const SPEECH: ErrorFix = { label: "Open Speech settings", to: "/settings/speech" };
const PRIVACY: ErrorFix = { label: "Open Privacy settings", to: "/settings/privacy" };
const AI: ErrorFix = { label: "Open AI settings", to: "/settings/ai" };

/** Every `ErrorCode` → user copy and the screen that fixes it. One table for the whole app. */
export const ERROR_COPY: Record<ErrorCode, ErrorCopy> = {
  MIC_PERMISSION_DENIED: {
    short: "Microphone blocked by Windows",
    text: "Windows is blocking the microphone. Allow microphone access for desktop apps in Windows Settings → Privacy → Microphone.",
    useBackendMessage: false,
    fix: SETTINGS_AUDIO,
  },
  INPUT_DEVICE_UNAVAILABLE: {
    short: "Microphone disconnected",
    text: "Your microphone was disconnected. Plug it back in or choose another one in Settings → Audio.",
    useBackendMessage: false,
    fix: SETTINGS_AUDIO,
  },
  AUDIO_STREAM_FAILED: {
    short: "Microphone stopped",
    text: "The microphone stopped sending sound. Try again, or choose another microphone in Settings → Audio.",
    useBackendMessage: false,
    fix: SETTINGS_AUDIO,
  },
  AUDIO_BUFFER_OVERFLOW: {
    short: "Recording fell behind",
    text: "Recording fell behind and stopped. Close heavy apps and try again.",
    useBackendMessage: false,
  },
  CAPTURE_ALREADY_ACTIVE: {
    short: "Already recording",
    text: "A recording is already running. Finish it first.",
    useBackendMessage: true,
  },
  CAPTURE_TOO_SHORT: {
    short: "Too short",
    text: "That was too short to transcribe. Hold the hotkey a little longer.",
    useBackendMessage: false,
  },
  MODEL_NOT_INSTALLED: {
    short: "No speech model yet",
    text: "No speech model is installed yet. Download one in Models.",
    useBackendMessage: false,
    fix: MODELS,
  },
  MODEL_INCOMPATIBLE: {
    short: "Model can't run here",
    text: "This model can't run on this computer. Choose another one in Models.",
    useBackendMessage: false,
    fix: MODELS,
  },
  MODEL_LOAD_FAILED: {
    short: "Model failed to load",
    text: "The speech model couldn't be loaded. Try again, or pick a smaller model in Models.",
    useBackendMessage: false,
    fix: MODELS,
  },
  MODEL_FILE_MISSING: {
    short: "Model file missing",
    text: "The model file is missing. Download it again in Models.",
    useBackendMessage: true,
    fix: MODELS,
  },
  INSUFFICIENT_DISK_SPACE: {
    short: "Not enough space",
    text: "There isn't enough free space. Free some up or choose another folder in Models.",
    useBackendMessage: true,
    fix: MODELS,
  },
  MODEL_ROOT_NOT_WRITABLE: {
    short: "Folder not writable",
    text: "SayAI can't write to that folder. Choose another folder.",
    useBackendMessage: true,
    fix: MODELS,
  },
  INVALID_PATH: {
    short: "Can't use that location",
    text: "That location can't be used. Choose another folder or file name.",
    useBackendMessage: true,
  },
  MODEL_DOWNLOAD_FAILED: {
    short: "Download failed",
    text: "The download failed. Check your connection and resume it in Models.",
    useBackendMessage: false,
    fix: MODELS,
  },
  MODEL_CHECKSUM_MISMATCH: {
    short: "Download damaged",
    text: "The downloaded file is damaged, so it was removed. Download it again.",
    useBackendMessage: false,
    fix: MODELS,
  },
  CATALOGUE_INVALID: {
    short: "Model list damaged",
    text: "The model list in this version of SayAI is damaged. Reinstall SayAI.",
    useBackendMessage: false,
  },
  SETTINGS_INVALID: {
    short: "Setting not saved",
    text: "That setting can't be saved. Check the value and try again.",
    useBackendMessage: true,
  },
  DOWNLOAD_CANCELLED: {
    short: "Download cancelled",
    text: "The download was cancelled. You can resume it.",
    useBackendMessage: false,
    fix: MODELS,
  },
  DOWNLOAD_INTERRUPTED: {
    short: "Download interrupted",
    text: "The download was interrupted. Resume it when you are back online.",
    useBackendMessage: false,
    fix: MODELS,
  },
  INVALID_EXPORT: {
    short: "Export failed",
    text: "That export couldn't be written. Choose another format or location.",
    useBackendMessage: true,
  },
  CLOUD_DISCLOSURE_REQUIRED: {
    short: "Confirm online provider",
    text: "Confirm what is sent to this online provider in Settings → Speech before using it.",
    useBackendMessage: false,
    fix: SPEECH,
  },
  STT_PROVIDER_TIMEOUT: {
    short: "Provider too slow",
    text: "The online provider took too long. Try again, or switch to Whisper on this computer.",
    useBackendMessage: false,
    fix: SPEECH,
  },
  STT_PROVIDER_UNAVAILABLE: {
    short: "Provider offline",
    text: "The online provider can't be reached. Check your connection or switch to Whisper on this computer.",
    useBackendMessage: false,
    fix: SPEECH,
  },
  STT_PROVIDER_REJECTED: {
    short: "Provider refused audio",
    text: "The online provider refused the audio. Check the model name in Settings → Speech.",
    useBackendMessage: true,
    fix: SPEECH,
  },
  TEXT_INSERTION_BLOCKED: {
    short: "Couldn't paste here",
    text: "That app didn't accept the text. It's on the clipboard — press Ctrl+V.",
    useBackendMessage: false,
  },
  TEXT_INSERTION_SELF_FOCUSED: {
    short: "Saved to History",
    text: "SayAI was in front, so the text wasn't pasted. It's in History.",
    useBackendMessage: false,
  },
  CLOUD_PROVIDER_AUTH_FAILED: {
    short: "API key rejected",
    text: "The API key was rejected. Paste a new key in Settings.",
    useBackendMessage: false,
    fix: SPEECH,
  },
  CLOUD_PROVIDER_RATE_LIMITED: {
    short: "Provider busy — wait",
    text: "The online provider is limiting requests. Wait a minute and try again.",
    useBackendMessage: false,
  },
  AI_PROVIDER_UNAVAILABLE: {
    short: "AI provider offline",
    text: "The AI provider can't be reached. If you use Ollama, start it, then try again.",
    useBackendMessage: true,
    fix: AI,
  },
  AI_PROVIDER_TIMEOUT: {
    short: "AI provider too slow",
    text: "The AI provider took too long. Try again or choose a smaller model.",
    useBackendMessage: false,
    fix: AI,
  },
  SECRET_STORE_UNAVAILABLE: {
    short: "Key store unavailable",
    text: "Windows Credential Manager isn't available, so the key couldn't be saved or read.",
    useBackendMessage: false,
  },
  LOCAL_ONLY_POLICY_BLOCKED: {
    short: "Blocked by Local-only",
    text: "Local-only is on, so nothing can be sent online. Turn it off in Privacy, or use Whisper on this computer.",
    useBackendMessage: false,
    fix: PRIVACY,
  },
  DB_ERROR: {
    short: "Couldn't save",
    text: "SayAI couldn't read or save its data. Try again; if it keeps happening, restart SayAI.",
    useBackendMessage: false,
  },
  INTERNAL: {
    short: "Something went wrong",
    text: "Something went wrong. Try again; if it keeps happening, restart SayAI.",
    useBackendMessage: false,
  },
};

/** User text for a backend error: its own message where that is written for people. */
export function copyFor(err: SayAIError): string {
  const entry = ERROR_COPY[err.code] as ErrorCopy | undefined;
  if (!entry) return err.message || "Something went wrong.";
  const own = err.message.trim();
  return entry.useBackendMessage && own ? own : entry.text;
}

/** The screen that fixes this error, if any. */
export function fixFor(err: SayAIError): ErrorFix | undefined {
  return (ERROR_COPY[err.code] as ErrorCopy | undefined)?.fix;
}

/** A few words for the capture pill. */
export function shortFor(err: SayAIError): string {
  return (ERROR_COPY[err.code] as ErrorCopy | undefined)?.short ?? "Something went wrong";
}
