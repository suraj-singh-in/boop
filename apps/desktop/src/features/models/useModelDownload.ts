import { useCallback, useEffect, useReducer, useRef } from "react";
import { cancelModelDownload, downloadModel } from "@/lib/ipc/commands";
import { SayAIErrorException } from "@/lib/ipc/errors";
import { onEvent } from "@/lib/ipc/events";
import { downloadReducer, initialDownload, type DownloadView } from "./downloadState";

export interface ModelDownload {
  view: DownloadView;
  /** Starts (or resumes) downloading a catalogue model. */
  start: (artifactId: string) => void;
  cancel: () => void;
  reset: () => void;
}

/** One model download driven by `download_model` and the `model_download_*` events. */
export function useModelDownload(): ModelDownload {
  const [view, dispatch] = useReducer(downloadReducer, initialDownload);
  const viewRef = useRef(view);
  useEffect(() => {
    viewRef.current = view;
  }, [view]);

  useEffect(() => {
    const offs = [
      onEvent("model_download_progress", (progress) => dispatch({ type: "event", progress })),
      onEvent("model_download_state", (progress) => dispatch({ type: "event", progress })),
    ];
    return () => {
      for (const off of offs) void off.then((f) => f()).catch(() => undefined);
    };
  }, []);

  const start = useCallback((artifactId: string) => {
    dispatch({ type: "start", artifactId });
    downloadModel(artifactId).then(
      (jobId) => dispatch({ type: "started", artifactId, jobId }),
      (e: unknown) =>
        dispatch({
          type: "start_failed",
          artifactId,
          message: e instanceof Error ? e.message : "The download could not start.",
          retryable: e instanceof SayAIErrorException ? e.retryable : true,
        }),
    );
  }, []);

  const cancel = useCallback(() => {
    const v = viewRef.current;
    void cancelModelDownload(v.phase === "active" ? v.jobId : undefined).catch(() => undefined);
  }, []);

  const reset = useCallback(() => dispatch({ type: "reset" }), []);

  return { view, start, cancel, reset };
}
