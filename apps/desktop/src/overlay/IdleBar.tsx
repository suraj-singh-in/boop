import { CircleDot, Mic } from "lucide-react";
import { useT } from "@/i18n";
import { hotkeyLabel } from "./overlayLabel";

export interface IdleBarProps {
  /** The cursor is over the bar (from the Rust hover watcher). */
  hovered: boolean;
  /** Dictation hotkey, e.g. "CapsLock" or "Ctrl+Alt+D". */
  hotkey: string;
  /** Overlay sits at the top of the screen: the hint goes below the controls. */
  top?: boolean;
  onDictate?: () => void;
  onNote?: () => void;
}

/**
 * The mini bar shown between dictations: a small tinted, translucent bar with a thin
 * border, so it is always findable but never hides what is behind it. Hovering it shows
 * the hotkey and buttons to start a dictation or a note (the window never takes focus,
 * so text still goes to the app the user was in).
 */
export function IdleBar({ hovered, hotkey, top = false, onDictate, onNote }: IdleBarProps) {
  const t = useT();
  if (!hovered) {
    return (
      <div
        data-testid="idle-bar"
        aria-hidden="true"
        className="mx-auto my-2 h-2 w-12 rounded-full border border-white/50 bg-neutral-500/40 shadow-sm backdrop-blur-sm"
      />
    );
  }
  const hint = (
    <div
      role="status"
      className="rounded-full bg-neutral-900/80 px-3 py-1 text-xs text-white shadow-overlay backdrop-blur-sm"
    >
      {t("overlay.dictateHint")} <span className="font-semibold">{hotkeyLabel(hotkey)}</span>
    </div>
  );
  const controls = (
    <div className="flex items-center gap-1 rounded-full border border-white/40 bg-neutral-600/50 p-1 shadow-overlay backdrop-blur-md">
      <button
        type="button"
        aria-label={t("overlay.startDictation")}
        title={t("overlay.startDictation")}
        onClick={onDictate}
        className="flex h-8 w-12 items-center justify-center rounded-full bg-neutral-800/80 text-white hover:bg-neutral-700 focus-visible:outline-2 focus-visible:outline-white"
      >
        <Mic aria-hidden="true" className="h-4 w-4" />
      </button>
      <button
        type="button"
        aria-label={t("overlay.startNote")}
        title={t("overlay.startNote")}
        onClick={onNote}
        className="flex h-8 w-8 items-center justify-center rounded-full bg-neutral-900/90 text-white hover:bg-neutral-700 focus-visible:outline-2 focus-visible:outline-white"
      >
        <CircleDot aria-hidden="true" className="h-4 w-4" />
      </button>
    </div>
  );
  return (
    <div data-testid="idle-hover" className="flex flex-col items-center gap-1.5 py-1">
      {top ? (
        <>
          {controls}
          {hint}
        </>
      ) : (
        <>
          {hint}
          {controls}
        </>
      )}
    </div>
  );
}
