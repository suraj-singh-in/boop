import { act, render } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useToasts } from "@/components/toast/toastStore";
import { NoticeToasts } from "./NoticeToasts";

let emit: ((p: { message: string }) => void) | null = null;
vi.mock("@/lib/ipc/events", () => ({
  onEvent: (_n: string, h: (p: { message: string }) => void) => {
    emit = h;
    return Promise.resolve(() => undefined);
  },
}));

describe("NoticeToasts", () => {
  beforeEach(() => useToasts.getState().clear());

  it("turns notice events into toasts", () => {
    render(<NoticeToasts />);
    act(() => emit?.({ message: "Polish took too long, so the original text was used." }));
    expect(useToasts.getState().toasts.map((t) => t.message)).toEqual([
      "Polish took too long, so the original text was used.",
    ]);
  });
});
