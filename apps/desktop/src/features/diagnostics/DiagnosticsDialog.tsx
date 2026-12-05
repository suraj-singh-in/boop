import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { getDiagnostics, getHardwareProfile, openFolder } from "@/lib/ipc/commands";
import type { DiagnosticsFolder } from "@/lib/ipc/commands";
import { useT } from "@/i18n";
import { errorMessage } from "@/lib/ipc/errors";
import { cpuLine, diagnosticsText, gpuLines, osLine, ramLine } from "./diagnosticsText";

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex gap-3 py-0.5">
      <dt className="w-28 shrink-0 text-text-muted">{label}</dt>
      <dd className="min-w-0 break-words">{children}</dd>
    </div>
  );
}

/** Debug panel (T-118), opened with Ctrl+Shift+D from anywhere in the main window. */
export function DiagnosticsDialog() {
  const t = useT();
  const [open, setOpen] = useState(false);
  const [note, setNote] = useState<string | null>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.shiftKey && !e.altKey && e.key.toLowerCase() === "d") {
        e.preventDefault();
        setOpen((o) => !o);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const diag = useQuery({
    queryKey: ["diagnostics"],
    queryFn: getDiagnostics,
    enabled: open,
    gcTime: 0,
  });
  const hw = useQuery({
    queryKey: ["hardware-profile"],
    queryFn: getHardwareProfile,
    enabled: open,
  });

  const d = diag.data;

  const copy = async () => {
    if (!d) return;
    try {
      await navigator.clipboard.writeText(diagnosticsText(d, hw.data));
      setNote(t("diagnostics.copied"));
    } catch {
      setNote(t("diagnostics.copyFailed"));
    }
  };

  const openIt = async (kind: DiagnosticsFolder) => {
    try {
      await openFolder(kind);
      setNote(null);
    } catch (e) {
      setNote(errorMessage(e));
    }
  };

  const folders: [string, DiagnosticsFolder, string][] = d
    ? [
        [t("diagnostics.dataFolder"), "data", d.dataFolder],
        [t("diagnostics.logFolder"), "logs", d.logFolder],
        [t("diagnostics.modelFolder"), "models", d.modelFolder],
      ]
    : [];

  return (
    <Dialog
      open={open}
      onOpenChange={(o) => {
        setOpen(o);
        if (!o) setNote(null);
      }}
      title={t("diagnostics.title")}
      description={t("diagnostics.description")}
      footer={
        <>
          <span role="status" className="mr-auto self-center text-xs text-text-muted">
            {note}
          </span>
          <Button variant="secondary" onClick={() => void copy()} disabled={!d}>
            {t("diagnostics.copy")}
          </Button>
          <Button onClick={() => setOpen(false)}>{t("diagnostics.close")}</Button>
        </>
      }
    >
      {diag.isError ? (
        <p role="alert">{t("diagnostics.loadError")}</p>
      ) : !d ? (
        <p>{t("diagnostics.loading")}</p>
      ) : (
        <div className="flex flex-col gap-4">
          <dl>
            <Row label={t("diagnostics.appVersion")}>{d.appVersion}</Row>
            {hw.data && (
              <>
                <Row label={t("diagnostics.os")}>{osLine(hw.data)}</Row>
                <Row label={t("diagnostics.cpu")}>{cpuLine(hw.data)}</Row>
                <Row label={t("diagnostics.ram")}>{ramLine(hw.data)}</Row>
                <Row label={t("diagnostics.gpus")}>
                  {gpuLines(hw.data).length > 0
                    ? gpuLines(hw.data).join("; ")
                    : t("diagnostics.noneFound")}
                </Row>
              </>
            )}
          </dl>
          <dl>
            <Row label={t("diagnostics.provider")}>{d.activeProviderId}</Row>
            <Row label={t("diagnostics.model")}>{d.activeModelId ?? t("diagnostics.none")}</Row>
            <Row label={t("diagnostics.computeDevice")}>{d.computeDevice}</Row>
            <Row label={t("diagnostics.language")}>{d.language}</Row>
            <Row label={t("diagnostics.localOnly")}>
              {d.localOnly ? t("diagnostics.on") : t("diagnostics.off")}
            </Row>
          </dl>
          <ul className="flex flex-col gap-1">
            {folders.map(([label, kind, path]) => (
              <li key={kind} className="flex items-center gap-2">
                <span className="w-28 shrink-0 text-text-muted">{label}</span>
                <code className="min-w-0 flex-1 text-xs break-all">{path}</code>
                <Button
                  size="sm"
                  variant="secondary"
                  aria-label={t("diagnostics.openFolder", { folder: label.toLowerCase() })}
                  onClick={() => void openIt(kind)}
                >
                  {t("diagnostics.open")}
                </Button>
              </li>
            ))}
          </ul>
          <section aria-label={t("diagnostics.recentLogs")}>
            <h3 className="mb-1 font-medium">{t("diagnostics.recentLogs")}</h3>
            <pre className="max-h-48 overflow-auto rounded-sm bg-surface-muted p-2 text-xs whitespace-pre-wrap">
              {d.logLines.length > 0 ? d.logLines.join("\n") : t("diagnostics.noLines")}
            </pre>
          </section>
        </div>
      )}
    </Dialog>
  );
}
