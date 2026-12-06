import { useEffect, useId, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CircleAlert, CircleCheck, Download } from "lucide-react";
import { AI_PROVIDERS_KEY, OLLAMA_STATUS_KEY, SETTINGS_QUERY_KEY } from "@/app/queryKeys";
import { Button } from "@/components/ui/Button";
import { cx } from "@/components/ui/cx";
import { Input } from "@/components/ui/Input";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { Skeleton } from "@/components/ui/Skeleton";
import { useLanguage, useT } from "@/i18n";
import {
  installOllama,
  listAiProviders,
  ollamaStatus,
  pullOllamaModel,
  saveAiProvider,
  selectAiProvider,
  suggestAiModel,
} from "@/lib/ipc/commands";
import { onEvent, type EventMap } from "@/lib/ipc/events";
import { errorMessage } from "@/lib/ipc/errors";
import type { OllamaProgress } from "@/lib/ipc/generated/OllamaProgress";
import { chatModels, hasModel, isValidModelName, progressPercent, sizeLabel } from "./ollamaView";
import { backendText } from "@/i18n/backendText";

const OLLAMA_ID = "ollama";
const OLLAMA_NAME = "Ollama (this computer)";

/** The latest progress event of one kind; cleared with `reset`. */
function useProgress(name: "ollama_install_progress" | "ollama_pull_progress") {
  const [progress, setProgress] = useState<EventMap[typeof name] | null>(null);
  useEffect(() => {
    let off: (() => void) | undefined;
    let dead = false;
    void onEvent(name, setProgress).then((u) => {
      if (dead) u();
      else off = u;
    });
    return () => {
      dead = true;
      off?.();
    };
  }, [name]);
  return { progress, reset: () => setProgress(null) };
}

/** Makes the model Ollama's model for clean-up and other actions, and the default AI. */
async function applyOllamaModel(model: string): Promise<void> {
  const existing = (await listAiProviders()).find((p) => p.id === OLLAMA_ID);
  await saveAiProvider({
    id: OLLAMA_ID,
    kind: "openai_compatible_chat",
    displayName: existing?.displayName ?? OLLAMA_NAME,
    ...(existing?.baseUrl ? { baseUrl: existing.baseUrl } : {}),
    cleanupModel: model,
    generalModel: model,
  });
  await selectAiProvider(OLLAMA_ID);
}

export interface OllamaSetupCardProps {
  className?: string;
  /** Told when an install or a model download starts and ends (onboarding waits). */
  onBusyChange?: (busy: boolean) => void;
}

/** Ollama status, one-click install, a model suggested for this PC and its download.
 * Shared by the onboarding AI step and Settings › AI. */
