import { CircleCheck, Download, TriangleAlert } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { useT } from "@/i18n";
import type { CatalogueEntry } from "@/lib/ipc/generated/CatalogueEntry";
import { formatWindowsSize } from "@/lib/format/bytes";

export interface DownloadConfirmDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  displayName: string;
  sizeBytes: number;
  folder: string;
  entry: CatalogueEntry | undefined;
  onConfirm: () => void;
}

/** D3 — what will be downloaded, from where, under which licence, and how it is checked. */
export function DownloadConfirmDialog({
  open,
  onOpenChange,
  displayName,
  sizeBytes,
  folder,
  entry,
  onConfirm,
}: DownloadConfirmDialogProps) {
  const t = useT();
  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={t("downloadConfirm.title", { name: displayName })}
      description={t("downloadConfirm.description")}
      footer={
        <>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            {t("common.cancel")}
          </Button>
          <Button
            icon={<Download className="h-4 w-4" />}
            onClick={() => {
              onOpenChange(false);
              onConfirm();
            }}
          >
            {t("models.download")}
          </Button>
        </>
      }
    >
      <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
        <dt className="text-text-muted">{t("downloadConfirm.size")}</dt>
        <dd>{formatWindowsSize(sizeBytes)}</dd>
        <dt className="text-text-muted">{t("downloadConfirm.folder")}</dt>
        <dd className="break-all font-mono">{folder}</dd>
        <dt className="text-text-muted">{t("downloadConfirm.source")}</dt>
        <dd>
          {entry ? `${entry.sourceName} (${entry.downloadHost})` : t("downloadConfirm.unknown")}
        </dd>
        {entry?.cpuOnly && (
          <>
            <dt className="text-text-muted">{t("downloadConfirm.runsOn")}</dt>
            <dd>{t("downloadConfirm.runsOnCpu")}</dd>
          </>
        )}
        <dt className="text-text-muted">{t("downloadConfirm.license")}</dt>
        <dd>{entry?.license ?? t("downloadConfirm.unknown")}</dd>
        <dt className="text-text-muted">{t("downloadConfirm.checksum")}</dt>
        <dd className="flex items-center gap-1">
          {entry?.hasChecksum ? (
            <>
              <CircleCheck aria-hidden="true" className="h-4 w-4 text-success" />
              {t("downloadConfirm.verified")}
            </>
          ) : (
            <>
              <TriangleAlert aria-hidden="true" className="h-4 w-4 text-warning" />
              {t("downloadConfirm.noChecksum")}
            </>
          )}
        </dd>
      </dl>
    </Dialog>
  );
}
