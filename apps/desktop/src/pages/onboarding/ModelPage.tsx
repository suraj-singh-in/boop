import { useEffect, useMemo, useState, type ReactNode } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CircleAlert, CircleCheck, Cloud, Download, TriangleAlert } from "lucide-react";
import { useNavigate } from "react-router";
import { translate, useLanguage, useT } from "@/i18n";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { cx } from "@/components/ui/cx";
import { EmptyState } from "@/components/ui/EmptyState";
import { PathField } from "@/components/ui/PathField";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { Skeleton } from "@/components/ui/Skeleton";
import { downloadPercent, progressText } from "@/features/models/downloadState";
import { DownloadConfirmDialog } from "@/features/models/DownloadConfirmDialog";
import { MODEL_KEYS } from "@/features/models/modelKeys";
import { useModelDownload } from "@/features/models/useModelDownload";
import { formatEta } from "@/lib/format/duration";
import {
  activateModel,
  getHardwareProfile,
  getModelCatalogue,
  getModelRecommendations,
  getModelRoot,
  listInstalledModels,
  setModelRoot,
} from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";
import type { CatalogueEntry } from "@/lib/ipc/generated/CatalogueEntry";
import type { ModelRecommendation } from "@/lib/ipc/generated/ModelRecommendation";
import { formatWindowsSize } from "@/lib/format/bytes";
import { HARDWARE_QUERY_KEY } from "./hardwareView";
import {
  backendSentence,
  downloadSizeLabel,
  languageTag,
  modelChoices,
  spaceError,
  tierTag,
  type ModelChoice,
} from "./modelChoice";
import { OnboardingStep } from "./OnboardingStep";
import { backendText } from "@/i18n/backendText";

/** The backend's confidence word ("high"…) in the app language. */
function confidenceLabel(value: string, t: ReturnType<typeof useT>): string {
  if (value === "high") return t("onboarding.model.confidenceHigh");
  if (value === "medium") return t("onboarding.model.confidenceMedium");
  if (value === "low") return t("onboarding.model.confidenceLow");
  return value;
}

function Tags({ model, entry }: { model: ModelRecommendation; entry?: CatalogueEntry }) {
  const lang = useLanguage();
  return (
    <span className="flex flex-wrap gap-1 text-xs text-text-secondary">
      {entry?.cpuOnly && (
        <span className="rounded-pill border border-border px-2 py-0.5">
          {translate(lang, "models.runsOnCpu")}
        </span>
      )}
      <span className="rounded-pill border border-border px-2 py-0.5">
        {languageTag(entry, lang)}
      </span>
      <span className="rounded-pill border border-border px-2 py-0.5">
        {tierTag(model.tier, lang)}
      </span>
      <span className="rounded-pill border border-border px-2 py-0.5">
        {downloadSizeLabel(model.sizeBytes)}
      </span>
    </span>
  );
}

function ChoiceCard({
  choice,
  entry,
  selected,
  onSelect,
  children,
}: {
  choice: ModelChoice;
  entry?: CatalogueEntry;
  selected: boolean;
  onSelect: () => void;
  children?: ReactNode;
}) {
  const large = choice.kind === "recommended";
  return (
    <label
      className={cx(
        "flex cursor-pointer flex-col gap-2 rounded-card border p-4",
        selected ? "border-primary bg-selected" : "border-border bg-surface hover:bg-surface-muted",
        large && "sm:col-span-2",
      )}
    >
      <span className="flex items-start gap-3">
        <input
          type="radio"
          name="model-choice"
          className="mt-1 accent-primary"
          checked={selected}
          onChange={onSelect}
          aria-describedby={`choice-${choice.model.artifactId}-tags`}
        />
        <span className="flex min-w-0 flex-1 flex-col gap-1">
          <span className="text-xs font-medium uppercase tracking-wide text-text-muted">
            {choice.label}
          </span>
          <span className={cx("font-medium text-text", large && "text-lg")}>
            {choice.model.displayName}
          </span>
          <span id={`choice-${choice.model.artifactId}-tags`}>
            <Tags model={choice.model} entry={entry} />
          </span>
        </span>
      </span>
      {children}
    </label>
  );
}

