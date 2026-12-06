import { useEffect, useId, useMemo, useState } from "react";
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
import { useLanguage, useT } from "@/i18n";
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
import { backendText } from "@/i18n/backendText";

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  const id = useId();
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
  const t = useT();
  const lang = useLanguage();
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
      toast.success(t("models.switched"));
    },
    onError: (e) => toast.error(errorMessage(e)),
  });
  const remove = useMutation({
    mutationFn: (id: string) => deleteModel(id),
    onSuccess: () => {
      setToDelete(null);
      refreshInstalled();
      void queryClient.invalidateQueries({ queryKey: MODEL_KEYS.root });
      toast.success(t("models.deleted"));
    },
  });
  const changeRoot = useMutation({
    mutationFn: (path: string) => setModelRoot(path),
    onSuccess: (info) => {
      queryClient.setQueryData(MODEL_KEYS.root, info);
      toast.success(t("models.newFolder"));
    },
  });
  const bench = useMutation({
    mutationFn: (id: string) => runBenchmark(id),
    onSuccess: (b, id) => {
      refreshInstalled();
      void queryClient.invalidateQueries({ queryKey: MODEL_KEYS.recommendations });
      toast.success(
        t("models.speedResult", {
          name: modelName(id, catalogue.data, lang),
          result: describeSpeed(b.rtf, b.backend, lang),
        }),
      );
    },
    onError: (e) => toast.error(t("models.speedFailed", { error: errorMessage(e) })),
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
      header: t("models.colUse"),
      cell: (m) => (
        <input
          type="radio"
          name="active-model"
          className="accent-primary"
          aria-label={t("models.useLabel", { name: modelName(m.artifactId, catalogue.data, lang) })}
          checked={m.isActive}
          disabled={m.status !== "installed" || activate.isPending}
          onChange={() => activate.mutate(m.artifactId)}
        />
      ),
    },
    {
      id: "name",
      header: t("models.colModel"),
      cell: (m) => modelName(m.artifactId, catalogue.data, lang),
      sortValue: (m) => modelName(m.artifactId, catalogue.data, lang),
    },
    {
      id: "size",
      header: t("models.colSize"),
      align: "right",
      cell: (m) => formatWindowsSize(m.sizeBytes),
      sortValue: (m) => m.sizeBytes,
    },
    {
      id: "backend",
      header: t("models.colRunsOn"),
      cell: (m) =>
        backendLabel(
          catalogue.data?.find((e) => e.id === m.artifactId)?.cpuOnly
            ? "cpu"
            : m.benchmark?.backend,
          lang,
        ),
    },
    {
      id: "speed",
      header: t("models.colSpeed"),
      cell: (m) => rtfLabel(m.benchmark?.rtf, lang),
      sortValue: (m) => m.benchmark?.rtf ?? Number.MAX_VALUE,
    },
    {
      id: "status",
      header: t("models.colStatus"),
      cell: (m) => (
        <span className="flex flex-wrap gap-1">
          {m.status === "installed" ? (
            <Badge variant={m.isActive ? "success" : "neutral"}>{statusLabel(m, lang)}</Badge>
          ) : (
            <Badge variant="warning">{statusLabel(m, lang)}</Badge>
          )}
          {m.isCustom && <Badge variant="warning">{t("models.unverified")}</Badge>}
        </span>
      ),
    },
    {
      id: "actions",
      header: t("models.colActions"),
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
            aria-label={t("models.testSpeedLabel", {
              name: modelName(m.artifactId, catalogue.data, lang),
            })}
            onClick={() => bench.mutate(m.artifactId)}
          >
            {t("models.benchmark")}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            icon={<Trash2 className="h-4 w-4" />}
            disabled={m.isActive}
            title={m.isActive ? t("models.deleteBlocked") : undefined}
            aria-label={t("models.deleteLabel", {
              name: modelName(m.artifactId, catalogue.data, lang),
            })}
            onClick={() => setToDelete(m)}
          >
            {t("models.delete")}
          </Button>
        </span>
      ),
    },
  ];

  const availableColumns: TableColumn<CatalogueEntry>[] = [
    {
      id: "name",
      header: t("models.colModel"),
      cell: (e) =>
        e.cpuOnly ? (
          <span className="flex flex-col">
            {e.displayName}
            <span className="text-xs text-text-secondary">{t("models.runsOnCpu")}</span>
          </span>
        ) : (
          e.displayName
        ),
      sortValue: (e) => e.displayName,
    },
    { id: "language", header: t("models.colLanguage"), cell: (e) => languageTag(e) },
    { id: "tier", header: t("models.colType"), cell: (e) => tierTag(e.tier) },
    {
      id: "size",
      header: t("models.colSize"),
      align: "right",
      cell: (e) => formatWindowsSize(e.sizeBytes),
      sortValue: (e) => e.sizeBytes,
    },
    {
      id: "get",
      header: t("models.colDownload"),
      cell: (e) => (
        <Button
          variant="secondary"
          size="sm"
          icon={<Download className="h-4 w-4" />}
          disabled={busy}
          aria-label={t("models.downloadLabel", { name: e.displayName })}
          onClick={() => setToConfirm(e)}
        >
          {t("models.download")}
        </Button>
      ),
    },
  ];

  const loadError = installed.error ?? catalogue.error;

  return (
    <>
      <PageHeader title={t("models.title")} description={t("models.description")} />

      {top && (
        <Section title={t("models.recommended")}>
          <div className="flex flex-wrap items-center justify-between gap-3 rounded-card border border-primary bg-selected p-4">
            <div className="min-w-0">
              <p className="font-medium text-text">{top.displayName}</p>
              <p className="text-sm text-text-secondary">
                {top.reasons[0]
                  ? backendText(top.reasons[0], lang)
                  : `${tierTag(top.tier)} · ${formatWindowsSize(top.sizeBytes)}`}
              </p>
            </div>
            {topInstalled?.isActive ? (
              <Badge variant="success">{t("models.inUse")}</Badge>
            ) : topInstalled ? (
              <Button variant="secondary" onClick={() => activate.mutate(top.artifactId)}>
                {t("models.useIt")}
              </Button>
            ) : (
              <Button
                disabled={busy}
                onClick={() => {
                  const entry = catalogue.data?.find((e) => e.id === top.artifactId);
                  if (entry) setToConfirm(entry);
                }}
              >
                {t("models.downloadSize", { size: formatWindowsSize(top.sizeBytes) })}
              </Button>
            )}
          </div>
        </Section>
      )}

      {downloadingId && (
        <Section title={t("models.downloads")}>
          <DownloadStatus
            name={modelName(downloadingId, catalogue.data, lang)}
            download={download}
          />
        </Section>
      )}

      <Section title={t("models.installed")}>
        {installed.isPending || catalogue.isPending ? (
          <Skeleton height={96} />
        ) : loadError ? (
          <EmptyState
            icon={<CircleAlert />}
            title={t("models.loadError")}
            description={errorMessage(loadError)}
            action={
              <Button
                variant="secondary"
                onClick={() => {
                  void installed.refetch();
                  void catalogue.refetch();
                }}
              >
                {t("common.tryAgain")}
              </Button>
            }
          />
        ) : (
          <Table
            caption={t("models.installedCaption")}
            columns={installedColumns}
            rows={installed.data ?? []}
            rowKey={(m) => m.artifactId}
            emptyMessage={t("models.installedEmpty")}
          />
        )}
      </Section>

      <Section title={t("models.available")}>
        <div className="mb-3 flex flex-wrap gap-3">
          <Select
            label={t("models.languageFilter")}
            value={language}
            onChange={(e) => setLanguage(e.target.value as LanguageFilter)}
            options={[
              { value: "all", label: t("models.all") },
              { value: "english", label: t("models.english") },
              { value: "multilingual", label: t("models.multilingual") },
            ]}
          />
          <Select
            label={t("models.typeFilter")}
            value={tier}
            onChange={(e) => setTier(e.target.value as TierFilter)}
            options={[
              { value: "all", label: t("models.all") },
              { value: "fast", label: t("models.fast") },
              { value: "balanced", label: t("models.balanced") },
              { value: "quality", label: t("models.quality") },
            ]}
          />
        </div>
        {catalogue.isPending ? (
          <Skeleton height={160} />
        ) : (
          <Table
            caption={t("models.availableCaption")}
            columns={availableColumns}
            rows={available}
            rowKey={(e) => e.id}
            emptyMessage={t("models.availableEmpty")}
          />
        )}
      </Section>

      <Section title={t("models.folder")}>
        <PathField
          label={t("models.downloadFolder")}
          value={root.data?.current ?? ""}
          disabled={busy || changeRoot.isPending}
          onChange={(p) => changeRoot.mutate(p)}
          hint={
            root.data?.freeBytes !== undefined
              ? t("models.freeSpace", { size: formatWindowsSize(root.data.freeBytes) })
              : undefined
          }
          error={changeRoot.error ? errorMessage(changeRoot.error) : undefined}
        />
        <p className="mt-2 text-sm text-text-muted">{t("models.folderNote")}</p>
        <Button
          variant="ghost"
          className="mt-2"
          icon={<FolderOpen className="h-4 w-4" />}
          onClick={() => openFolder.mutate()}
        >
          {t("models.openInExplorer")}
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
        title={t("models.deleteTitle", {
          name: toDelete
            ? modelName(toDelete.artifactId, catalogue.data, lang)
            : t("models.modelFallback"),
        })}
        description={
          toDelete
            ? t("models.deleteFrees", { size: formatWindowsSize(toDelete.sizeBytes) })
            : undefined
        }
        footer={
          <>
            <Button variant="ghost" onClick={() => setToDelete(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              variant="danger"
              loading={remove.isPending}
              onClick={() => toDelete && remove.mutate(toDelete.artifactId)}
            >
              {t("common.delete")}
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
  const t = useT();
  const { view } = download;
  if (view.phase === "active") {
    const p = view.progress;
    const pct = downloadPercent(p);
    return (
      <div className="flex flex-col gap-2 rounded-card border border-border p-4" aria-live="polite">
        <p className="font-medium text-text">{name}</p>
        <ProgressBar label={t("models.downloading", { name })} value={pct} />
        <div className="flex items-center justify-between gap-3 text-sm text-text-secondary">
          <span>{progressText(p, formatEta)}</span>
          <Button variant="secondary" size="sm" onClick={download.cancel}>
            {t("models.cancel")}
          </Button>
        </div>
      </div>
    );
  }
  if (view.phase === "starting") {
    return <ProgressBar label={t("models.starting", { name })} />;
  }
  if (view.phase === "ready") {
    return (
      <p role="status" className="text-sm text-success">
        {t("models.isInstalled", { name })}
      </p>
    );
  }
  if (view.phase === "paused") {
    return (
      <div className="flex items-center justify-between gap-3">
        <p role="status" className="text-sm text-warning">
          {t("models.paused", { name, message: view.message })}
        </p>
        <Button onClick={() => download.start(view.artifactId)}>{t("models.resume")}</Button>
      </div>
    );
  }
  if (view.phase === "failed") {
    return (
      <div className="flex items-center justify-between gap-3">
        <p role="alert" className="text-sm text-danger">
          {t("models.failed", { name, message: view.message })}
        </p>
        <Button variant="secondary" onClick={download.reset}>
          {t("models.dismiss")}
        </Button>
      </div>
    );
  }
  return null;
}
