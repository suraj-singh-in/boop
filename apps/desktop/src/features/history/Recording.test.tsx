import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Recording } from "./Recording";

const cmd = vi.hoisted(() => ({
  getSessionAudio: vi.fn<(id: string) => Promise<ArrayBuffer>>(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);

const WAV = new Uint8Array([82, 73, 70, 70]).buffer;

describe("Recording", () => {
  let play: ReturnType<typeof vi.spyOn>;
  let pause: ReturnType<typeof vi.spyOn>;

  beforeEach(() => {
    globalThis.URL.createObjectURL = vi.fn(() => "blob:rec");
    globalThis.URL.revokeObjectURL = vi.fn();
    play = vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue();
    pause = vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => undefined);
    Object.defineProperty(HTMLMediaElement.prototype, "duration", {
      configurable: true,
      get: () => 65,
    });
  });
  afterEach(() => {
    vi.restoreAllMocks();
    Reflect.deleteProperty(HTMLMediaElement.prototype, "duration");
  });

  /** The hidden audio element the player created (the one `play` was called on). */
  const audioOf = () => play.mock.contexts[0] as HTMLAudioElement;

  async function renderPlayer() {
    cmd.getSessionAudio.mockResolvedValue(WAV);
    render(<Recording sessionId="s1" />);
    return screen.findByRole("button", { name: "Play" });
  }

  it("shows a custom player for a kept recording", async () => {
    cmd.getSessionAudio.mockResolvedValue(WAV);
    const { container } = render(<Recording sessionId="s1" />);
    expect(await screen.findByRole("heading", { name: "Recording" })).toBeInTheDocument();
    expect(container.querySelector("audio")).toBeNull();
    expect(screen.getByRole("slider", { name: "Seek" })).toBeInTheDocument();
    expect(cmd.getSessionAudio).toHaveBeenCalledWith("s1");
  });

  it("shows nothing while loading, when no recording was kept, or when it fails", async () => {
    let resolve: (b: ArrayBuffer) => void = () => undefined;
    cmd.getSessionAudio.mockReturnValue(
      new Promise<ArrayBuffer>((r) => {
        resolve = r;
      }),
    );
    const loading = render(<Recording sessionId="s0" />);
    expect(loading.container).toBeEmptyDOMElement();
    await act(async () => resolve(new ArrayBuffer(0)));
    expect(loading.container).toBeEmptyDOMElement();
    loading.unmount();

    cmd.getSessionAudio.mockResolvedValue(new ArrayBuffer(0));
    const { container, unmount } = render(<Recording sessionId="s2" />);
    await waitFor(() => expect(cmd.getSessionAudio).toHaveBeenCalledWith("s2"));
    expect(container).toBeEmptyDOMElement();
    unmount();
    cmd.getSessionAudio.mockRejectedValue(new Error("x"));
    const r = render(<Recording sessionId="s3" />);
    await waitFor(() => expect(cmd.getSessionAudio).toHaveBeenCalledWith("s3"));
    expect(r.container).toBeEmptyDOMElement();
  });

  it("play and pause drive the audio element", async () => {
    await userEvent.click(await renderPlayer());
    expect(play).toHaveBeenCalledTimes(1);
    await userEvent.click(screen.getByRole("button", { name: "Pause" }));
    expect(pause).toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Play" })).toBeInTheDocument();
  });

  it("Space toggles playback from the seek bar", async () => {
    await renderPlayer();
    await userEvent.click(screen.getByRole("button", { name: "Play" }));
    audioOf().dispatchEvent(new Event("loadedmetadata"));
    const slider = await screen.findByRole("slider", { name: "Seek" });
    await waitFor(() => expect(slider).toBeEnabled());
    slider.focus();
    await userEvent.keyboard(" ");
    expect(pause).toHaveBeenCalled();
  });

  it("seeking sets currentTime and the spoken value", async () => {
    await userEvent.click(await renderPlayer());
    const audio = audioOf();
    act(() => {
      audio.dispatchEvent(new Event("loadedmetadata"));
    });
    const slider = screen.getByRole("slider", { name: "Seek" });
    expect(slider).toHaveAttribute("aria-valuetext", "0:00 of 1:05");
    fireEvent.change(slider, { target: { value: "12" } });
    expect(audio.currentTime).toBe(12);
    expect(slider).toHaveAttribute("aria-valuetext", "0:12 of 1:05");
  });

  it("the speed button cycles 1×, 1.5×, 2×", async () => {
    await userEvent.click(await renderPlayer());
    const audio = audioOf();
    const speed = () => screen.getByRole("button", { name: /Playback speed/ });
    expect(speed()).toHaveTextContent("1×");
    await userEvent.click(speed());
    expect(audio.playbackRate).toBe(1.5);
    expect(speed()).toHaveTextContent("1.5×");
    await userEvent.click(speed());
    expect(audio.playbackRate).toBe(2);
    await userEvent.click(speed());
    expect(audio.playbackRate).toBe(1);
  });
});
