import { invoke } from "@tauri-apps/api/core";
import type { CaptureMode } from "@/lib/ipc/generated/CaptureMode";
import type { CaptureState } from "@/lib/ipc/generated/CaptureState";
import type { HardwareProfile } from "@/lib/ipc/generated/HardwareProfile";
import type { InputDeviceInfo } from "@/lib/ipc/generated/InputDeviceInfo";
import type { InstalledModel } from "@/lib/ipc/generated/InstalledModel";
import type { ModelRootInfo } from "@/lib/ipc/generated/ModelRootInfo";
import type { Recommendation } from "@/lib/ipc/generated/Recommendation";
import type { RecommendationRequest } from "@/lib/ipc/generated/RecommendationRequest";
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

export function listInputDevices(): Promise<InputDeviceInfo[]> {
  return call("list_input_devices");
}

/** `null` follows the OS default microphone. */
export function setInputDevice(deviceId: string | null): Promise<void> {
  return call("set_input_device", { deviceId });
}

/** Streams `audio_level` events from the selected microphone; nothing is recorded. */
export function startMicTest(): Promise<void> {
  return call("start_mic_test");
}

export function stopMicTest(): Promise<void> {
  return call("stop_mic_test");
}

/** Cached hardware profile ("Your computer"); scans on first call. */
export function getHardwareProfile(): Promise<HardwareProfile> {
  return call("get_hardware_profile");
}

/** "Scan again": re-probes and refreshes the cache. */
export function rescanHardware(): Promise<HardwareProfile> {
  return call("rescan_hardware");
}

/** Recommended models for this computer (hardware profile + catalogue + benchmarks). */
export function getModelRecommendations(request: RecommendationRequest): Promise<Recommendation> {
  return call("get_model_recommendations", { request });
}

/** The shipped model catalogue. Not exported to TS by sayai-core yet, so it is untyped. */
export function getModelCatalogue(): Promise<unknown> {
  return call("get_model_catalogue");
}

/** Current and suggested model folder, with free space where models go now. */
export function getModelRoot(): Promise<ModelRootInfo> {
  return call("get_model_root");
}

/** Use another folder for future downloads (checked: absolute, a folder, writable). */
export function setModelRoot(path: string): Promise<ModelRootInfo> {
  return call("set_model_root", { path });
}

/** Starts a model download into the model folder; returns the job id. Watch events. */
export function downloadModel(artifactId: string): Promise<string> {
  return call("download_model", { artifactId });
}

/** Cancels the running download (or the given job). */
export function cancelModelDownload(jobId?: string): Promise<void> {
  return call("cancel_model_download", { jobId: jobId ?? null });
}

export function listInstalledModels(): Promise<InstalledModel[]> {
  return call("list_installed_models");
}

/** Makes an installed model the one used for transcription. */
export function activateModel(artifactId: string): Promise<void> {
  return call("activate_model", { artifactId });
}

/** Deletes an installed model; refused for the model in use. */
export function deleteModel(artifactId: string): Promise<void> {
  return call("delete_model", { artifactId });
}
