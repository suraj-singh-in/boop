import { describe, expect, it } from "vitest";
import type { ModelDownloadProgress } from "@/lib/ipc/generated/ModelDownloadProgress";
import {
  downloadPercent,
  downloadReducer,
  initialDownload,
  stateLabel,
  type DownloadView,
} from "./downloadState";

const ev = (p: Partial<ModelDownloadProgress>): ModelDownloadProgress => ({
  jobId: "j1",
  artifactId: "small-en",
  state: "downloading",
  bytesDownloaded: 0,
  totalBytes: 100,
  ...p,
});

const run = (...actions: Parameters<typeof downloadReducer>[1][]): DownloadView =>
  actions.reduce(downloadReducer, initialDownload);

describe("downloadReducer", () => {
  it("start → started → progress → ready", () => {
    let v = run({ type: "start", artifactId: "small-en" });
    expect(v.phase).toBe("starting");
    v = downloadReducer(v, { type: "started", artifactId: "small-en", jobId: "j1" });
    expect(v).toMatchObject({ phase: "active", jobId: "j1" });
    v = downloadReducer(v, { type: "event", progress: ev({ bytesDownloaded: 40 }) });
    expect(v.phase === "active" && v.progress.bytesDownloaded).toBe(40);
    v = downloadReducer(v, { type: "event", progress: ev({ state: "verifying" }) });
    expect(v.phase === "active" && v.progress.state).toBe("verifying");
    v = downloadReducer(v, { type: "event", progress: ev({ state: "ready" }) });
    expect(v).toEqual({ phase: "ready", artifactId: "small-en" });
  });

  it("accepts events that arrive before the job id", () => {
    const v = run(
      { type: "start", artifactId: "small-en" },
      { type: "event", progress: ev({ state: "checking_space" }) },
      { type: "started", artifactId: "small-en", jobId: "j1" },
    );
    expect(v).toMatchObject({ phase: "active", jobId: "j1" });
    expect(v.phase === "active" && v.progress.state).toBe("checking_space");
  });

  it("ignores events for other models and other jobs", () => {
    const active = run(
      { type: "start", artifactId: "small-en" },
      { type: "started", artifactId: "small-en", jobId: "j1" },
    );
    expect(
      downloadReducer(active, { type: "event", progress: ev({ artifactId: "base-en" }) }),
    ).toBe(active);
    expect(downloadReducer(active, { type: "event", progress: ev({ jobId: "old" }) })).toBe(active);
    expect(downloadReducer(initialDownload, { type: "event", progress: ev({}) })).toBe(
      initialDownload,
    );
  });

  it("cancelled and retryable failures pause; non-retryable failures fail", () => {
    const active = run(
      { type: "start", artifactId: "small-en" },
      { type: "started", artifactId: "small-en", jobId: "j1" },
    );
    expect(
      downloadReducer(active, { type: "event", progress: ev({ state: "cancelled" }) }),
    ).toMatchObject({ phase: "paused" });
    const net = ev({
      state: "failed",
      error: {
        code: "DOWNLOAD_INTERRUPTED",
        message: "Connection lost",
        retryable: true,
        details: {},
      },
    });
    expect(downloadReducer(active, { type: "event", progress: net })).toEqual({
      phase: "paused",
      artifactId: "small-en",
      message: "Connection lost",
    });
    const bad = ev({
      state: "failed",
      error: {
        code: "MODEL_CHECKSUM_MISMATCH",
        message: "File is damaged",
        retryable: false,
        details: {},
      },
    });
    expect(downloadReducer(active, { type: "event", progress: bad })).toEqual({
      phase: "failed",
      artifactId: "small-en",
      message: "File is damaged",
    });
  });

  it("start_failed follows retryable", () => {
    expect(
      run({ type: "start_failed", artifactId: "a", message: "offline", retryable: true }).phase,
    ).toBe("paused");
    expect(
      run({ type: "start_failed", artifactId: "a", message: "no space", retryable: false }).phase,
    ).toBe("failed");
  });

  it("reset returns to idle", () => {
    expect(run({ type: "start", artifactId: "a" }, { type: "reset" })).toBe(initialDownload);
  });
});

describe("helpers", () => {
  it("percent is undefined until the total is known and never above 100", () => {
    expect(downloadPercent(ev({ totalBytes: 0 }))).toBeUndefined();
    expect(downloadPercent(ev({ bytesDownloaded: 25 }))).toBe(25);
    expect(downloadPercent(ev({ bytesDownloaded: 150 }))).toBe(100);
  });

  it("labels the active states", () => {
    expect(stateLabel(ev({ state: "checking_space" }))).toBe("Checking free space…");
    expect(stateLabel(ev({ state: "verifying" }))).toBe("Checking the file…");
  });
});
