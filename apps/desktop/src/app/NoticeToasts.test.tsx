import { act, render } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useToasts } from "@/components/toast/toastStore";
import { NoticeToasts } from "./NoticeToasts";

const handlers = new Map<string, (p: unknown) => void>();
vi.mock("@/lib/ipc/events", () => ({
  onEvent: (name: string, h: (p: unknown) => void) => {
    handlers.set(name, h);
    return Promise.resolve(() => undefined);
  },
}));

describe("NoticeToasts", () => {
  beforeEach(() => {
    useToasts.getState().clear();
    handlers.clear();
  });

  it("turns notice events into toasts", () => {
    render(<NoticeToasts />);
    act(() =>
      handlers.get("notice")?.({
        message: "Polish took too long, so the original text was used.",
      }),
    );
    expect(useToasts.getState().toasts.map((t) => t.message)).toEqual([
      "Polish took too long, so the original text was used.",
    ]);
  });

  it("announces an available update (T-117)", () => {
    render(<NoticeToasts />);
    act(() => handlers.get("update_available")?.({ version: "0.2.0", currentVersion: "0.1.0" }));
    expect(useToasts.getState().toasts.map((t) => t.message)).toEqual([
      "SayAI 0.2.0 is available. Install it in Settings › General.",
    ]);
  });
});
