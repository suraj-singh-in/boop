import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import {
  cancelCapture,
  getCaptureState,
  getHardwareProfile,
  getModelRoot,
  activateModel,
  cancelModelDownload,
  deleteModel,
  downloadModel,
  listInstalledModels,
  getModelCatalogue,
  getModelRecommendations,
  listInputDevices,
  rescanHardware,
  setModelRoot,
  setInputDevice,
  startCapture,
  startMicTest,
  stopCapture,
  stopMicTest,
} from "@/lib/ipc/commands";
import { SayAIErrorException } from "@/lib/ipc/errors";

const mockInvoke = vi.mocked(invoke);

beforeEach(() => {
  mockInvoke.mockReset();
});

describe("commands", () => {
  it("startCapture passes mode and returns the session id", async () => {
    mockInvoke.mockResolvedValue({ sessionId: "s1" });
    await expect(startCapture("dictation")).resolves.toEqual({ sessionId: "s1" });
    expect(mockInvoke).toHaveBeenCalledWith("start_capture", {
      args: { mode: "dictation" },
    });
  });

  it("stopCapture invokes stop_capture", async () => {
    mockInvoke.mockResolvedValue(undefined);
    await expect(stopCapture()).resolves.toBeUndefined();
    expect(mockInvoke).toHaveBeenCalledWith("stop_capture", undefined);
  });

  it("cancelCapture invokes cancel_capture", async () => {
    mockInvoke.mockResolvedValue(undefined);
    await expect(cancelCapture()).resolves.toBeUndefined();
    expect(mockInvoke).toHaveBeenCalledWith("cancel_capture", undefined);
  });

  it("getCaptureState returns the state", async () => {
    mockInvoke.mockResolvedValue({ status: "idle" });
    await expect(getCaptureState()).resolves.toEqual({ status: "idle" });
    expect(mockInvoke).toHaveBeenCalledWith("get_capture_state", undefined);
  });

  it("converts a rejected SayAIError into SayAIErrorException", async () => {
    mockInvoke.mockRejectedValue({
      code: "CAPTURE_ALREADY_ACTIVE",
      message: "busy",
      retryable: false,
      details: {},
    });
    const err = await startCapture("note").catch((e: unknown) => e);
    expect(err).toBeInstanceOf(SayAIErrorException);
    expect((err as SayAIErrorException).code).toBe("CAPTURE_ALREADY_ACTIVE");
  });

  it("converts a rejected string into INTERNAL", async () => {
    mockInvoke.mockRejectedValue("nope");
    const err = await stopCapture().catch((e: unknown) => e);
    expect(err).toBeInstanceOf(SayAIErrorException);
    expect((err as SayAIErrorException).code).toBe("INTERNAL");
    expect((err as SayAIErrorException).message).toBe("nope");
  });
});

describe("device commands", () => {
  it("listInputDevices returns the devices", async () => {
    const devices = [{ id: "wasapi:1", name: "Mic", isDefault: true }];
    mockInvoke.mockResolvedValue(devices);
    await expect(listInputDevices()).resolves.toEqual(devices);
    expect(mockInvoke).toHaveBeenCalledWith("list_input_devices", undefined);
  });

  it("setInputDevice sends the id, or null for the OS default", async () => {
    mockInvoke.mockResolvedValue(undefined);
    await setInputDevice("wasapi:1");
    expect(mockInvoke).toHaveBeenCalledWith("set_input_device", { deviceId: "wasapi:1" });
    await setInputDevice(null);
    expect(mockInvoke).toHaveBeenLastCalledWith("set_input_device", { deviceId: null });
  });

  it("mic test start/stop", async () => {
    mockInvoke.mockResolvedValue(undefined);
    await startMicTest();
    await stopMicTest();
    expect(mockInvoke.mock.calls.map((c) => c[0])).toEqual(["start_mic_test", "stop_mic_test"]);
  });
});

describe("hardware commands", () => {
  it("get and rescan call their commands", async () => {
    const profile = { confidence: "high" };
    mockInvoke.mockResolvedValue(profile);
    await expect(getHardwareProfile()).resolves.toBe(profile);
    await expect(rescanHardware()).resolves.toBe(profile);
    expect(mockInvoke.mock.calls.map((c) => c[0])).toEqual([
      "get_hardware_profile",
      "rescan_hardware",
    ]);
  });
});

describe("model commands", () => {
  it("getModelRecommendations sends the request", async () => {
    const rec = { policyVersion: 1 };
    mockInvoke.mockResolvedValue(rec);
    const request = { requiredLanguage: "en", preference: "balanced" } as const;
    await expect(getModelRecommendations(request)).resolves.toBe(rec);
    expect(mockInvoke).toHaveBeenCalledWith("get_model_recommendations", { request });
  });

  it("getModelCatalogue calls its command", async () => {
    mockInvoke.mockResolvedValue({ artifacts: [] });
    await getModelCatalogue();
    expect(mockInvoke).toHaveBeenCalledWith("get_model_catalogue", undefined);
  });
});

describe("model folder commands", () => {
  it("get and set pass the path", async () => {
    const info = { current: String.raw`D:\SayAI\models`, suggested: String.raw`D:\SayAI\models` };
    mockInvoke.mockResolvedValue(info);
    await expect(getModelRoot()).resolves.toBe(info);
    await expect(setModelRoot(String.raw`E:\models`)).resolves.toBe(info);
    expect(mockInvoke).toHaveBeenLastCalledWith("set_model_root", {
      path: String.raw`E:\models`,
    });
  });
});

describe("model manager commands", () => {
  it("send the artifact id or job id", async () => {
    mockInvoke.mockResolvedValue("job-1");
    await expect(downloadModel("whisper-base-en")).resolves.toBe("job-1");
    expect(mockInvoke).toHaveBeenLastCalledWith("download_model", {
      artifactId: "whisper-base-en",
    });
    await cancelModelDownload();
    expect(mockInvoke).toHaveBeenLastCalledWith("cancel_model_download", { jobId: null });
    await activateModel("a");
    expect(mockInvoke).toHaveBeenLastCalledWith("activate_model", { artifactId: "a" });
    await deleteModel("a");
    expect(mockInvoke).toHaveBeenLastCalledWith("delete_model", { artifactId: "a" });
    mockInvoke.mockResolvedValue([]);
    await expect(listInstalledModels()).resolves.toEqual([]);
  });
});
