import { listen } from "@tauri-apps/api/event";
import type { AiCompleted } from "@/lib/ipc/generated/AiCompleted";
import type { AiDelta } from "@/lib/ipc/generated/AiDelta";
import type { AiFailed } from "@/lib/ipc/generated/AiFailed";
import type { OllamaProgress } from "@/lib/ipc/generated/OllamaProgress";
import type { Notice } from "@/lib/ipc/generated/Notice";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";
import type { AudioLevel } from "@/lib/ipc/generated/AudioLevel";
import type { CaptureState } from "@/lib/ipc/generated/CaptureState";
import type { ModelDownloadProgress } from "@/lib/ipc/generated/ModelDownloadProgress";
import type { InsertionResultEvent } from "@/lib/ipc/generated/InsertionResultEvent";
import type { TranscriptCompleted } from "@/lib/ipc/generated/TranscriptCompleted";
import type { TranscriptFinal } from "@/lib/ipc/generated/TranscriptFinal";

export interface EventMap {
  capture_state_changed: CaptureState;
  audio_level: AudioLevel;
  insertion_result: InsertionResultEvent;
  transcript_completed: TranscriptCompleted;
  transcript_final: TranscriptFinal;
  /** Short message for the user (polish skipped or timed out…). */
  notice: Notice;
  ai_delta: AiDelta;
  ai_completed: AiCompleted;
  ai_failed: AiFailed;
  /** Saved settings changed (Settings pages or the tray). */
  settings_changed: AppSettings;
  /** Byte progress while a model downloads. */
  model_download_progress: ModelDownloadProgress;
  /** Every other download state (checking space, verifying, ready, failed…). */
  model_download_state: ModelDownloadProgress;
  /** Pieces transcribed while importing an audio file (T-106). */
  import_progress: { done: number; total: number };
  /** A newer signed release exists (start-up check, T-117). */
  /** A note finished: open it (payload: note id). */
  open_note: string;
  /** Ollama installer download / install steps. */
  ollama_install_progress: OllamaProgress;
  /** Ollama model download progress. */
  ollama_pull_progress: OllamaProgress;
  /** The cursor entered/left the overlay mini bar. */
  overlay_hover: boolean;
  update_available: { version: string; currentVersion: string; notes?: string | null };
}

/** Subscribe to a backend event; resolves to the unlisten function. */
export function onEvent<K extends keyof EventMap>(
  name: K,
  handler: (payload: EventMap[K]) => void,
): Promise<() => void> {
  return listen<EventMap[K]>(name, (event) => handler(event.payload));
}
