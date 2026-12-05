import { useCallback, useEffect, useReducer, useState } from "react";
import { cancelTextAction, runTextAction, type RunTextActionArgs } from "@/lib/ipc/commands";
import { SayAIErrorException } from "@/lib/ipc/errors";
import { onEvent } from "@/lib/ipc/events";
import { translate } from "@/i18n";
import { useAppStore } from "@/app/store";
import type { SayAIError } from "@/lib/ipc/generated/SayAIError";
import { applyRunEvent, type RunEvent, type RunMap, type RunState } from "./aiRun";

export interface AiAction {
  /** Current request's output, or null before the first run / after reset. */
  current: RunState | null;
  running: boolean;
  /** Error starting the request (policy, disclosure, validation). */
  startError: SayAIError | null;
  run: (args: RunTextActionArgs) => void;
  cancel: () => void;
  reset: () => void;
}

function toError(e: unknown): SayAIError {
  if (e instanceof SayAIErrorException) return e.error;
  return {
    code: "INTERNAL",
    message:
      e instanceof Error ? e.message : translate(useAppStore.getState().language, "errors.generic"),
    retryable: false,
    details: {},
  };
}

/** One AI action at a time, streamed from `ai_delta` / `ai_completed` / `ai_failed`. */
export function useAiAction(): AiAction {
  const [runs, dispatch] = useReducer(applyRunEvent, {} as RunMap);
  const [requestId, setRequestId] = useState<string | null>(null);
  const [starting, setStarting] = useState(false);
  const [startError, setStartError] = useState<SayAIError | null>(null);

  useEffect(() => {
    const send = (e: RunEvent) => dispatch(e);
    const offs = [
      onEvent("ai_delta", (ev) => send({ type: "delta", ev })),
      onEvent("ai_completed", (ev) => send({ type: "completed", ev })),
      onEvent("ai_failed", (ev) => send({ type: "failed", ev })),
    ];
    return () => {
      for (const off of offs) void off.then((f) => f()).catch(() => undefined);
    };
  }, []);

  const current = requestId ? (runs[requestId] ?? { text: "", done: false }) : null;
  const running = starting || (current !== null && !current.done);

  const run = useCallback((args: RunTextActionArgs) => {
    setStartError(null);
    setRequestId(null);
    setStarting(true);
    runTextAction(args).then(
      (id) => {
        setRequestId(id);
        setStarting(false);
      },
      (e: unknown) => {
        setStartError(toError(e));
        setStarting(false);
      },
    );
  }, []);

  const cancel = useCallback(() => {
    if (requestId) void cancelTextAction(requestId).catch(() => undefined);
    setRequestId(null);
  }, [requestId]);

  const reset = useCallback(() => {
    setRequestId(null);
    setStartError(null);
  }, []);

  return { current, running, startError, run, cancel, reset };
}
