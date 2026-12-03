import { listen } from "@tauri-apps/api/event";
import type { AudioLevel } from "@/lib/ipc/generated/AudioLevel";
import type { CaptureState } from "@/lib/ipc/generated/CaptureState";
import type { InsertionResultEvent } from "@/lib/ipc/generated/InsertionResultEvent";
import type { TranscriptCompleted } from "@/lib/ipc/generated/TranscriptCompleted";
import type { TranscriptFinal } from "@/lib/ipc/generated/TranscriptFinal";

export interface EventMap {
  capture_state_changed: CaptureState;
  audio_level: AudioLevel;
  insertion_result: InsertionResultEvent;
  transcript_completed: TranscriptCompleted;
  transcript_final: TranscriptFinal;
}

/** Subscribe to a backend event; resolves to the unlisten function. */
export function onEvent<K extends keyof EventMap>(
  name: K,
  handler: (payload: EventMap[K]) => void,
): Promise<() => void> {
  return listen<EventMap[K]>(name, (event) => handler(event.payload));
}
