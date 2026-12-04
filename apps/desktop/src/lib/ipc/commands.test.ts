import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import {
  acceptProviderDisclosure,
  cancelCapture,
  createNote,
  deleteNote,
  deleteAllHistory,
  deleteTranscript,
  exportTranscript,
  getTranscript,
  searchHistory,
  updateTranscriptText,
  exportNote,
  getNote,
  listNotes,
  updateNote,
  getCaptureState,
  getHardwareProfile,
  getModelRoot,
  deleteSecret,
  deleteSpeechProvider,
  listSpeechProviders,
  saveSpeechProvider,
  selectSpeechProvider,
  testSpeechProvider,
  getSettings,
  hasSecret,
  setSecret,
  updateSettings,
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

  it("startCapture passes the note id for a note recording", async () => {
    mockInvoke.mockResolvedValue({ sessionId: "s2" });
    await startCapture("note", "n1");
    expect(mockInvoke).toHaveBeenCalledWith("start_capture", {
      args: { mode: "note", noteId: "n1" },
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

describe("notes commands", () => {
  it("send the expected arguments", async () => {
    mockInvoke.mockResolvedValue([]);
    await listNotes("bana", { limit: 10 });
    expect(mockInvoke).toHaveBeenLastCalledWith("list_notes", {
      query: "bana",
      page: { limit: 10 },
    });
    await listNotes();
    expect(mockInvoke).toHaveBeenLastCalledWith("list_notes", { query: null, page: null });
    await getNote("n1");
    expect(mockInvoke).toHaveBeenLastCalledWith("get_note", { id: "n1" });
    await createNote("T", "B");
    expect(mockInvoke).toHaveBeenLastCalledWith("create_note", {
      title: "T",
      bodyMarkdown: "B",
      sessionId: null,
      transcriptId: null,
    });
    await updateNote("n1", "T", "B");
    expect(mockInvoke).toHaveBeenLastCalledWith("update_note", {
      id: "n1",
      title: "T",
      bodyMarkdown: "B",
    });
    await deleteNote("n1");
    expect(mockInvoke).toHaveBeenLastCalledWith("delete_note", { id: "n1" });
    mockInvoke.mockResolvedValue(String.raw`C:\a.md`);
    await expect(exportNote("n1", "md", String.raw`C:\a.md`)).resolves.toBe(String.raw`C:\a.md`);
    expect(mockInvoke).toHaveBeenLastCalledWith("export_note", {
      id: "n1",
      format: "md",
      path: String.raw`C:\a.md`,
      aiResultIds: null,
    });
    await exportNote("n1", "txt", String.raw`C:\a.txt`, ["r1"]);
    expect(mockInvoke).toHaveBeenLastCalledWith("export_note", {
      id: "n1",
      format: "txt",
      path: String.raw`C:\a.txt`,
      aiResultIds: ["r1"],
    });
  });
});

describe("history commands", () => {
  it("send camelCase arguments", async () => {
    mockInvoke.mockResolvedValue([]);
    await expect(searchHistory("hi")).resolves.toEqual([]);
    expect(mockInvoke).toHaveBeenLastCalledWith("search_history", { query: "hi", page: null });
    await searchHistory("", { limit: 10, offset: 5 });
    expect(mockInvoke).toHaveBeenLastCalledWith("search_history", {
      query: "",
      page: { limit: 10, offset: 5 },
    });
    await getTranscript("t1");
    expect(mockInvoke).toHaveBeenLastCalledWith("get_transcript", { transcriptId: "t1" });
    await updateTranscriptText("t1", null);
    expect(mockInvoke).toHaveBeenLastCalledWith("update_transcript_text", {
      transcriptId: "t1",
      editedText: null,
    });
    await deleteTranscript("t1");
    expect(mockInvoke).toHaveBeenLastCalledWith("delete_transcript", { transcriptId: "t1" });
    await deleteAllHistory();
    expect(mockInvoke).toHaveBeenLastCalledWith("delete_all_history", undefined);
    mockInvoke.mockResolvedValue(String.raw`C:\a.srt`);
    await expect(exportTranscript("t1", "srt", String.raw`C:\a.srt`)).resolves.toBe(
      String.raw`C:\a.srt`,
    );
    expect(mockInvoke).toHaveBeenLastCalledWith("export_transcript", {
      transcriptId: "t1",
      format: "srt",
      path: String.raw`C:\a.srt`,
    });
  });
});

describe("settings and secret commands", () => {
  it("send the right names and never return the secret", async () => {
    mockInvoke.mockResolvedValue("sk-ant-…a1b2");
    await expect(setSecret("provider/claude", "sk-ant-real")).resolves.toBe("sk-ant-…a1b2");
    expect(mockInvoke).toHaveBeenLastCalledWith("set_secret", {
      secretRef: "provider/claude",
      value: "sk-ant-real",
    });
    mockInvoke.mockResolvedValue({ exists: true, mask: "sk-ant-…a1b2" });
    await expect(hasSecret("provider/claude")).resolves.toEqual({
      exists: true,
      mask: "sk-ant-…a1b2",
    });
    mockInvoke.mockResolvedValue(undefined);
    await deleteSecret("provider/claude");
    expect(mockInvoke).toHaveBeenLastCalledWith("delete_secret", { secretRef: "provider/claude" });
    mockInvoke.mockResolvedValue({});
    await getSettings();
    await updateSettings({} as never);
    expect(mockInvoke).toHaveBeenLastCalledWith("update_settings", { next: {} });
  });
});

describe("speech provider commands", () => {
  it("send the right names and arguments", async () => {
    mockInvoke.mockResolvedValue([]);
    await listSpeechProviders();
    expect(mockInvoke).toHaveBeenLastCalledWith("list_speech_providers", undefined);
    const input = { preset: "groq" as const, displayName: "Groq", model: "m", apiKey: "gsk-x" };
    mockInvoke.mockResolvedValue({ id: "groq-1", hasKey: true, keyMask: "gsk-…x" });
    const info = await saveSpeechProvider(input);
    expect(mockInvoke).toHaveBeenLastCalledWith("save_speech_provider", { input });
    expect(JSON.stringify(info)).not.toContain("gsk-x");
    mockInvoke.mockResolvedValue(undefined);
    await testSpeechProvider("groq-1");
    expect(mockInvoke).toHaveBeenLastCalledWith("test_speech_provider", { id: "groq-1" });
    await selectSpeechProvider("groq-1");
    expect(mockInvoke).toHaveBeenLastCalledWith("select_speech_provider", { id: "groq-1" });
    await deleteSpeechProvider("groq-1");
    expect(mockInvoke).toHaveBeenLastCalledWith("delete_speech_provider", { id: "groq-1" });
    await acceptProviderDisclosure("groq-1");
    expect(mockInvoke).toHaveBeenLastCalledWith("accept_provider_disclosure", { id: "groq-1" });
  });

  it("surfaces backend errors as SayAIErrorException", async () => {
    mockInvoke.mockRejectedValue({ code: "CLOUD_PROVIDER_AUTH_FAILED", message: "no" });
    await expect(testSpeechProvider("x")).rejects.toBeInstanceOf(SayAIErrorException);
  });
});
