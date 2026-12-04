import { render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { Recording } from "./Recording";

const cmd = vi.hoisted(() => ({
  getSessionAudio: vi.fn<(id: string) => Promise<ArrayBuffer>>(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);

describe("Recording", () => {
  beforeEach(() => {
    globalThis.URL.createObjectURL = vi.fn(() => "blob:rec");
    globalThis.URL.revokeObjectURL = vi.fn();
  });

  it("plays a kept recording", async () => {
    cmd.getSessionAudio.mockResolvedValue(new Uint8Array([82, 73, 70, 70]).buffer);
    const { container } = render(<Recording sessionId="s1" />);
    expect(await screen.findByRole("heading", { name: "Recording" })).toBeInTheDocument();
    expect(container.querySelector("audio")).toHaveAttribute("src", "blob:rec");
    expect(cmd.getSessionAudio).toHaveBeenCalledWith("s1");
  });

  it("shows nothing when no recording was kept or it fails", async () => {
    cmd.getSessionAudio.mockResolvedValue(new ArrayBuffer(0));
    const { container, unmount } = render(<Recording sessionId="s2" />);
    await waitFor(() => expect(cmd.getSessionAudio).toHaveBeenCalled());
    expect(container).toBeEmptyDOMElement();
    unmount();
    cmd.getSessionAudio.mockRejectedValue(new Error("x"));
    const r = render(<Recording sessionId="s3" />);
    await waitFor(() => expect(cmd.getSessionAudio).toHaveBeenCalledWith("s3"));
    expect(r.container).toBeEmptyDOMElement();
  });
});
