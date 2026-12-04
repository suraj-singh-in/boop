import type { ModelDownloadProgress } from "@/lib/ipc/generated/ModelDownloadProgress";

/**
 * UI view of one model download.
 * - `active`: queued, checking space, downloading, verifying or installing.
 * - `paused`: cancelled or failed with a retryable error; starting again resumes (Range).
 * - `failed`: a non-retryable error (e.g. checksum mismatch, not enough space).
 */
export type DownloadView =
  | { phase: "idle" }
  | { phase: "starting"; artifactId: string }
  | { phase: "active"; artifactId: string; jobId: string; progress: ModelDownloadProgress }
  | { phase: "ready"; artifactId: string }
  | { phase: "paused"; artifactId: string; message: string }
  | { phase: "failed"; artifactId: string; message: string };

export type DownloadAction =
  | { type: "start"; artifactId: string }
  | { type: "started"; artifactId: string; jobId: string }
  | { type: "start_failed"; artifactId: string; message: string; retryable: boolean }
  | { type: "event"; progress: ModelDownloadProgress }
  | { type: "reset" };

export const initialDownload: DownloadView = { phase: "idle" };

/** Shown after "Download paused — ". */
const PAUSED = "you can resume where it stopped.";

function current(v: DownloadView): string | null {
  return v.phase === "idle" ? null : v.artifactId;
}

/** Pure reducer over user actions and `model_download_*` events for one model at a time. */
export function downloadReducer(v: DownloadView, a: DownloadAction): DownloadView {
  switch (a.type) {
    case "start":
      return { phase: "starting", artifactId: a.artifactId };
    case "started":
      if (v.phase !== "starting" || v.artifactId !== a.artifactId) return v;
      return {
        phase: "active",
        artifactId: a.artifactId,
        jobId: a.jobId,
        progress: {
          jobId: a.jobId,
          artifactId: a.artifactId,
          state: "queued",
          bytesDownloaded: 0,
          totalBytes: 0,
        },
      };
    case "start_failed":
      return a.retryable
        ? { phase: "paused", artifactId: a.artifactId, message: a.message }
        : { phase: "failed", artifactId: a.artifactId, message: a.message };
    case "event": {
      const p = a.progress;
      // Events for another model (e.g. one started from Settings) are not ours.
      if (current(v) !== p.artifactId) return v;
      if (v.phase === "active" && v.jobId !== p.jobId) return v;
      switch (p.state) {
        case "ready":
          return { phase: "ready", artifactId: p.artifactId };
        case "cancelled":
          return { phase: "paused", artifactId: p.artifactId, message: PAUSED };
        case "failed": {
          const message = p.error?.message ?? "The download failed.";
          return p.error?.retryable === false
            ? { phase: "failed", artifactId: p.artifactId, message }
            : { phase: "paused", artifactId: p.artifactId, message };
        }
        default:
          // A late byte update must not roll back "verifying" to "downloading" numbers.
          return {
            phase: "active",
            artifactId: p.artifactId,
            jobId: p.jobId,
            progress: p,
          };
      }
    }
    case "reset":
      return initialDownload;
  }
}

/** 0..100, or undefined while the total is not known yet. */
export function downloadPercent(p: ModelDownloadProgress): number | undefined {
  if (p.totalBytes <= 0) return undefined;
  return Math.min(100, (p.bytesDownloaded / p.totalBytes) * 100);
}

/** Short status for the active states. */
export function stateLabel(p: ModelDownloadProgress): string {
  switch (p.state) {
    case "queued":
      return "Starting…";
    case "checking_space":
      return "Checking free space…";
    case "downloading":
      return "Downloading";
    case "verifying":
      return "Checking the file…";
    case "installing":
      return "Installing…";
    default:
      return "";
  }
}

/** "Downloading · 25% · 20.0 MB/s · 30 s left", or the state label for other states. */
export function progressText(p: ModelDownloadProgress, eta: (s: number | null) => string): string {
  const label = stateLabel(p);
  if (p.state !== "downloading") return label;
  const parts = [label];
  const pct = downloadPercent(p);
  if (pct !== undefined) parts.push(`${Math.floor(pct)}%`);
  if (p.bytesPerSecond !== undefined) parts.push(`${(p.bytesPerSecond / 1e6).toFixed(1)} MB/s`);
  parts.push(eta(p.etaSeconds ?? null));
  return parts.join(" · ");
}
