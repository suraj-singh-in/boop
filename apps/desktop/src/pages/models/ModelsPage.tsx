import { useEffect, useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CircleAlert, Download, FolderOpen, Gauge, Trash2 } from "lucide-react";
import { PageHeader } from "@/components/PageHeader";
import { toast } from "@/components/toast/toastStore";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { EmptyState } from "@/components/ui/EmptyState";
import { PathField } from "@/components/ui/PathField";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { Select } from "@/components/ui/Select";
import { Skeleton } from "@/components/ui/Skeleton";
import { Table, type TableColumn } from "@/components/ui/Table";
import { DownloadConfirmDialog } from "@/features/models/DownloadConfirmDialog";
import { downloadPercent, progressText } from "@/features/models/downloadState";
import { MODEL_KEYS } from "@/features/models/modelKeys";
import { useModelDownload } from "@/features/models/useModelDownload";
import { formatEta } from "@/lib/format/duration";
import {
  activateModel,
  deleteModel,
  getModelCatalogue,
  getModelRecommendations,
  getModelRoot,
  listInstalledModels,
  openModelFolder,
  runBenchmark,
  setModelRoot,
} from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";
import type { CatalogueEntry } from "@/lib/ipc/generated/CatalogueEntry";
import type { InstalledModel } from "@/lib/ipc/generated/InstalledModel";
import { formatWindowsSize } from "@/lib/format/bytes";
import { languageTag, tierTag } from "@/pages/onboarding/modelChoice";
import {
  availableModels,
  backendLabel,
  describeSpeed,
  modelName,
  rtfLabel,
  statusLabel,
  type LanguageFilter,
  type TierFilter,
} from "./modelsView";

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  const id = `models-${title.toLowerCase().replace(/\s+/g, "-")}`;
  return (
    <section aria-labelledby={id} className="mb-8">
      <h2 id={id} className="mb-3 text-base font-semibold text-text">
        {title}
      </h2>
      {children}
    </section>
  );
}

