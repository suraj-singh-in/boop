import type { DeepPartial, Messages } from "../en";

/** Hindi text for: errors, micCheck. English until translated (T-116). */
export const hi11 = {
  errors: {
    SETTINGS_INVALID: {
      short: "Setting not saved",
      text: "That setting can't be saved. Check the value and try again.",
    },
    DOWNLOAD_CANCELLED: {
      short: "Download cancelled",
      text: "The download was cancelled. You can resume it.",
    },
    DOWNLOAD_INTERRUPTED: {
      short: "Download interrupted",
      text: "The download was interrupted. Resume it when you are back online.",
    },
    INVALID_EXPORT: {
      short: "Export failed",
      text: "That export couldn't be written. Choose another format or location.",
    },
    CLOUD_DISCLOSURE_REQUIRED: {
      short: "Confirm online provider",
      text: "Confirm what is sent to this online provider in Settings → Speech before using it.",
    },
    STT_PROVIDER_TIMEOUT: {
      short: "Provider too slow",
      text: "The online provider took too long. Try again, or switch to Whisper on this computer.",
    },
    STT_PROVIDER_UNAVAILABLE: {
      short: "Provider offline",
      text: "The online provider can't be reached. Check your connection or switch to Whisper on this computer.",
    },
    STT_PROVIDER_REJECTED: {
      short: "Provider refused audio",
      text: "The online provider refused the audio. Check the model name in Settings → Speech.",
    },
    TEXT_INSERTION_BLOCKED: {
      short: "Couldn't paste here",
      text: "That app didn't accept the text. It's on the clipboard — press Ctrl+V.",
    },
    TEXT_INSERTION_SELF_FOCUSED: {
      short: "Saved to History",
      text: "SayAI was in front, so the text wasn't pasted. It's in History.",
    },
    CLOUD_PROVIDER_AUTH_FAILED: {
      short: "API key rejected",
      text: "The API key was rejected. Paste a new key in Settings.",
    },
    CLOUD_PROVIDER_RATE_LIMITED: {
      short: "Provider busy — wait",
      text: "The online provider is limiting requests. Wait a minute and try again.",
    },
    AI_PROVIDER_UNAVAILABLE: {
      short: "AI provider offline",
      text: "The AI provider can't be reached. If you use Ollama, start it, then try again.",
    },
    AI_PROVIDER_TIMEOUT: {
      short: "AI provider too slow",
      text: "The AI provider took too long. Try again or choose a smaller model.",
    },
    SECRET_STORE_UNAVAILABLE: {
      short: "Key store unavailable",
      text: "Windows Credential Manager isn't available, so the key couldn't be saved or read.",
    },
    LOCAL_ONLY_POLICY_BLOCKED: {
      short: "Blocked by Local-only",
      text: "Local-only is on, so nothing can be sent online. Turn it off in Privacy, or use Whisper on this computer.",
    },
    DB_ERROR: {
      short: "Couldn't save",
      text: "SayAI couldn't read or save its data. Try again; if it keeps happening, restart SayAI.",
    },
    INTERNAL: {
      short: "Something went wrong",
      text: "Something went wrong. Try again; if it keeps happening, restart SayAI.",
    },
  },
  micCheck: {
    listErrorTitle: "Couldn't list microphones",
    noneTitle: "No microphone found",
    noneBody: "Plug in a microphone or headset, then scan again.",
    scanAgain: "Scan again",
    windowsDefault: "Windows default",
    defaultSuffix: "{name} (default)",
    microphone: "Microphone",
    speakHint: "Speak and watch the bars move.",
    testing: "Listening for 3 seconds…",
    test: "Test for 3 seconds",
    heard: "We heard you. Your microphone is working.",
    silent:
      "We didn't hear anything. Check that the right microphone is selected and not muted, then try again.",
    tooLoud: "Your microphone is very loud. Move back a little or lower its input level.",
  },
} satisfies DeepPartial<Messages>;