/** S4 — recommendation, folder, confirm (D3) and inline download progress (P0-04, P0-05). */
export function ModelPage() {
  const navigate = useNavigate();
  const t = useT();
  const lang = useLanguage();
  const queryClient = useQueryClient();
  const rec = useQuery({
    queryKey: MODEL_KEYS.recommendations,
    queryFn: () => getModelRecommendations({ preference: "balanced" }),
  });
  const catalogue = useQuery({ queryKey: MODEL_KEYS.catalogue, queryFn: getModelCatalogue });
  const root = useQuery({ queryKey: MODEL_KEYS.root, queryFn: getModelRoot });
  const installed = useQuery({ queryKey: MODEL_KEYS.installed, queryFn: listInstalledModels });
  const hardware = useQuery({ queryKey: HARDWARE_QUERY_KEY, queryFn: getHardwareProfile });
  const download = useModelDownload();

  const [picked, setPicked] = useState<string | null>(null);
  const [confirmOpen, setConfirmOpen] = useState(false);

  const changeRoot = useMutation({
    mutationFn: (path: string) => setModelRoot(path),
    onSuccess: (info) => queryClient.setQueryData(MODEL_KEYS.root, info),
  });
  const activate = useMutation({
    mutationFn: (artifactId: string) => activateModel(artifactId),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: MODEL_KEYS.installed }),
  });

  const choices = useMemo(
    () => (rec.data && catalogue.data ? modelChoices(rec.data, catalogue.data, lang) : []),
    [rec.data, catalogue.data, lang],
  );
  const entries = useMemo(
    () => new Map((catalogue.data ?? []).map((e) => [e.id, e])),
    [catalogue.data],
  );
  const selectedId = picked ?? choices[0]?.model.artifactId ?? null;
  const selected = choices.find((c) => c.model.artifactId === selectedId);
  const selectedEntry = selectedId ? entries.get(selectedId) : undefined;
  const installedRow = installed.data?.find(
    (m) => m.artifactId === selectedId && m.status === "installed",
  );

  // A finished download becomes the model Boop uses.
  const { view } = download;
  const { mutate: activateNow } = activate;
  useEffect(() => {
    if (view.phase === "ready") activateNow(view.artifactId);
  }, [view, activateNow]);

  const busy = view.phase === "starting" || view.phase === "active";
  const ready =
    (installedRow?.isActive ?? false) ||
    (view.phase === "ready" && view.artifactId === selectedId && activate.isSuccess);
  const anyActive = installed.data?.some((m) => m.isActive && m.status === "installed") ?? false;
  const noSpace = selected
    ? spaceError(selected.model.requiredDiskBytes, root.data?.freeBytes, lang)
    : null;

  const footer = (
    <>
      <Button
        variant="ghost"
        className="mr-auto"
        onClick={() => void navigate("/onboarding/ai")}
        disabled={busy}
      >
        {t("onboarding.model.skip")}
      </Button>
      <Button variant="ghost" onClick={() => void navigate("/onboarding/hardware")} disabled={busy}>
        {t("onboarding.back")}
      </Button>
      <Button onClick={() => void navigate("/onboarding/ai")} disabled={!ready && !anyActive}>
        {t("onboarding.continue")}
      </Button>
    </>
  );

  const loading = rec.isPending || catalogue.isPending;
  const loadError = rec.error ?? catalogue.error;

  let body: ReactNode;
  if (loading) {
    body = (
      <div aria-busy="true" className="flex flex-col gap-3">
        <Skeleton height={160} />
        <Skeleton height={72} />
      </div>
    );
  } else if (loadError) {
    body = (
      <EmptyState
        icon={<CircleAlert />}
        title={t("onboarding.model.loadError")}
        description={errorMessage(loadError)}
        action={
          <Button
            variant="secondary"
            onClick={() => {
              void rec.refetch();
              void catalogue.refetch();
            }}
          >
            {t("common.tryAgain")}
          </Button>
        }
      />
    );
  } else if (choices.length === 0) {
    body = (
      <EmptyState
        icon={<Cloud />}
        title={t("onboarding.model.noneTitle")}
        description={rec.data?.onlineMessage ?? t("onboarding.model.noneBody")}
        action={
          <Button onClick={() => void navigate("/settings/speech")}>
            {t("onboarding.model.setUpProvider")}
          </Button>
        }
      />
    );
  } else {
    body = (
      <div className="flex flex-col gap-5">
        {rec.data && rec.data.hardwareWarnings.length > 0 && (
          <ul className="flex flex-col gap-1 text-sm text-warning">
            {rec.data.hardwareWarnings.map((w) => (
              <li key={w} className="flex gap-2">
                <TriangleAlert aria-hidden="true" className="mt-0.5 h-4 w-4 shrink-0" />
                {w}
              </li>
            ))}
          </ul>
        )}
        <fieldset disabled={busy}>
          <legend className="sr-only">{t("onboarding.model.legend")}</legend>
          <div className="grid gap-3 sm:grid-cols-2">
            {choices.map((c) => (
              <ChoiceCard
                key={c.model.artifactId}
                choice={c}
                entry={entries.get(c.model.artifactId)}
                selected={c.model.artifactId === selectedId}
                onSelect={() => {
                  setPicked(c.model.artifactId);
                  if (view.phase !== "idle" && !busy) download.reset();
                }}
              >
                {c.kind === "recommended" && (
                  <div className="flex flex-col gap-2 pl-7 text-sm">
                    <p className="text-text-secondary">
                      {backendSentence(c.model, hardware.data, lang)}
                    </p>
                    {c.model.reasons.length > 0 && (
                      <div>
                        <p className="font-medium text-text">{t("onboarding.model.whyThis")}</p>
                        <ul className="list-disc pl-5 text-text-secondary">
                          {c.model.reasons.map((r) => (
                            <li key={r}>{backendText(r, lang)}</li>
                          ))}
                        </ul>
                      </div>
                    )}
                    {c.model.warnings.map((w) => (
                      <p key={w} className="flex gap-2 text-warning">
                        <TriangleAlert aria-hidden="true" className="mt-0.5 h-4 w-4 shrink-0" />
                        {backendText(w, lang)}
                      </p>
                    ))}
                    <span className="text-xs text-text-muted">
                      {t("onboarding.model.confidence", {
                        value: confidenceLabel(c.model.confidence, t),
                      })}
                    </span>
                  </div>
                )}
              </ChoiceCard>
            ))}
          </div>
        </fieldset>

        <div className="flex items-center justify-between gap-3 rounded-card border border-border p-4">
          <span className="flex items-center gap-3 text-sm">
            <Cloud aria-hidden="true" className="h-5 w-5 shrink-0 text-icon" />
            <span>
              <span className="block font-medium text-text">
                {t("onboarding.model.onlineTitle")}
              </span>
              <span className="text-text-muted">{t("onboarding.model.onlineBody")}</span>
            </span>
          </span>
          <Button variant="secondary" size="sm" onClick={() => void navigate("/settings/speech")}>
            {t("onboarding.model.setUp")}
          </Button>
        </div>

        <PathField
          label={t("models.folder")}
          value={root.data?.current ?? ""}
          disabled={busy || changeRoot.isPending}
          onChange={(path) => changeRoot.mutate(path)}
          hint={
            root.data?.freeBytes !== undefined
              ? t("models.freeSpace", { size: formatWindowsSize(root.data.freeBytes) })
              : undefined
          }
          error={(changeRoot.error ? errorMessage(changeRoot.error) : null) ?? noSpace ?? undefined}
        />

        <DownloadArea
          selected={selected}
          installed={Boolean(installedRow)}
          ready={ready}
          blocked={Boolean(noSpace) || !root.data}
          download={download}
          activateError={activate.error ? errorMessage(activate.error) : null}
          activating={activate.isPending}
          onDownload={() => setConfirmOpen(true)}
          onUseInstalled={() => selectedId && activate.mutate(selectedId)}
        />
      </div>
    );
  }

  return (
    <OnboardingStep
      step={4}
      title={t("onboarding.model.title")}
      description={t("onboarding.model.description")}
      footer={footer}
    >
      {body}
      {selected && (
        <DownloadConfirmDialog
          open={confirmOpen}
          onOpenChange={setConfirmOpen}
          displayName={selected.model.displayName}
          sizeBytes={selected.model.sizeBytes}
          folder={root.data?.current ?? ""}
          entry={selectedEntry}
          onConfirm={() => download.start(selected.model.artifactId)}
        />
      )}
    </OnboardingStep>
  );
}