/** S11 — recommendation, installed models, catalogue, downloads and the model folder. */
export function ModelsPage() {
  const queryClient = useQueryClient();
  const rec = useQuery({
    queryKey: MODEL_KEYS.recommendations,
    queryFn: () => getModelRecommendations({ preference: "balanced" }),
  });
  const catalogue = useQuery({ queryKey: MODEL_KEYS.catalogue, queryFn: getModelCatalogue });
  const installed = useQuery({ queryKey: MODEL_KEYS.installed, queryFn: listInstalledModels });
  const root = useQuery({ queryKey: MODEL_KEYS.root, queryFn: getModelRoot });
  const download = useModelDownload();

  const [language, setLanguage] = useState<LanguageFilter>("all");
  const [tier, setTier] = useState<TierFilter>("all");
  const [toConfirm, setToConfirm] = useState<CatalogueEntry | null>(null);
  const [toDelete, setToDelete] = useState<InstalledModel | null>(null);

  const refreshInstalled = () =>
    void queryClient.invalidateQueries({ queryKey: MODEL_KEYS.installed });

  const activate = useMutation({
    mutationFn: (id: string) => activateModel(id),
    onSuccess: () => {
      refreshInstalled();
      toast.success("Model switched. The next dictation uses it.");
    },
    onError: (e) => toast.error(errorMessage(e)),
  });
  const remove = useMutation({
    mutationFn: (id: string) => deleteModel(id),
    onSuccess: () => {
      setToDelete(null);
      refreshInstalled();
      void queryClient.invalidateQueries({ queryKey: MODEL_KEYS.root });
      toast.success("Model deleted.");
    },
  });
  const changeRoot = useMutation({
    mutationFn: (path: string) => setModelRoot(path),
    onSuccess: (info) => {
      queryClient.setQueryData(MODEL_KEYS.root, info);
      toast.success("New downloads go to the new folder.");
    },
  });
  const bench = useMutation({
    mutationFn: (id: string) => runBenchmark(id),
    onSuccess: (b, id) => {
      refreshInstalled();
      void queryClient.invalidateQueries({ queryKey: MODEL_KEYS.recommendations });
      toast.success(`${modelName(id, catalogue.data)}: ${describeSpeed(b.rtf, b.backend)}`);
    },
    onError: (e) => toast.error(`Speed test failed: ${errorMessage(e)}`),
  });
  const openFolder = useMutation({
    mutationFn: () => openModelFolder(),
    onError: (e) => toast.error(errorMessage(e)),
  });

  // A finished download appears under Installed.
  const { view } = download;
  useEffect(() => {
    if (view.phase === "ready") {
      void queryClient.invalidateQueries({ queryKey: MODEL_KEYS.installed });
      void queryClient.invalidateQueries({ queryKey: MODEL_KEYS.root });
    }
  }, [view.phase, queryClient]);

  const available = useMemo(
    () => availableModels(catalogue.data ?? [], installed.data ?? [], language, tier),
    [catalogue.data, installed.data, language, tier],
  );
  const busy = view.phase === "starting" || view.phase === "active";
  const downloadingId = view.phase !== "idle" ? view.artifactId : null;
  const top = rec.data?.recommended;
  const topInstalled = installed.data?.find((m) => m.artifactId === top?.artifactId);

  const installedColumns: TableColumn<InstalledModel>[] = [
    {
      id: "active",
      header: "Use",
      cell: (m) => (
        <input
          type="radio"
          name="active-model"
          className="accent-primary"
          aria-label={`Use ${modelName(m.artifactId, catalogue.data)}`}
          checked={m.isActive}
          disabled={m.status !== "installed" || activate.isPending}
          onChange={() => activate.mutate(m.artifactId)}
        />
      ),
    },
    {
      id: "name",
      header: "Model",
      cell: (m) => modelName(m.artifactId, catalogue.data),
      sortValue: (m) => modelName(m.artifactId, catalogue.data),
    },
    {
      id: "size",
      header: "Size",
      align: "right",
      cell: (m) => formatWindowsSize(m.sizeBytes),
      sortValue: (m) => m.sizeBytes,
    },
    { id: "backend", header: "Runs on", cell: (m) => backendLabel(m.benchmark?.backend) },
    {
      id: "speed",
      header: "Speed",
      cell: (m) => rtfLabel(m.benchmark?.rtf),
      sortValue: (m) => m.benchmark?.rtf ?? Number.MAX_VALUE,
    },
    {
      id: "status",
      header: "Status",
      cell: (m) => (
        <span className="flex flex-wrap gap-1">
          {m.status === "installed" ? (
            <Badge variant={m.isActive ? "success" : "neutral"}>{statusLabel(m)}</Badge>
          ) : (
            <Badge variant="warning">{statusLabel(m)}</Badge>
          )}
          {m.isCustom && <Badge variant="warning">Unverified</Badge>}
        </span>
      ),
    },
    {
      id: "actions",
      header: "Actions",
      cell: (m) => (
        <span className="flex gap-1">
          <Button
            variant="ghost"
            size="sm"
            icon={<Gauge className="h-4 w-4" />}
            disabled={
              m.status !== "installed" || (bench.isPending && bench.variables !== m.artifactId)
            }
            loading={bench.isPending && bench.variables === m.artifactId}
            aria-label={`Test speed of ${modelName(m.artifactId, catalogue.data)}`}
            onClick={() => bench.mutate(m.artifactId)}
          >
            Benchmark
          </Button>
          <Button
            variant="ghost"
            size="sm"
            icon={<Trash2 className="h-4 w-4" />}
            disabled={m.isActive}
            title={m.isActive ? "Switch to another model before deleting this one." : undefined}
            aria-label={`Delete ${modelName(m.artifactId, catalogue.data)}`}
            onClick={() => setToDelete(m)}
          >
            Delete
          </Button>
        </span>
      ),
    },
  ];

  const availableColumns: TableColumn<CatalogueEntry>[] = [
    { id: "name", header: "Model", cell: (e) => e.displayName, sortValue: (e) => e.displayName },
    { id: "language", header: "Language", cell: (e) => languageTag(e) },
    { id: "tier", header: "Type", cell: (e) => tierTag(e.tier) },
    {
      id: "size",
      header: "Size",
      align: "right",
      cell: (e) => formatWindowsSize(e.sizeBytes),
      sortValue: (e) => e.sizeBytes,
    },
    {
      id: "get",
      header: "Download",
      cell: (e) => (
        <Button
          variant="secondary"
          size="sm"
          icon={<Download className="h-4 w-4" />}
          disabled={busy}
          aria-label={`Download ${e.displayName}`}
          onClick={() => setToConfirm(e)}
        >
          Download
        </Button>
      ),
    },
  ];

  const loadError = installed.error ?? catalogue.error;

  return (
    <>
      <PageHeader title="Models" description="Speech models on this computer." />

      {top && (
        <Section title="Recommended for this computer">
          <div className="flex flex-wrap items-center justify-between gap-3 rounded-card border border-primary bg-selected p-4">
            <div className="min-w-0">
              <p className="font-medium text-text">{top.displayName}</p>
              <p className="text-sm text-text-secondary">
                {top.reasons[0] ?? `${tierTag(top.tier)} · ${formatWindowsSize(top.sizeBytes)}`}
              </p>
            </div>
            {topInstalled?.isActive ? (
              <Badge variant="success">In use</Badge>
            ) : topInstalled ? (
              <Button variant="secondary" onClick={() => activate.mutate(top.artifactId)}>
                Use it
              </Button>
            ) : (
              <Button
                disabled={busy}
                onClick={() => {
                  const entry = catalogue.data?.find((e) => e.id === top.artifactId);
                  if (entry) setToConfirm(entry);
                }}
              >
                Download {formatWindowsSize(top.sizeBytes)}
              </Button>
            )}
          </div>
        </Section>
      )}

      {downloadingId && (
        <Section title="Downloads">
          <DownloadStatus name={modelName(downloadingId, catalogue.data)} download={download} />
        </Section>
      )}

      <Section title="Installed">
        {installed.isPending || catalogue.isPending ? (
          <Skeleton height={96} />
        ) : loadError ? (
          <EmptyState
            icon={<CircleAlert />}
            title="Couldn't load models"
            description={errorMessage(loadError)}
            action={
              <Button
                variant="secondary"
                onClick={() => {
                  void installed.refetch();
                  void catalogue.refetch();
                }}
              >
                Try again
              </Button>
            }
          />
        ) : (
          <Table
            caption="Installed models"
            columns={installedColumns}
            rows={installed.data ?? []}
            rowKey={(m) => m.artifactId}
            emptyMessage="No models yet. Download one below."
          />
        )}
      </Section>

      <Section title="Available">
        <div className="mb-3 flex flex-wrap gap-3">
          <Select
            label="Language"
            value={language}
            onChange={(e) => setLanguage(e.target.value as LanguageFilter)}
            options={[
              { value: "all", label: "All" },
              { value: "english", label: "English" },
              { value: "multilingual", label: "Multilingual" },
            ]}
          />
          <Select
            label="Type"
            value={tier}
            onChange={(e) => setTier(e.target.value as TierFilter)}
            options={[
              { value: "all", label: "All" },
              { value: "fast", label: "Fast" },
              { value: "balanced", label: "Balanced" },
              { value: "quality", label: "Quality" },
            ]}
          />
        </div>
        {catalogue.isPending ? (
          <Skeleton height={160} />
        ) : (
          <Table
            caption="Available models"
            columns={availableColumns}
            rows={available}
            rowKey={(e) => e.id}
            emptyMessage="Every model that matches is already installed."
          />
        )}
      </Section>

      <Section title="Model folder">
        <PathField
          label="Download folder"
          value={root.data?.current ?? ""}
          disabled={busy || changeRoot.isPending}
          onChange={(p) => changeRoot.mutate(p)}
          hint={
            root.data?.freeBytes !== undefined
              ? `${formatWindowsSize(root.data.freeBytes)} free`
              : undefined
          }
          error={changeRoot.error ? errorMessage(changeRoot.error) : undefined}
        />
        <p className="mt-2 text-sm text-text-muted">
          Changing the folder affects new downloads. Models you already have stay where they are and
          keep working.
        </p>
        <Button
          variant="ghost"
          className="mt-2"
          icon={<FolderOpen className="h-4 w-4" />}
          onClick={() => openFolder.mutate()}
        >
          Open in Explorer
        </Button>
      </Section>

      {toConfirm && (
        <DownloadConfirmDialog
          open
          onOpenChange={(open) => !open && setToConfirm(null)}
          displayName={toConfirm.displayName}
          sizeBytes={toConfirm.sizeBytes}
          folder={root.data?.current ?? ""}
          entry={toConfirm}
          onConfirm={() => download.start(toConfirm.id)}
        />
      )}

      <Dialog
        open={toDelete !== null}
        onOpenChange={(open) => !open && setToDelete(null)}
        title={`Delete ${toDelete ? modelName(toDelete.artifactId, catalogue.data) : "model"}?`}
        description={
          toDelete
            ? `Frees ${formatWindowsSize(toDelete.sizeBytes)}. You can download it again later.`
            : undefined
        }
        footer={
          <>
            <Button variant="ghost" onClick={() => setToDelete(null)}>
              Cancel
            </Button>
            <Button
              variant="danger"
              loading={remove.isPending}
              onClick={() => toDelete && remove.mutate(toDelete.artifactId)}
            >
              Delete
            </Button>
          </>
        }
      >
        {remove.isError && (
          <p role="alert" className="text-sm text-danger">
            {errorMessage(remove.error)}
          </p>
        )}
      </Dialog>
    </>
  );
}

