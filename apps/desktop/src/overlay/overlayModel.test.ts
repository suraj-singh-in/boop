import { describe, expect, it } from "vitest";
import type { CaptureState } from "@/lib/ipc/generated/CaptureState";
import type { SayAIError } from "@/lib/ipc/generated/SayAIError";
import {
  MAX_LEVELS,
  initialOverlayModel,
  overlayReducer,
  type OverlayEvent,
  type OverlayModel,
} from "./overlayModel";

const err: SayAIError = {
  code: "INPUT_DEVICE_UNAVAILABLE",
  message: "Microphone disconnected",
  retryable: true,
  details: {},
};

const cap = (s: CaptureState): OverlayEvent => ({ type: "capture_state", payload: s });
const run = (events: OverlayEvent[], from: OverlayModel = initialOverlayModel) =>
  events.reduce(overlayReducer, from);
const level = (rms: number): OverlayEvent => ({
  type: "audio_level",
  payload: { rms, peak: rms },
});
const inserted = (
  outcome: "pasted" | "typed" | "copied_only" | "skipped_self_focused" | "failed",
  error?: SayAIError,
): OverlayEvent => ({
  type: "insertion_result",
  payload: { sessionId: "s", outcome, error },
});

describe("overlayReducer", () => {
  it("starts hidden", () => {
    expect(initialOverlayModel.phase).toBe("hidden");
  });

  it("dictation capturing -> listening with formatted elapsed", () => {
    const m = run([cap({ status: "capturing", mode: "dictation", elapsedMs: 4000 })]);
    expect(m).toMatchObject({ phase: "listening", label: "Listening · 0:04", mode: "dictation" });
  });

  it("note capturing -> note, paused -> paused", () => {
    const note = run([cap({ status: "capturing", mode: "note", elapsedMs: 751_000 })]);
    expect(note).toMatchObject({ phase: "note", label: "Note · 12:31" });
    const paused = overlayReducer(
      note,
      cap({ status: "paused", mode: "note", elapsedMs: 751_000 }),
    );
    expect(paused).toMatchObject({ phase: "paused", label: "Paused · 12:31" });
    const resumed = overlayReducer(paused, cap({ status: "capturing", mode: "note" }));
    expect(resumed).toMatchObject({ phase: "note", elapsedMs: 751_000 });
  });

  it.each(["finalizing", "processing", "inserting"] as const)("%s -> processing", (status) => {
    const m = run([cap({ status: "capturing" }), cap({ status })]);
    expect(m).toMatchObject({ phase: "processing", label: "Transcribing…" });
  });

  it("cancelled and idle -> hidden", () => {
    for (const status of ["cancelled", "idle"] as const) {
      expect(run([cap({ status: "capturing" }), cap({ status })]).phase).toBe("hidden");
    }
  });

  it("failed -> error with message, with fallback", () => {
    expect(run([cap({ status: "failed", error: err })])).toMatchObject({
      phase: "error",
      label: "Microphone disconnected",
      error: "Microphone disconnected",
    });
    expect(run([cap({ status: "failed" })]).label).toBe("Something went wrong");
  });

  it("insertion outcomes map to phases", () => {
    const processing = run([cap({ status: "capturing" }), cap({ status: "processing" })]);
    expect(overlayReducer(processing, inserted("pasted")).phase).toBe("inserted");
    expect(overlayReducer(processing, inserted("typed"))).toMatchObject({
      phase: "inserted",
      label: "Inserted",
    });
    expect(overlayReducer(processing, inserted("copied_only"))).toMatchObject({
      phase: "copied",
      label: "Copied — press Ctrl+V",
    });
    expect(overlayReducer(processing, inserted("skipped_self_focused")).phase).toBe("hidden");
    expect(overlayReducer(processing, inserted("failed", err))).toMatchObject({
      phase: "error",
      label: "Microphone disconnected",
    });
    expect(overlayReducer(processing, inserted("failed")).label).toBe("Something went wrong");
  });

  it("completed does not override copied, but shows inserted from processing", () => {
    const processing = run([cap({ status: "capturing" }), cap({ status: "processing" })]);
    expect(overlayReducer(processing, cap({ status: "completed" })).phase).toBe("inserted");
    const copied = overlayReducer(processing, inserted("copied_only"));
    expect(overlayReducer(copied, cap({ status: "completed" })).phase).toBe("copied");
  });

  it("completed note hides the pill", () => {
    const m = run([
      cap({ status: "capturing", mode: "note" }),
      cap({ status: "processing", mode: "note" }),
      cap({ status: "completed", mode: "note" }),
    ]);
    expect(m.phase).toBe("hidden");
  });

  it("provider badge: Local by default, Cloud · groq, and sticky across events", () => {
    expect(run([cap({ status: "capturing" })]).providerBadge).toBe("Local");
    const cloud = run([
      cap({ status: "capturing", processingLocation: "cloud", providerId: "groq" }),
    ]);
    expect(cloud.providerBadge).toBe("Cloud · groq");
    expect(overlayReducer(cloud, cap({ status: "processing" })).providerBadge).toBe("Cloud · groq");
    expect(
      overlayReducer(cloud, cap({ status: "processing", processingLocation: "local" }))
        .providerBadge,
    ).toBe("Local");
  });

  it("keeps the last 24 levels, only while recording", () => {
    expect(run([level(0.5)]).levels).toEqual([]);
    const events: OverlayEvent[] = [cap({ status: "capturing" })];
    for (let i = 0; i < 30; i++) events.push(level(i / 100));
    const m = run(events);
    expect(m.levels).toHaveLength(MAX_LEVELS);
    expect(m.levels[0]).toBeCloseTo(0.06);
    expect(m.levels[23]).toBeCloseTo(0.29);
  });

  it("clears levels and elapsed when a new capture starts", () => {
    const m = run([
      cap({ status: "capturing", elapsedMs: 5000 }),
      level(0.4),
      cap({ status: "processing" }),
      inserted("pasted"),
      cap({ status: "capturing" }),
    ]);
    expect(m.levels).toEqual([]);
    expect(m.elapsedMs).toBe(0);
  });

  it("tick advances elapsed only while recording", () => {
    const m = run([cap({ status: "capturing", elapsedMs: 3000 }), { type: "tick", ms: 1000 }]);
    expect(m.label).toBe("Listening · 0:04");
    expect(overlayReducer(initialOverlayModel, { type: "tick", ms: 1000 })).toBe(
      initialOverlayModel,
    );
  });

  it("hide returns to hidden", () => {
    expect(run([inserted("pasted"), { type: "hide" }]).phase).toBe("hidden");
  });
});