function DownloadArea({
  selected,
  installed,
  ready,
  blocked,
  download,
  activateError,
  activating,
  onDownload,
  onUseInstalled,
}: {
  selected: ModelChoice | undefined;
  installed: boolean;
  ready: boolean;
  blocked: boolean;
  download: ReturnType<typeof useModelDownload>;
  activateError: string | null;
  activating: boolean;
  onDownload: () => void;
  onUseInstalled: () => void;
}) {
  const t = useT();
  if (!selected) return null;
  const { view } = download;
  const mine = view.phase !== "idle" && view.artifactId === selected.model.artifactId;

  if (ready) {
    return (
      <p role="status" className="flex items-center gap-2 text-sm text-success">
        <CircleCheck aria-hidden="true" className="h-4 w-4" />
        {t("onboarding.model.isReady", { name: selected.model.displayName })}
      </p>
    );
  }
  if (activateError) {
    return (
      <p role="alert" className="text-sm text-danger">
        {activateError}
      </p>
    );
  }
  if (installed) {
    return (
      <div className="flex items-center gap-3">
        <Badge variant="success">{t("models.installed")}</Badge>
        <Button loading={activating} onClick={onUseInstalled}>
          {t("onboarding.model.useThis")}
        </Button>
      </div>
    );
  }
  if (mine && view.phase === "active") {
    const p = view.progress;
    const pct = downloadPercent(p);
    return (
      <div className="flex flex-col gap-2" aria-live="polite">
        <ProgressBar
          label={t("models.downloading", { name: selected.model.displayName })}
          value={pct}
        />
        <div className="flex items-center justify-between gap-3 text-sm text-text-secondary">
          <span>{progressText(p, formatEta)}</span>
          <Button variant="secondary" size="sm" onClick={download.cancel}>
            {t("common.cancel")}
          </Button>
        </div>
      </div>
    );
  }
  if (mine && view.phase === "starting") {
    return <ProgressBar label={t("models.starting", { name: selected.model.displayName })} />;
  }
  if (mine && view.phase === "ready") {
    return <ProgressBar label={t("onboarding.model.activating")} />;
  }
  const size = downloadSizeLabel(selected.model.sizeBytes);
  if (mine && view.phase === "paused") {
    return (
      <div className="flex items-center justify-between gap-3">
        <p role="status" className="text-sm text-warning">
          {t("onboarding.model.paused", { message: view.message })}
        </p>
        <Button disabled={blocked} onClick={() => download.start(selected.model.artifactId)}>
          {t("models.resume")}
        </Button>
      </div>
    );
  }
  return (
    <div className="flex flex-col items-start gap-2">
      {mine && view.phase === "failed" && (
        <p role="alert" className="text-sm text-danger">
          {view.message}
        </p>
      )}
      <Button icon={<Download className="h-4 w-4" />} disabled={blocked} onClick={onDownload}>
        {t("models.downloadSize", { size })}
      </Button>
    </div>
  );
}