export function OllamaSetupCard({ className, onBusyChange }: OllamaSetupCardProps) {
  const t = useT();
  const lang = useLanguage();
  const titleId = useId();
  const queryClient = useQueryClient();
  const status = useQuery({ queryKey: OLLAMA_STATUS_KEY, queryFn: ollamaStatus, retry: false });
  const running = status.data?.running ?? false;
  const suggestion = useQuery({
    queryKey: ["ollama-suggestion"],
    queryFn: suggestAiModel,
    enabled: running,
    retry: false,
  });
  const providers = useQuery({ queryKey: AI_PROVIDERS_KEY, queryFn: listAiProviders });
  const install = useProgress("ollama_install_progress");
  const pull = useProgress("ollama_pull_progress");
  const [other, setOther] = useState<string | null>(null);

  const installMutation = useMutation({
    mutationFn: installOllama,
    onSuccess: (s) => queryClient.setQueryData(OLLAMA_STATUS_KEY, s),
  });
  const modelMutation = useMutation({
    mutationFn: async (model: string) => {
      if (!hasModel(status.data?.models ?? [], model)) await pullOllamaModel(model);
      await applyOllamaModel(model);
      return model;
    },
    // Waits for the refetch so "In use" is on screen the moment the button stops spinning.
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: OLLAMA_STATUS_KEY }),
        queryClient.invalidateQueries({ queryKey: AI_PROVIDERS_KEY }),
        queryClient.invalidateQueries({ queryKey: SETTINGS_QUERY_KEY }),
      ]);
    },
  });

  const working = installMutation.isPending || modelMutation.isPending;
  useEffect(() => {
    onBusyChange?.(working);
  }, [working, onBusyChange]);

  const model = (other !== null ? other.trim() : suggestion.data?.model) ?? "";
  const nameOk = other === null || isValidModelName(model);
  const row = providers.data?.find((p) => p.id === OLLAMA_ID);
  const isReady =
    model !== "" &&
    row?.isActive === true &&
    row.cleanupModel === model &&
    row.generalModel === model;
  const installed = hasModel(status.data?.models ?? [], model);
  /** The model being set up right now (an installed one, or the suggestion). */
  const target = modelMutation.variables ?? model;
  const isActiveModel = (m: string) =>
    row?.isActive === true && row.cleanupModel === m && row.generalModel === m;

  let body;
  if (status.isPending) {
    body = <Skeleton height={48} />;
  } else if (status.isError) {
    body = (
      <div className="flex flex-col items-start gap-2">
        <p role="alert" className="flex gap-2 text-sm text-danger">
          <CircleAlert aria-hidden="true" className="mt-0.5 h-4 w-4 shrink-0" />
          {t("aiSetup.statusError")}: {errorMessage(status.error)}
        </p>
        <Button variant="secondary" size="sm" onClick={() => void status.refetch()}>
          {t("common.tryAgain")}
        </Button>
      </div>
    );
  } else if (!status.data.installed) {
    const p = install.progress;
    const label = installLabel(p, t);
    body = (
      <div className="flex flex-col items-start gap-3">
        <p className="text-sm text-text-secondary">{t("aiSetup.notInstalled")}</p>
        {installMutation.isPending ? (
          <div className="w-full" aria-live="polite">
            <ProgressBar label={label} {...(p?.status === "Downloading" ? pct(p) : {})} />
            <p className="mt-1 text-sm text-text-muted">{label}</p>
          </div>
        ) : (
          <Button
            icon={<Download className="h-4 w-4" />}
            onClick={() => {
              install.reset();
              installMutation.mutate();
            }}
          >
            {t("aiSetup.install")}
          </Button>
        )}
        {installMutation.isError && (
          <p role="alert" className="text-sm text-danger">
            {errorMessage(installMutation.error)}
          </p>
        )}
      </div>
    );
  } else if (!status.data.running) {
    body = (
      <div className="flex flex-col items-start gap-2">
        <p role="status" className="text-sm text-warning">
          {t("aiSetup.notRunning")}
        </p>
        <Button
          variant="secondary"
          size="sm"
          loading={status.isFetching}
          onClick={() => void status.refetch()}
        >
          {t("aiSetup.checkAgain")}
        </Button>
      </div>
    );
  } else {
    const busy = modelMutation.isPending;
    const pp = pull.progress;
    const onDisk = chatModels(status.data.models);
    body = (
      <div className="flex flex-col items-start gap-3">
        <p role="status" className="text-sm text-text-secondary">
          {t("aiSetup.running")}
        </p>
        {onDisk.length > 0 && (
          <div className="w-full">
            <p className="text-sm font-medium text-text">{t("aiSetup.installedTitle")}</p>
            <ul
              aria-label={t("aiSetup.installedTitle")}
              className="mt-2 divide-y divide-border rounded-card border border-border"
            >
              {onDisk.map((m) => (
                <li key={m} className="flex items-center justify-between gap-3 px-3 py-2 text-sm">
                  <span className="truncate font-mono text-text">{m}</span>
                  {isActiveModel(m) ? (
                    <span className="flex shrink-0 items-center gap-1 text-success">
                      <CircleCheck aria-hidden="true" className="h-4 w-4" />
                      {t("aiSetup.inUse")}
                    </span>
                  ) : (
                    <Button
                      size="sm"
                      variant="secondary"
                      aria-label={t("aiSetup.useModel", { model: m })}
                      disabled={busy}
                      loading={busy && target === m}
                      onClick={() => modelMutation.mutate(m)}
                    >
                      {t("aiSetup.use")}
                    </Button>
                  )}
                </li>
              ))}
            </ul>
          </div>
        )}
        {onDisk.length > 0 && other === null && suggestion.data && !installed && (
          <p className="text-sm text-text-secondary">{t("aiSetup.orDownload")}</p>
        )}
        {other === null && suggestion.data && !(installed && onDisk.length > 0) && (
          <div className="w-full rounded-card border border-border p-3 text-sm">
            <p className="font-medium text-text">
              {t("aiSetup.suggestTitle")}:{" "}
              <span className="font-mono">{suggestion.data.model}</span>
            </p>
            <p className="text-text-secondary">{backendText(suggestion.data.reason, lang)}</p>
            <p className="text-text-muted">
              {t("aiSetup.suggestSize", { size: sizeLabel(suggestion.data.sizeMb) })}
            </p>
          </div>
        )}
        {other !== null && (
          <Input
            label={t("aiSetup.otherLabel")}
            mono
            value={other}
            hint={t("aiSetup.otherHint")}
            {...(!nameOk && other !== "" ? { error: t("aiSetup.otherInvalid") } : {})}
            disabled={busy}
            onChange={(e) => setOther(e.target.value)}
          />
        )}
        {modelMutation.isSuccess && !isReady && isActiveModel(modelMutation.data) && (
          <p role="status" className="flex items-center gap-2 text-sm text-success">
            <CircleCheck aria-hidden="true" className="h-4 w-4" />
            {t("aiSetup.nowUsing", { model: modelMutation.data })}
          </p>
        )}
        {isReady ? (
          <p role="status" className="flex items-center gap-2 text-sm text-success">
            <CircleCheck aria-hidden="true" className="h-4 w-4" />
            {t("aiSetup.ready", { model })}
          </p>
        ) : busy && !hasModel(status.data.models, target) ? (
          <div className="w-full" aria-live="polite">
            <ProgressBar label={t("aiSetup.downloading", { model: target })} {...pct(pp)} />
            <p className="mt-1 text-sm text-text-muted">
              {t("aiSetup.downloading", { model: target })}
              {pp?.status ? ` (${pp.status})` : ""}
            </p>
          </div>
        ) : (
          model !== "" &&
          !(installed && onDisk.length > 0 && other === null) && (
            <div className="flex flex-wrap items-center gap-2">
              <Button
                icon={installed ? undefined : <Download className="h-4 w-4" />}
                disabled={!nameOk}
                onClick={() => {
                  pull.reset();
                  modelMutation.mutate(model);
                }}
              >
                {installed ? t("aiSetup.useModel", { model }) : t("aiSetup.download", { model })}
              </Button>
              {other === null && (
                <Button variant="ghost" onClick={() => setOther(model)}>
                  {t("aiSetup.chooseAnother")}
                </Button>
              )}
            </div>
          )
        )}
        {installed && !isReady && !busy && onDisk.length === 0 && (
          <p className="text-sm text-text-muted">{t("aiSetup.haveIt", { model })}</p>
        )}
        {modelMutation.isError && (
          <p role="alert" className="text-sm text-danger">
            {errorMessage(modelMutation.error)}
          </p>
        )}
      </div>
    );
  }

  return (
    <section
      aria-labelledby={titleId}
      className={cx("flex flex-col gap-3 rounded-card border border-border p-4", className)}
    >
      <h2 id={titleId} className="font-medium text-text">
        {t("aiSetup.title")}
      </h2>
      {body}
    </section>
  );
}

function installLabel(p: OllamaProgress | null, t: ReturnType<typeof useT>): string {
  if (p?.status === "Installing") return t("aiSetup.installing");
  if (p?.status === "Starting") return t("aiSetup.startingOllama");
  return t("aiSetup.downloadingInstaller");
}

/** ProgressBar props for a known total; empty (indeterminate bar) otherwise. */
function pct(p: OllamaProgress | null): { value?: number } {
  const v = progressPercent(p);
  return v === undefined ? {} : { value: v };
}
