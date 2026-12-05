import type { DeepPartial, Messages } from "../en";

/** Hindi text for: importAudio, downloadConfirm, errors. English until translated (T-116). */
export const hi10 = {
  importAudio: {
    button: "Import audio…",
    filterName: "Audio",
    imported: "Audio imported into a new note.",
    transcribing: "Transcribing {done} of {total}…",
    reading: "Reading the file…",
    progress: "Import progress",
  },
  downloadConfirm: {
    title: "Download {name}?",
    description: "SayAI downloads the model once; after that it works offline.",
    size: "Size",
    folder: "Folder",
    source: "Source",
    unknown: "Unknown",
    license: "License",
    checksum: "Checksum",
    verified: "Verified after download (SHA-256)",
    noChecksum: "No published checksum",
  },
  errors: {
    generic: "Something went wrong.",
    genericShort: "Something went wrong",
    fix: {
      audio: "Open Audio settings",
      models: "Open Models",
      speech: "Open Speech settings",
      privacy: "Open Privacy settings",
      ai: "Open AI settings",
    },
    MIC_PERMISSION_DENIED: {
      short: "Microphone blocked by Windows",
      text: "Windows is blocking the microphone. Allow microphone access for desktop apps in Windows Settings → Privacy → Microphone.",
    },
    INPUT_DEVICE_UNAVAILABLE: {
      short: "Microphone disconnected",
      text: "Your microphone was disconnected. Plug it back in or choose another one in Settings → Audio.",
    },
    AUDIO_STREAM_FAILED: {
      short: "Microphone stopped",
      text: "The microphone stopped sending sound. Try again, or choose another microphone in Settings → Audio.",
    },
    AUDIO_BUFFER_OVERFLOW: {
      short: "Recording fell behind",
      text: "Recording fell behind and stopped. Close heavy apps and try again.",
    },
    CAPTURE_ALREADY_ACTIVE: {
      short: "Already recording",
      text: "A recording is already running. Finish it first.",
    },
    CAPTURE_TOO_SHORT: {
      short: "Too short",
      text: "That was too short to transcribe. Hold the hotkey a little longer.",
    },
    MODEL_NOT_INSTALLED: {
      short: "No speech model yet",
      text: "No speech model is installed yet. Download one in Models.",
    },
    MODEL_INCOMPATIBLE: {
      short: "Model can't run here",
      text: "This model can't run on this computer. Choose another one in Models.",
    },
    MODEL_LOAD_FAILED: {
      short: "Model failed to load",
      text: "The speech model couldn't be loaded. Try again, or pick a smaller model in Models.",
    },
    MODEL_FILE_MISSING: {
      short: "Model file missing",
      text: "The model file is missing. Download it again in Models.",
    },
    INSUFFICIENT_DISK_SPACE: {
      short: "Not enough space",
      text: "There isn't enough free space. Free some up or choose another folder in Models.",
    },
    MODEL_ROOT_NOT_WRITABLE: {
      short: "Folder not writable",
      text: "SayAI can't write to that folder. Choose another folder.",
    },
    INVALID_PATH: {
      short: "Can't use that location",
      text: "That location can't be used. Choose another folder or file name.",
    },
    MODEL_DOWNLOAD_FAILED: {
      short: "Download failed",
      text: "The download failed. Check your connection and resume it in Models.",
    },
    MODEL_CHECKSUM_MISMATCH: {
      short: "Download damaged",
      text: "The downloaded file is damaged, so it was removed. Download it again.",
    },
    CATALOGUE_INVALID: {
      short: "Model list damaged",
      text: "The model list in this version of SayAI is damaged. Reinstall SayAI.",
    },
  },
} satisfies DeepPartial<Messages>;