function DownloadStatus({
  name,
  download,
}: {
  name: string;
  download: ReturnType<typeof useModelDownload>;
}) {
  const { view } = download;
  if (view.phase === "active") {
    const p = view.progress;
    const pct = downloadPercent(p);
    return (
      <div className="flex flex-col gap-2 rounded-card border border-border p-4" aria-live="polite">
        <p className="font-medium text-text">{name}</p>
        <ProgressBar label={`Downloading ${name}`} value={pct} />
        <div className="flex items-center justify-between gap-3 text-sm text-text-secondary">
          <span>{progressText(p, formatEta)}</span>
          <Button variant="secondary" size="sm" onClick={download.cancel}>
            Cancel
          </Button>
        </div>
      </div>
    );
  }
  if (view.phase === "starting") {
    return <ProgressBar label={`Starting download of ${name}`} />;
  }
  if (view.phase === "ready") {
    return (
      <p role="status" className="text-sm text-success">
        {name} is installed. Select it under Installed to use it.
      </p>
    );
  }
  if (view.phase === "paused") {
    return (
      <div className="flex items-center justify-between gap-3">
        <p role="status" className="text-sm text-warning">
          {name}: download paused — {view.message}
        </p>
        <Button onClick={() => download.start(view.artifactId)}>Resume</Button>
      </div>
    );
  }
  if (view.phase === "failed") {
    return (
      <div className="flex items-center justify-between gap-3">
        <p role="alert" className="text-sm text-danger">
          {name}: {view.message}
        </p>
        <Button variant="secondary" onClick={download.reset}>
          Dismiss
        </Button>
      </div>
    );
  }
  return null;
}
