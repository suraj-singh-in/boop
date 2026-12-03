import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import { cancelCapture, getCaptureState, startCapture, stopCapture } from "@/lib/ipc/commands";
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
