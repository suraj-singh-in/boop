import { invoke } from "@tauri-apps/api/core";
import type { CaptureMode } from "@/lib/ipc/generated/CaptureMode";
import type { CaptureState } from "@/lib/ipc/generated/CaptureState";
import { SayAIErrorException, toSayAIError } from "@/lib/ipc/errors";

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new SayAIErrorException(toSayAIError(e));
  }
}

export function startCapture(mode: CaptureMode): Promise<{ sessionId: string }> {
  return call("start_capture", { args: { mode } });
}

export function stopCapture(): Promise<void> {
  return call("stop_capture");
}

export function cancelCapture(): Promise<void> {
  return call("cancel_capture");
}

export function getCaptureState(): Promise<CaptureState> {
  return call("get_capture_state");
}
