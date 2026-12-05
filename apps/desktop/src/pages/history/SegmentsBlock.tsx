import { useId, useState } from "react";
import { ChevronDown, ChevronRight, Copy } from "lucide-react";
import { toast } from "@/components/toast/toastStore";
import { IconButton } from "@/components/ui/IconButton";
import { clock } from "@/features/history/clock";
import { useT } from "@/i18n";
import { errorMessage } from "@/lib/ipc/errors";
import type { TranscriptSegment } from "@/lib/ipc/generated/TranscriptSegment";

/** Time range of one segment, e.g. "0:01–0:04" (just the start when the end is unknown). */
function range(s: TranscriptSegment): string {
  const start = clock((s.startMs ?? 0) / 1000);
  return s.endMs === undefined ? start : `${start}–${clock(s.endMs / 1000)}`;
}

/** Collapsible list of timed segments (hidden when there is nothing to compare). */
export function SegmentsBlock({ segments }: { segments: TranscriptSegment[] }) {
  const t = useT();
  const listId = useId();
  const [open, setOpen] = useState(false);
  if (segments.length < 2) return null;

  const copyLine = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      toast.success(t("transcript.copied"));
    } catch (e) {
      toast.error(t("transcript.copyFailed", { error: errorMessage(e) }));
    }
  };

  return (
    <section
      aria-label={t("transcript.segmentsTitle")}
      className="mt-6 rounded-card border border-border bg-surface p-4"
    >
      <button
        type="button"
        aria-expanded={open}
        aria-controls={listId}
        onClick={() => setOpen((o) => !o)}
        className="flex items-center gap-2 rounded-nav text-sm font-medium text-text focus-visible:outline-2 focus-visible:outline-primary"
      >
        {open ? (
          <ChevronDown aria-hidden="true" className="h-4 w-4" />
        ) : (
          <ChevronRight aria-hidden="true" className="h-4 w-4" />
        )}
        {open
          ? t("transcript.hideSegmentsBlock")
          : t("transcript.showSegments", { count: segments.length })}
      </button>
      {open && (
        <ol id={listId} className="mt-3 max-h-72 divide-y divide-border overflow-y-auto text-sm">
          {segments.map((s) => (
            <li key={s.id} className="grid grid-cols-[6rem_1fr_auto] items-start gap-3 py-2">
              <span className="pt-1.5 tabular-nums text-text-muted">{range(s)}</span>
              <span className="pt-1.5 text-text">{s.text}</span>
              <IconButton
                size="sm"
                label={t("noteEditor.copyLineAt", { time: clock((s.startMs ?? 0) / 1000) })}
                icon={<Copy className="h-4 w-4" />}
                onClick={() => void copyLine(s.text)}
              />
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}
