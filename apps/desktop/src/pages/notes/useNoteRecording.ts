import { useCallback, useEffect, useRef, useState } from "react";
import {
  getCaptureState,
  pauseCapture,
  resumeCapture,
  startCapture,
  stopCapture,
} from "@/lib/ipc/commands";
import { useAppStore } from "@/app/store";
import { translate } from "@/i18n";
import { errorMessage } from "@/lib/ipc/errors";
import type { CaptureState } from "@/lib/ipc/generated/CaptureState";
import type { CaptureStatus } from "@/lib/ipc/generated/CaptureStatus";
import type { ProcessingLocation } from "@/lib/ipc/generated/ProcessingLocation";
import type { TranscriptSegment } from "@/lib/ipc/generated/TranscriptSegment";
import { onEvent } from "@/lib/ipc/events";

export type RecorderPhase = "idle" | "starting" | "recording" | "paused" | "finishing";

export function phaseOf(status: CaptureStatus): RecorderPhase {
  switch (status) {
    case "starting":
      return "starting";
    case "capturing":
      return "recording";
    case "paused":
      return "paused";
    case "finalizing":
    case "processing":
    case "inserting":
      return "finishing";
    default:
      return "idle";
  }
}

/** Adds a streamed segment, keeping sequence order and ignoring repeats. */
export function mergeSegment(list: TranscriptSegment[], s: TranscriptSegment): TranscriptSegment[] {
  if (list.some((x) => x.id === s.id || x.sequence === s.sequence)) return list;
  return [...list, s].sort((a, b) => a.sequence - b.sequence);
}

export interface NoteRecording {
  phase: RecorderPhase;
  sessionId: string | null;
  segments: TranscriptSegment[];
  elapsedMs: number;
  location: ProcessingLocation | null;
  error: string | null;
  start: () => void;
  pause: () => void;
  resume: () => void;
  stop: () => void;
}

/**
 * A note recording for one open note: start/pause/resume/stop and the live segments
 * (`transcript_final`) and state (`capture_state_changed`) of that session only.
 */
export function useNoteRecording(noteId: string, onFinished: () => void): NoteRecording {
  const [sessionId, setSessionId] = useState<string | null>(null);
  const [state, setState] = useState<CaptureState | null>(null);
  const [segments, setSegments] = useState<TranscriptSegment[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [elapsedMs, setElapsedMs] = useState(0);
  const sessionRef = useRef<string | null>(null);
  const stateAt = useRef(0);
  const finished = useRef(onFinished);
  useEffect(() => {
    finished.current = onFinished;
  }, [onFinished]);

  useEffect(() => {
    const offs = [
      onEvent("capture_state_changed", (s) => {
        if (!s.sessionId || s.sessionId !== sessionRef.current) return;
        stateAt.current = Date.now();
        setState(s);
        setElapsedMs(s.elapsedMs ?? 0);
        if (s.status === "failed")
          setError(
            s.error?.message ??
              translate(useAppStore.getState().language, "noteEditor.recordingFailed"),
          );
        if (s.status === "completed" || s.status === "cancelled" || s.status === "failed") {
          sessionRef.current = null;
          setSessionId(null);
          if (s.status === "completed") finished.current();
        }
      }),
      onEvent("transcript_final", (t) => {
        if (t.sessionId !== sessionRef.current) return;
        setSegments((list) => mergeSegment(list, t.segment));
      }),
    ];
    return () => {
      for (const off of offs) void off.then((f) => f()).catch(() => undefined);
    };
  }, []);

  const phase: RecorderPhase = sessionId ? (state ? phaseOf(state.status) : "starting") : "idle";

  // Keep the clock moving between backend updates while recording.
  const base = state?.elapsedMs ?? 0;
  useEffect(() => {
    if (phase !== "recording") return;
    const id = setInterval(() => setElapsedMs(base + (Date.now() - stateAt.current)), 1000);
    return () => clearInterval(id);
  }, [phase, base]);

  const start = useCallback(() => {
    setError(null);
    setSegments([]);
    setState(null);
    setElapsedMs(0);
    startCapture("note", noteId).then(
      ({ sessionId: id }) => {
        sessionRef.current = id;
        setSessionId(id);
        // State events sent before we knew the id were ignored; catch up once.
        void getCaptureState()
          .then((s) => {
            if (s.sessionId === id && sessionRef.current === id) {
              stateAt.current = Date.now();
              setState((prev) => prev ?? s);
              setElapsedMs((prev) => prev || (s.elapsedMs ?? 0));
            }
          })
          .catch(() => undefined);
      },
      (e: unknown) => setError(errorMessage(e)),
    );
  }, [noteId]);

  const run = (f: () => Promise<void>) => () =>
    void f().catch((e: unknown) => setError(errorMessage(e)));

  return {
    phase,
    sessionId,
    segments,
    elapsedMs,
    location: state?.processingLocation ?? null,
    error,
    start,
    pause: run(pauseCapture),
    resume: run(resumeCapture),
    stop: run(stopCapture),
  };
}
