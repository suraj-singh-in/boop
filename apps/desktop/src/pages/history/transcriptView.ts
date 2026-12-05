import { translate, type Language } from "@/i18n";
import type { TranscriptExportFormat } from "@/lib/ipc/commands";
import type { TranscriptDocument } from "@/lib/ipc/generated/TranscriptDocument";
import type { TranscriptSegment } from "@/lib/ipc/generated/TranscriptSegment";

export type VersionKey = "current" | "raw" | "polished";

export interface Version {
  key: VersionKey;
  label: string;
  text: string;
}

/** Versions the user can view. "Current" is the editable one (edit → polished → normalised). */
export function versions(
  doc: TranscriptDocument,
  current: string,
  lang: Language = "en",
): Version[] {
  const out: Version[] = [
    {
      key: "current",
      label: translate(
        lang,
        doc.editedText?.trim() ? "transcript.versionEdited" : "transcript.versionCurrent",
      ),
      text: current,
    },
    { key: "raw", label: translate(lang, "transcript.versionRaw"), text: doc.rawText },
  ];
  if (doc.polishedText?.trim())
    out.push({
      key: "polished",
      label: translate(lang, "transcript.versionPolished"),
      text: doc.polishedText,
    });
  return out;
}

/** Length of the recording from segment timings, or undefined. */
export function durationFromSegments(segments: TranscriptSegment[]): number | undefined {
  let end: number | undefined;
  for (const s of segments) {
    const t = s.endMs ?? s.startMs;
    if (t !== undefined && (end === undefined || t > end)) end = t;
  }
  return end;
}

/** "1:05.3" timestamp for a segment start, "" when unknown. */
export function segmentTime(ms: number | undefined): string {
  if (ms === undefined) return "";
  const totalTenths = Math.floor(ms / 100);
  const m = Math.floor(totalTenths / 600);
  const s = Math.floor((totalTenths % 600) / 10);
  const tenth = totalTenths % 10;
  return `${m}:${String(s).padStart(2, "0")}.${tenth}`;
}

/** Export format choices, labelled in `lang`. */
export function exportFormats(
  lang: Language = "en",
): Array<{ value: TranscriptExportFormat; label: string }> {
  return [
    { value: "txt", label: translate(lang, "transcript.formatTxt") },
    { value: "md", label: translate(lang, "transcript.formatMd") },
    { value: "json", label: translate(lang, "transcript.formatJson") },
    { value: "srt", label: translate(lang, "transcript.formatSrt") },
  ];
}

export const EXPORT_FORMATS = exportFormats("en");

/** Default file name for the save dialog: first words of the text, safe for Windows. */
export function exportFileName(text: string, format: TranscriptExportFormat): string {
  const words = Array.from(text, (ch) => (ch.charCodeAt(0) < 32 ? " " : ch))
    .join("")
    .replace(/[<>:"/\\|?*]/g, " ")
    .trim()
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 6)
    .join(" ")
    .replace(/[. ]+$/, "");
  return `${words || "transcript"}.${format}`;
}
