import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CircleAlert, Plus, TriangleAlert } from "lucide-react";
import { AI_PROVIDERS_KEY } from "@/app/queryKeys";
import { PageHeader } from "@/components/PageHeader";
import { toast } from "@/components/toast/toastStore";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { EmptyState } from "@/components/ui/EmptyState";
import { Input } from "@/components/ui/Input";
import { PasswordInput } from "@/components/ui/PasswordInput";
import { Select } from "@/components/ui/Select";
import { Skeleton } from "@/components/ui/Skeleton";
import { Switch } from "@/components/ui/Switch";
import {
  acceptAiDisclosure,
  deleteAiProvider,
  listAiModels,
  listAiProviders,
  saveAiProvider,
  selectAiProvider,
  testAiProvider,
  type AiProviderInfo,
} from "@/lib/ipc/commands";
import { useLanguage, useT } from "@/i18n";
import { errorMessage } from "@/lib/ipc/errors";
import {
  aiFormError,
  aiFormFrom,
  claudeForm,
  polishWarning,
  toAiInput,
  type AiForm,
} from "./aiSettings";
import { SettingsTabs } from "./SettingsTabs";
import { useSettings } from "./useSettings";

function ModelField({
  label,
  value,
  onChange,
  models,
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
  models: string[] | undefined;
}) {
  if (models && models.length > 0) {
    const options = models.includes(value) || !value ? models : [value, ...models];
    return (
      <Select
        label={label}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        options={options.map((m) => ({ value: m, label: m }))}
      />
    );
  }
  return <Input label={label} mono value={value} onChange={(e) => onChange(e.target.value)} />;
}

