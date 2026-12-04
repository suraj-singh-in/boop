import { useEffect, useMemo, useState, type ReactNode } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CircleAlert, CircleCheck, Cloud, Download, TriangleAlert } from "lucide-react";
import { useNavigate } from "react-router";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { cx } from "@/components/ui/cx";
import { Dialog } from "@/components/ui/Dialog";
import { EmptyState } from "@/components/ui/EmptyState";
import { PathField } from "@/components/ui/PathField";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { Skeleton } from "@/components/ui/Skeleton";
import { downloadPercent, stateLabel } from "@/features/models/downloadState";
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
import type { CatalogueEntry } from "@/lib/ipc/generated/CatalogueEntry";
import type { ModelRecommendation } from "@/lib/ipc/generated/ModelRecommendation";
import { HARDWARE_QUERY_KEY, formatWindowsSize } from "./hardwareView";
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

const errorText = (e: unknown) => (e instanceof Error ? e.message : "Something went wrong.");

const KEYS = {
  recommendations: ["model-recommendations", "balanced"],
  catalogue: ["model-catalogue"],
  root: ["model-root"],
  installed: ["installed-models"],
} as const;

function Tags({ model, entry }: { model: ModelRecommendation; entry?: CatalogueEntry }) {
  return (
    <span className="flex flex-wrap gap-1 text-xs text-text-secondary">
      <span className="rounded-pill border border-border px-2 py-0.5">{languageTag(entry)}</span>
      <span className="rounded-pill border border-border px-2 py-0.5">{tierTag(model.tier)}</span>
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
  const queryClient = useQueryClient();
  const rec = useQuery({
    queryKey: KEYS.recommendations,
    queryFn: () => getModelRecommendations({ preference: "balanced" }),
  });
  const catalogue = useQuery({ queryKey: KEYS.catalogue, queryFn: getModelCatalogue });
  const root = useQuery({ queryKey: KEYS.root, queryFn: getModelRoot });
  const installed = useQuery({ queryKey: KEYS.installed, queryFn: listInstalledModels });
  const hardware = useQuery({ queryKey: HARDWARE_QUERY_KEY, queryFn: getHardwareProfile });
  const download = useModelDownload();

  const [picked, setPicked] = useState<string | null>(null);
  const [confirmOpen, setConfirmOpen] = useState(false);

  const changeRoot = useMutation({
    mutationFn: (path: string) => setModelRoot(path),
    onSuccess: (info) => queryClient.setQueryData(KEYS.root, info),
  });
  const activate = useMutation({
    mutationFn: (artifactId: string) => activateModel(artifactId),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: KEYS.installed }),
  });

  const choices = useMemo(
    () => (rec.data && catalogue.data ? modelChoices(rec.data, catalogue.data) : []),
    [rec.data, catalogue.data],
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

  // A finished download becomes the model SayAI uses.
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
    ? spaceError(selected.model.requiredDiskBytes, root.data?.freeBytes)
    : null;

  const footer = (
    <>
      <Button
        variant="ghost"
        className="mr-auto"
        onClick={() => void navigate("/onboarding/try")}
        disabled={busy}
      >
        Skip for now
      </Button>
      <Button variant="ghost" onClick={() => void navigate("/onboarding/hardware")} disabled={busy}>
        Back
      </Button>
      <Button onClick={() => void navigate("/onboarding/try")} disabled={!ready && !anyActive}>
        Continue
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
        title="Couldn't load model suggestions"
        description={errorText(loadError)}
        action={
          <Button
            variant="secondary"
            onClick={() => {
              void rec.refetch();
              void catalogue.refetch();
            }}
          >
            Try again
          </Button>
        }
      />
    );
  } else if (choices.length === 0) {
    body = (
      <EmptyState
        icon={<Cloud />}
        title="No local model fits this computer"
        description={
          rec.data?.onlineMessage ??
          "This PC is short on memory or space for a local model. An online provider will work better."
        }
        action={
          <Button onClick={() => void navigate("/settings/speech")}>
            Set up an online provider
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
          <legend className="sr-only">Model</legend>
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
                    <p className="text-text-secondary">{backendSentence(c.model, hardware.data)}</p>
                    {c.model.reasons.length > 0 && (
                      <div>
                        <p className="font-medium text-text">Why this model</p>
                        <ul className="list-disc pl-5 text-text-secondary">
                          {c.model.reasons.map((r) => (
                            <li key={r}>{r}</li>
                          ))}
                        </ul>
                      </div>
                    )}
                    {c.model.warnings.map((w) => (
                      <p key={w} className="flex gap-2 text-warning">
                        <TriangleAlert aria-hidden="true" className="mt-0.5 h-4 w-4 shrink-0" />
                        {w}
                      </p>
                    ))}
                    <span className="text-xs text-text-muted">
                      Confidence: {c.model.confidence}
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
              <span className="block font-medium text-text">Use an online provider instead</span>
              <span className="text-text-muted">Bring your own key for Groq or OpenAI.</span>
            </span>
          </span>
          <Button variant="secondary" size="sm" onClick={() => void navigate("/settings/speech")}>
            Set up
          </Button>
        </div>

        <PathField
          label="Model folder"
          value={root.data?.current ?? ""}
          disabled={busy || changeRoot.isPending}
          onChange={(path) => changeRoot.mutate(path)}
          hint={
            root.data?.freeBytes !== undefined
              ? `${formatWindowsSize(root.data.freeBytes)} free`
              : undefined
          }
          error={(changeRoot.error ? errorText(changeRoot.error) : null) ?? noSpace ?? undefined}
        />

        <DownloadArea
          selected={selected}
          installed={Boolean(installedRow)}
          ready={ready}
          blocked={Boolean(noSpace) || !root.data}
          download={download}
          activateError={activate.error ? errorText(activate.error) : null}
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
      title="Choose a model"
      description="Our suggestion for this computer. You can change it later in Models."
      footer={footer}
    >
      {body}
      {selected && (
        <Dialog
          open={confirmOpen}
          onOpenChange={setConfirmOpen}
          title={`Download ${selected.model.displayName}?`}
          description="SayAI downloads the model once; after that it works offline."
          footer={
            <>
              <Button variant="ghost" onClick={() => setConfirmOpen(false)}>
                Cancel
              </Button>
              <Button
                icon={<Download className="h-4 w-4" />}
                onClick={() => {
                  setConfirmOpen(false);
                  download.start(selected.model.artifactId);
                }}
              >
                Download
              </Button>
            </>
          }
        >
          <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
            <dt className="text-text-muted">Size</dt>
            <dd>{downloadSizeLabel(selected.model.sizeBytes)}</dd>
            <dt className="text-text-muted">Folder</dt>
            <dd className="break-all font-mono">{root.data?.current}</dd>
            <dt className="text-text-muted">Source</dt>
            <dd>
              {selectedEntry
                ? `${selectedEntry.sourceName} (${selectedEntry.downloadHost})`
                : "Unknown"}
            </dd>
            <dt className="text-text-muted">License</dt>
            <dd>{selectedEntry?.license ?? "Unknown"}</dd>
            <dt className="text-text-muted">Checksum</dt>
            <dd className="flex items-center gap-1">
              {selectedEntry?.hasChecksum ? (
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
  if (!selected) return null;
  const { view } = download;
  const mine = view.phase !== "idle" && view.artifactId === selected.model.artifactId;

  if (ready) {
    return (
      <p role="status" className="flex items-center gap-2 text-sm text-success">
        <CircleCheck aria-hidden="true" className="h-4 w-4" />
        {selected.model.displayName} is ready.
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
        <Badge variant="success">Installed</Badge>
        <Button loading={activating} onClick={onUseInstalled}>
          Use this model
        </Button>
      </div>
    );
  }
  if (mine && view.phase === "active") {
    const p = view.progress;
    const pct = downloadPercent(p);
    const downloading = p.state === "downloading";
    return (
      <div className="flex flex-col gap-2" aria-live="polite">
        <ProgressBar label={`Downloading ${selected.model.displayName}`} value={pct} />
        <div className="flex items-center justify-between gap-3 text-sm text-text-secondary">
          <span>
            {stateLabel(p)}
            {downloading && pct !== undefined && ` · ${Math.floor(pct)}%`}
            {downloading &&
              p.bytesPerSecond !== undefined &&
              ` · ${(p.bytesPerSecond / 1e6).toFixed(1)} MB/s`}
            {downloading && ` · ${formatEta(p.etaSeconds ?? null)}`}
          </span>
          <Button variant="secondary" size="sm" onClick={download.cancel}>
            Cancel
          </Button>
        </div>
      </div>
    );
  }
  if (mine && view.phase === "starting") {
    return <ProgressBar label={`Starting download of ${selected.model.displayName}`} />;
  }
  if (mine && view.phase === "ready") {
    return <ProgressBar label="Activating model" />;
  }
  const size = downloadSizeLabel(selected.model.sizeBytes);
  if (mine && view.phase === "paused") {
    return (
      <div className="flex items-center justify-between gap-3">
        <p role="status" className="text-sm text-warning">
          Download paused — {view.message}
        </p>
        <Button disabled={blocked} onClick={() => download.start(selected.model.artifactId)}>
          Resume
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
        Download {size}
      </Button>
    </div>
  );
}
