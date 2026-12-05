import type { ReactNode } from "react";
import {
  CircleAlert,
  CircleCheck,
  ClipboardCheck,
  LoaderCircle,
  Pause,
  Play,
  Square,
  X,
} from "lucide-react";
import { Waveform } from "@/components/ui/Waveform";
import { useT, type TFunction } from "@/i18n";
import { formatDuration } from "@/lib/format/duration";
import type { OverlayModel } from "./overlayModel";

export interface OverlayViewProps {
  model: OverlayModel;
  reducedMotion?: boolean;
  onCancel?: () => void;
  onPause?: () => void;
  onResume?: () => void;
  onStop?: () => void;
  onOpenMain?: () => void;
}

const ICON = "h-4 w-4";

/** Pill text per phase, in the app language. Error text comes from the error itself. */
function pillLabel(model: OverlayModel, t: TFunction): string {
  const time = formatDuration(model.elapsedMs);
  switch (model.phase) {
    case "listening":
      return model.mode === "command"
        ? t("overlay.commandListening", { time })
        : t("overlay.listening", { time });
    case "note":
      return t("overlay.note", { time });
    case "paused":
      return t("overlay.paused", { time });
    case "processing":
      return model.mode === "command" ? t("overlay.commandProcessing") : t("overlay.processing");
    case "inserted":
      return model.mode === "command" ? t("overlay.commandDone") : t("overlay.inserted");
    case "copied":
      return t("overlay.copied");
    case "error":
      return model.error ?? t("overlay.error");
    case "hidden":
      return "";
  }
}

function ControlButton({
  label,
  onClick,
  children,
}: {
  label: string;
  onClick?: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-on-overlay hover:bg-on-overlay/15 focus-visible:outline-2 focus-visible:outline-on-overlay"
    >
      {children}
    </button>
  );
}

function StatusIcon({ model, reducedMotion }: { model: OverlayModel; reducedMotion: boolean }) {
  const pulse = reducedMotion ? "" : "animate-pulse";
  switch (model.phase) {
    case "listening":
    case "note":
      return (
        <span
          data-testid="rec-dot"
          className={`h-2.5 w-2.5 rounded-full bg-overlay-recording ${pulse}`}
        />
      );
    case "paused":
      return <span data-testid="paused-dot" className="h-2.5 w-2.5 rounded-full bg-text-muted" />;
    case "processing":
      return (
        <LoaderCircle
          data-testid="spinner"
          className={`${ICON} ${reducedMotion ? "" : "animate-spin"}`}
        />
      );
    case "inserted":
      return <CircleCheck data-testid="icon-inserted" className={ICON} />;
    case "copied":
      return <ClipboardCheck data-testid="icon-copied" className={ICON} />;
    case "error":
      return <CircleAlert data-testid="icon-error" className={ICON} />;
    case "hidden":
      return null;
  }
}

/** Capture pill (UI_SPEC §6). Icon + text + motion, never colour alone. Never takes focus. */
export function OverlayView({
  model,
  reducedMotion = false,
  onCancel,
  onPause,
  onResume,
  onStop,
  onOpenMain,
}: OverlayViewProps) {
  const t = useT();
  const { phase } = model;
  if (phase === "hidden") return null;
  const cloud = model.providerBadge.startsWith("Cloud");

  return (
    <div
      role="status"
      aria-live="polite"
      data-phase={phase}
      className="flex h-14 w-[280px] items-center gap-2 rounded-full bg-overlay px-4 text-sm text-on-overlay shadow-overlay"
    >
      <span aria-hidden="true" className="flex h-6 w-6 shrink-0 items-center justify-center">
        <StatusIcon model={model} reducedMotion={reducedMotion} />
      </span>

      {phase === "listening" && (
        <Waveform
          levels={model.levels}
          reducedMotion={reducedMotion}
          gain={4}
          color="on-overlay"
          thin
          className="h-6 w-16 gap-px"
        />
      )}

      <span className="min-w-0 flex-1 truncate">{pillLabel(model, t)}</span>

      {phase === "error" && (
        <button
          type="button"
          onClick={onOpenMain}
          className="shrink-0 rounded-full px-2 py-0.5 text-xs underline hover:bg-on-overlay/15"
        >
          {t("overlay.openSayAI")}
        </button>
      )}

      <span
        data-testid="provider-badge"
        className={`shrink-0 rounded-full px-2 py-0.5 text-xs ${cloud ? "bg-cloud text-white" : "bg-on-overlay/15"}`}
      >
        {model.providerBadge}
      </span>

      {phase === "listening" && (
        <ControlButton label={t("overlay.stopAndInsert")} onClick={onStop}>
          <Square aria-hidden="true" className={ICON} />
        </ControlButton>
      )}
      {(phase === "listening" || phase === "processing") && (
        <ControlButton label={t("overlay.cancel")} onClick={onCancel}>
          <X aria-hidden="true" className={ICON} />
        </ControlButton>
      )}
      {phase === "note" && (
        <ControlButton label={t("overlay.pause")} onClick={onPause}>
          <Pause aria-hidden="true" className={ICON} />
        </ControlButton>
      )}
      {phase === "paused" && (
        <ControlButton label={t("overlay.resume")} onClick={onResume}>
          <Play aria-hidden="true" className={ICON} />
        </ControlButton>
      )}
      {(phase === "note" || phase === "paused") && (
        <ControlButton label={t("overlay.stop")} onClick={onStop}>
          <Square aria-hidden="true" className={ICON} />
        </ControlButton>
      )}
    </div>
  );
}
