import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { getDiagnostics, getHardwareProfile, openFolder } from "@/lib/ipc/commands";
import type { DiagnosticsFolder } from "@/lib/ipc/commands";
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
      setNote("Copied to the clipboard.");
    } catch {
      setNote("Could not copy to the clipboard.");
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
        ["Data folder", "data", d.dataFolder],
        ["Log folder", "logs", d.logFolder],
        ["Model folder", "models", d.modelFolder],
      ]
    : [];

  return (
    <Dialog
      open={open}
      onOpenChange={(o) => {
        setOpen(o);
        if (!o) setNote(null);
      }}
      title="Diagnostics"
      description="Technical details for troubleshooting. Nothing you dictated is included."
      footer={
        <>
          <span role="status" className="mr-auto self-center text-xs text-text-muted">
            {note}
          </span>
          <Button variant="secondary" onClick={() => void copy()} disabled={!d}>
            Copy diagnostics
          </Button>
          <Button onClick={() => setOpen(false)}>Close</Button>
        </>
      }
    >
      {diag.isError ? (
        <p role="alert">Could not load diagnostics.</p>
      ) : !d ? (
        <p>Loading…</p>
      ) : (
        <div className="flex flex-col gap-4">
          <dl>
            <Row label="App version">{d.appVersion}</Row>
            {hw.data && (
              <>
                <Row label="OS">{osLine(hw.data)}</Row>
                <Row label="CPU">{cpuLine(hw.data)}</Row>
                <Row label="RAM">{ramLine(hw.data)}</Row>
                <Row label="GPUs">
                  {gpuLines(hw.data).length > 0 ? gpuLines(hw.data).join("; ") : "none found"}
                </Row>
              </>
            )}
          </dl>
          <dl>
            <Row label="Provider">{d.activeProviderId}</Row>
            <Row label="Model">{d.activeModelId ?? "none"}</Row>
            <Row label="Compute device">{d.computeDevice}</Row>
            <Row label="Language">{d.language}</Row>
            <Row label="Local-only">{d.localOnly ? "on" : "off"}</Row>
          </dl>
          <ul className="flex flex-col gap-1">
            {folders.map(([label, kind, path]) => (
              <li key={kind} className="flex items-center gap-2">
                <span className="w-28 shrink-0 text-text-muted">{label}</span>
                <code className="min-w-0 flex-1 text-xs break-all">{path}</code>
                <Button
                  size="sm"
                  variant="secondary"
                  aria-label={`Open ${label.toLowerCase()}`}
                  onClick={() => void openIt(kind)}
                >
                  Open
                </Button>
              </li>
            ))}
          </ul>
          <section aria-label="Recent log lines">
            <h3 className="mb-1 font-medium">Recent log lines</h3>
            <pre className="max-h-48 overflow-auto rounded-sm bg-surface-muted p-2 text-xs whitespace-pre-wrap">
              {d.logLines.length > 0 ? d.logLines.join("\n") : "No lines yet."}
            </pre>
          </section>
        </div>
      )}
    </Dialog>
  );
}