/** S15 — AI providers (Ollama, Claude), default provider and Auto-polish. */
export function AiSettingsPage() {
  const t = useT();
  const lang = useLanguage();
  const queryClient = useQueryClient();
  const { query: settings, save: saveSettings } = useSettings();
  const providers = useQuery({ queryKey: AI_PROVIDERS_KEY, queryFn: listAiProviders });
  const [form, setForm] = useState<AiForm | null>(null);
  const [showErr, setShowErr] = useState(false);
  const [disclose, setDisclose] = useState<{ p: AiProviderInfo; then: () => void } | null>(null);
  const [status, setStatus] = useState<Record<string, "ok" | string>>({});
  const [toRemove, setToRemove] = useState<AiProviderInfo | null>(null);

  const formModels = useQuery({
    queryKey: ["ai-models", form?.id ?? ""],
    queryFn: () => listAiModels(form?.id ?? ""),
    enabled: Boolean(form?.id) && form?.kind === "openai_compatible_chat",
    retry: false,
  });

  const refresh = () => void queryClient.invalidateQueries({ queryKey: AI_PROVIDERS_KEY });
  const save = useMutation({
    mutationFn: (f: AiForm) => saveAiProvider(toAiInput(f)),
    onSuccess: () => {
      setForm(null);
      refresh();
      toast.success(t("settings.ai.saved"));
    },
  });
  const test = useMutation({
    mutationFn: (id: string) => testAiProvider(id),
    onSuccess: (_r, id) => setStatus((s) => ({ ...s, [id]: "ok" })),
    onError: (e, id) => setStatus((s) => ({ ...s, [id]: errorMessage(e) })),
  });
  const select = useMutation({
    mutationFn: (id: string) => selectAiProvider(id),
    onSuccess: () => {
      refresh();
      void settings.refetch();
      toast.success(t("settings.ai.defaultChanged"));
    },
    onError: (e) => toast.error(errorMessage(e)),
  });
  const accept = useMutation({
    mutationFn: (id: string) => acceptAiDisclosure(id),
    onSuccess: () => {
      refresh();
      const then = disclose?.then;
      setDisclose(null);
      then?.();
    },
  });
  const remove = useMutation({
    mutationFn: (id: string) => deleteAiProvider(id),
    onSuccess: () => {
      setToRemove(null);
      refresh();
      toast.success(t("settings.ai.removed"));
    },
    onError: (e) => toast.error(errorMessage(e)),
  });

  /** Online providers need the D1 OK before they get user text. */
  const withDisclosure = (p: AiProviderInfo, then: () => void) => {
    if (p.location === "cloud" && !p.disclosureAccepted) setDisclose({ p, then });
    else then();
  };

  const s = settings.data;
  const list = providers.data ?? [];
  const localOnly = s?.localOnly ?? false;
  const polishProvider = list.find((p) => p.id === s?.autoPolish.providerId);
  const setPolish = (enabled: boolean, providerId?: string) => {
    if (!s) return;
    const id =
      providerId ?? s.autoPolish.providerId ?? list.find((p) => p.isActive)?.id ?? list[0]?.id;
    const apply = () =>
      saveSettings.mutate(
        { ...s, autoPolish: { enabled, ...(id ? { providerId: id } : {}) } },
        { onError: (e) => toast.error(errorMessage(e)) },
      );
    const p = list.find((x) => x.id === id);
    if (enabled && p) withDisclosure(p, apply);
    else apply();
  };

  const fe = form ? aiFormError(form, lang) : null;
  let body;
  if (providers.isPending || settings.isPending) {
    body = <Skeleton height={200} />;
  } else if (providers.isError) {
    body = (
      <EmptyState
        icon={<CircleAlert />}
        title={t("settings.ai.loadError")}
        description={errorMessage(providers.error)}
        action={
          <Button variant="secondary" onClick={() => void providers.refetch()}>
            {t("common.tryAgain")}
          </Button>
        }
      />
    );
  } else {
    body = (
      <div className="flex flex-col gap-6">
        <ul className="divide-y divide-border rounded-card border border-border">
          {list.map((p) => {
            const cloud = p.location === "cloud";
            const st = status[p.id];
            return (
              <li
                key={p.id}
                aria-label={p.displayName}
                className="flex flex-wrap items-center gap-3 p-4"
              >
                <div className="min-w-0 flex-1">
                  <p className="flex flex-wrap items-center gap-2 font-medium text-text">
                    {p.displayName}
                    {cloud ? (
                      <Badge variant="cloud" provider={p.displayName} />
                    ) : (
                      <Badge variant="local" />
                    )}
                    {p.isActive && <Badge variant="success">{t("settings.ai.defaultBadge")}</Badge>}
                  </p>
                  <p className="text-sm text-text-muted">
                    {t("settings.ai.models", { cleanup: p.cleanupModel, general: p.generalModel })}
                    {p.keyMask ? t("settings.ai.keyMask", { mask: p.keyMask }) : ""}
                  </p>
                  {st && (
                    <p
                      role="status"
                      className={st === "ok" ? "text-sm text-success" : "text-sm text-warning"}
                    >
                      {st === "ok"
                        ? cloud
                          ? t("settings.ai.connected")
                          : t("settings.ai.ollamaRunning")
                        : st}
                    </p>
                  )}
                </div>
                <div className="flex flex-wrap gap-1">
                  {!p.isActive && (
                    <Button
                      variant="secondary"
                      size="sm"
                      disabled={(cloud && localOnly) || select.isPending}
                      aria-label={t("settings.ai.setDefaultLabel", { name: p.displayName })}
                      onClick={() => withDisclosure(p, () => select.mutate(p.id))}
                    >
                      {t("settings.ai.setDefault")}
                    </Button>
                  )}
                  <Button
                    variant="ghost"
                    size="sm"
                    disabled={cloud && localOnly}
                    loading={test.isPending && test.variables === p.id}
                    aria-label={
                      cloud ? t("settings.ai.testLabel", { name: p.displayName }) : undefined
                    }
                    onClick={() => test.mutate(p.id)}
                  >
                    {cloud ? t("settings.ai.test") : t("settings.ai.checkOllama")}
                  </Button>
                  <Button
                    variant="ghost"
                    size="sm"
                    aria-label={t("settings.ai.editLabel", { name: p.displayName })}
                    onClick={() => {
                      setShowErr(false);
                      setForm(aiFormFrom(p));
                    }}
                  >
                    {t("settings.ai.edit")}
                  </Button>
                  {p.id !== "ollama" && (
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={p.isActive}
                      aria-label={t("settings.ai.removeLabel", { name: p.displayName })}
                      onClick={() => setToRemove(p)}
                    >
                      {t("settings.ai.remove")}
                    </Button>
                  )}
                </div>
              </li>
            );
          })}
        </ul>

        {s && (
          <section aria-labelledby="polish" className="rounded-card border border-border p-4">
            <div className="flex items-start justify-between gap-4">
              <div>
                <h2 id="polish" className="font-medium text-text">
                  {t("settings.ai.polishTitle")}
                </h2>
                <p className="mt-1 text-sm text-text-secondary">{t("settings.ai.polishBody")}</p>
              </div>
              <Switch
                label={t("settings.ai.polishTitle")}
                hideLabel
                checked={s.autoPolish.enabled}
                disabled={saveSettings.isPending || list.length === 0}
                onCheckedChange={(on) => setPolish(on)}
              />
            </div>
            {s.autoPolish.enabled && (
              <div className="mt-3 flex flex-col gap-2">
                <Select
                  label={t("settings.ai.polishWith")}
                  value={s.autoPolish.providerId ?? ""}
                  onChange={(e) => setPolish(true, e.target.value)}
                  options={list.map((p) => ({ value: p.id, label: p.displayName }))}
                />
                {polishWarning(polishProvider, localOnly, lang) && (
                  <p role="status" className="flex gap-2 text-sm text-warning">
                    <TriangleAlert aria-hidden="true" className="mt-0.5 h-4 w-4 shrink-0" />
                    {polishWarning(polishProvider, localOnly, lang)}
                  </p>
                )}
              </div>
            )}
          </section>
        )}
      </div>
    );
  }

  return (
    <>
      <SettingsTabs />
      <PageHeader
        title={t("settings.ai.title")}
        description={t("settings.ai.description")}
        actions={
          !list.some((p) => p.kind === "anthropic") && (
            <Button
              icon={<Plus className="h-4 w-4" />}
              onClick={() => {
                setShowErr(false);
                setForm(claudeForm());
              }}
            >
              {t("settings.ai.addClaude")}
            </Button>
          )
        }
      />
      {localOnly && (
        <p role="status" className="mb-4 rounded-card border border-warning p-3 text-sm text-text">
          {t("settings.ai.localOnlyNotice")}
        </p>
      )}
      {body}

      <Dialog
        open={form !== null}
        onOpenChange={(o) => !o && setForm(null)}
        title={
          form?.kind === "anthropic"
            ? form.id
              ? t("settings.ai.editClaude")
              : t("settings.ai.addClaudeTitle")
            : t("settings.ai.editOllama")
        }
        description={
          form?.kind === "anthropic"
            ? t("settings.ai.claudeDescription")
            : t("settings.ai.ollamaDescription")
        }
        footer={
          <>
            <Button variant="ghost" onClick={() => setForm(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              loading={save.isPending}
              onClick={() => {
                setShowErr(true);
                if (form && !fe) save.mutate(form);
              }}
            >
              {t("settings.ai.save")}
            </Button>
          </>
        }
      >
        {form && (
          <div className="flex flex-col gap-3">
            {form.kind === "openai_compatible_chat" && (
              <Input
                label={t("settings.ai.address")}
                mono
                value={form.baseUrl}
                onChange={(e) => setForm({ ...form, baseUrl: e.target.value })}
              />
            )}
            <ModelField
              label={t("settings.ai.cleanupModel")}
              value={form.cleanupModel}
              onChange={(v) => setForm({ ...form, cleanupModel: v })}
              models={formModels.data?.map((m) => m.id)}
            />
            <ModelField
              label={t("settings.ai.generalModel")}
              value={form.generalModel}
              onChange={(v) => setForm({ ...form, generalModel: v })}
              models={formModels.data?.map((m) => m.id)}
            />
            {form.kind === "anthropic" && (
              <PasswordInput
                label={t("settings.ai.claudeKey")}
                value={form.apiKey}
                hint={form.id ? t("settings.ai.keepKeyHint") : t("settings.ai.newKeyHint")}
                onChange={(e) => setForm({ ...form, apiKey: e.target.value })}
              />
            )}
            {formModels.isError && (
              <p className="text-sm text-text-muted">{t("settings.ai.listModelsError")}</p>
            )}
            {showErr && fe && (
              <p role="alert" className="text-sm text-danger">
                {fe}
              </p>
            )}
            {save.isError && (
              <p role="alert" className="text-sm text-danger">
                {errorMessage(save.error)}
              </p>
            )}
          </div>
        )}
      </Dialog>

      <Dialog
        open={disclose !== null}
        onOpenChange={(o) => !o && setDisclose(null)}
        title={t("settings.ai.discloseTitle", {
          name: disclose?.p.displayName ?? t("settings.ai.thisProvider"),
        })}
        description={t("settings.ai.discloseDescription")}
        footer={
          <>
            <Button variant="ghost" onClick={() => setDisclose(null)}>
              {t("settings.ai.notNow")}
            </Button>
            <Button
              loading={accept.isPending}
              onClick={() => disclose && accept.mutate(disclose.p.id)}
            >
              {t("settings.ai.understand")}
            </Button>
          </>
        }
      >
        {disclose && (
          <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
            <dt className="text-text-muted">{t("settings.ai.sentTo")}</dt>
            <dd className="font-mono">{disclose.p.baseUrl?.replace(/^https?:\/\//, "")}</dd>
            <dt className="text-text-muted">{t("settings.ai.what")}</dt>
            <dd>{t("settings.ai.whatBody")}</dd>
            <dt className="text-text-muted">{t("settings.ai.why")}</dt>
            <dd>{t("settings.ai.whyBody")}</dd>
            <dt className="text-text-muted">{t("settings.ai.privacy")}</dt>
            <dd className="break-all">https://www.anthropic.com/legal/privacy</dd>
          </dl>
        )}
      </Dialog>

      <Dialog
        open={toRemove !== null}
        onOpenChange={(open) => !open && setToRemove(null)}
        title={t("settings.ai.removeTitle", {
          name: toRemove?.displayName ?? t("settings.ai.providerFallback"),
        })}
        description={t("settings.ai.removeDescription")}
        footer={
          <>
            <Button variant="ghost" onClick={() => setToRemove(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              variant="danger"
              loading={remove.isPending}
              onClick={() => toRemove && remove.mutate(toRemove.id)}
            >
              {t("settings.ai.remove")}
            </Button>
          </>
        }
      />
    </>
  );
}
