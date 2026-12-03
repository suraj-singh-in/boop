import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { listen } from "@tauri-apps/api/event";
import { onEvent } from "@/lib/ipc/events";

const mockListen = vi.mocked(listen);

beforeEach(() => {
  mockListen.mockReset();
});

describe("onEvent", () => {
  it("subscribes by name, passes payload to handler and returns unlisten", async () => {
    const unlisten = vi.fn();
    mockListen.mockResolvedValue(unlisten);
    const handler = vi.fn();

    const result = await onEvent("capture_state_changed", handler);

    expect(result).toBe(unlisten);
    expect(mockListen).toHaveBeenCalledTimes(1);
    const [name, cb] = mockListen.mock.calls[0] as [string, (e: unknown) => void];
    expect(name).toBe("capture_state_changed");
    cb({ event: "capture_state_changed", id: 1, payload: { status: "idle" } });
    expect(handler).toHaveBeenCalledWith({ status: "idle" });
  });
});
