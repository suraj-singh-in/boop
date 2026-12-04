import { CircleCheck, Download, TriangleAlert } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import type { CatalogueEntry } from "@/lib/ipc/generated/CatalogueEntry";
import { formatWindowsSize } from "@/pages/onboarding/hardwareView";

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
  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={`Download ${displayName}?`}
      description="SayAI downloads the model once; after that it works offline."
      footer={
        <>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            Cancel
          </Button>
          <Button
            icon={<Download className="h-4 w-4" />}
            onClick={() => {
              onOpenChange(false);
              onConfirm();
            }}
          >
            Download
          </Button>
        </>
      }
    >
      <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
        <dt className="text-text-muted">Size</dt>
        <dd>{formatWindowsSize(sizeBytes)}</dd>
        <dt className="text-text-muted">Folder</dt>
        <dd className="break-all font-mono">{folder}</dd>
        <dt className="text-text-muted">Source</dt>
        <dd>{entry ? `${entry.sourceName} (${entry.downloadHost})` : "Unknown"}</dd>
        <dt className="text-text-muted">License</dt>
        <dd>{entry?.license ?? "Unknown"}</dd>
        <dt className="text-text-muted">Checksum</dt>
        <dd className="flex items-center gap-1">
          {entry?.hasChecksum ? (
            <>
              <CircleCheck aria-hidden="true" className="h-4 w-4 text-success" />
              Verified after download (SHA-256)
            </>
          ) : (
            <>
              <TriangleAlert aria-hidden="true" className="h-4 w-4 text-warning" />
              No published checksum
            </>
          )}
        </dd>
      </dl>
    </Dialog>
  );
}
