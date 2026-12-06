import { useEffect, useRef } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useAppStore } from "@/app/store";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { downloadPercent } from "@/features/models/downloadState";
import { MODEL_KEYS } from "@/features/models/modelKeys";
import { useModelDownload } from "@/features/models/useModelDownload";
import { formatWindowsSize } from "@/lib/format/bytes";
import { useT } from "@/i18n";
import { activateModel } from "@/lib/ipc/commands";
import { HINGLISH, useHinglishState } from "./hinglish";

/**
 * Offers the Hinglish model whenever the language becomes Hinglish (from Settings or the tray)
 * and it is not installed. Mounted once in the app shell so it works on every page.
 */
export function HinglishOffer() {
  const t = useT();
  const queryClient = useQueryClient();
  const { language, entry, missing } = useHinglishState();
  const open = useAppStore((s) => s.hinglishOfferOpen);
  const setOpen = useAppStore((s) => s.setHinglishOfferOpen);
  const download = useModelDownload();
  const { view } = download;
  const previous = useRef<string | undefined>(undefined);

  // Only a change *to* Hinglish asks; starting the app already on Hinglish does not.
  useEffect(() => {
    if (language === undefined) return;
    if (previous.current !== undefined && previous.current !== HINGLISH && language === HINGLISH) {
      setOpen(true);
    }
    if (language !== HINGLISH) setOpen(false);
    previous.current = language;
  }, [language, setOpen]);

  // A finished download becomes the model in use, so nobody has to pick it in Models.
  const readyId = view.phase === "ready" ? view.artifactId : undefined;
  useEffect(() => {
    if (!readyId) return;
    void activateModel(readyId)
      .catch(() => undefined)
      .finally(() => void queryClient.invalidateQueries({ queryKey: MODEL_KEYS.installed }));
  }, [readyId, queryClient]);

  if (!entry) return null;
  const downloading = view.phase !== "idle";
  if (!open || !(missing || downloading)) return null;

  const close = () => {
    setOpen(false);
    if (view.phase === "ready" || view.phase === "failed") download.reset();
  };
  const startDownload = () => download.start(entry.id);
  const choices = (
    <>
      <Button variant="ghost" onClick={close}>
        {t("hinglish.notNow")}
      </Button>
      <Button onClick={startDownload}>{t("hinglish.download")}</Button>
    </>
  );

  let footer = choices;
  let extra = null;
  if (view.phase === "starting" || view.phase === "active") {
    const pct = view.phase === "active" ? downloadPercent(view.progress) : undefined;
    extra = (
      <div aria-live="polite">
        <ProgressBar label={t("models.downloading", { name: entry.displayName })} value={pct} />
      </div>
    );
    footer = (
      <Button variant="secondary" onClick={download.cancel}>
        {t("models.cancel")}
      </Button>
    );
  } else if (view.phase === "ready") {
    extra = (
      <p role="status" className="text-sm text-success">
        {t("hinglish.ready")}
      </p>
    );
    footer = <Button onClick={close}>{t("hinglish.close")}</Button>;
  } else if (view.phase === "failed" || view.phase === "paused") {
    extra = (
      <p role="alert" className="text-sm text-danger">
        {view.message}
      </p>
    );
  }

  return (
    <Dialog
      open
      onOpenChange={(o) => {
        if (!o) close();
      }}
      title={t("hinglish.offerTitle")}
      description={t("hinglish.offerBody", { size: formatWindowsSize(entry.sizeBytes) })}
      footer={footer}
    >
      {extra}
    </Dialog>
  );
}
