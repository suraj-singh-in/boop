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
      toast.success("AI provider saved.");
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
      toast.success("Default AI provider changed.");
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
      toast.success("Provider removed. Its key was deleted from this computer.");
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

  const fe = form ? aiFormError(form) : null;
  let body;
  if (providers.isPending || settings.isPending) {
    body = <Skeleton height={200} />;
  } else if (providers.isError) {
    body = (
      <EmptyState
        icon={<CircleAlert />}
        title="Couldn't load AI providers"
        description={errorMessage(providers.error)}
        action={
          <Button variant="secondary" onClick={() => void providers.refetch()}>
            Try again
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
                    {p.isActive && <Badge variant="success">Default</Badge>}
                  </p>
                  <p className="text-sm text-text-muted">
                    Clean-up: {p.cleanupModel} · Other actions: {p.generalModel}
                    {p.keyMask ? ` · key ${p.keyMask}` : ""}
                  </p>
                  {st && (
                    <p
                      role="status"
                      className={st === "ok" ? "text-sm text-success" : "text-sm text-warning"}
                    >
                      {st === "ok" ? (cloud ? "Connected." : "Ollama is running.") : st}
                    </p>
                  )}
                </div>
                <div className="flex flex-wrap gap-1">
                  {!p.isActive && (
                    <Button
                      variant="secondary"
                      size="sm"
                      disabled={(cloud && localOnly) || select.isPending}
                      aria-label={`Set ${p.displayName} as default`}
                      onClick={() => withDisclosure(p, () => select.mutate(p.id))}
                    >
                      Set as default
                    </Button>
                  )}
                  <Button
                    variant="ghost"
                    size="sm"
                    disabled={cloud && localOnly}
                    loading={test.isPending && test.variables === p.id}
                    aria-label={cloud ? `Test ${p.displayName}` : undefined}
                    onClick={() => test.mutate(p.id)}
                  >
                    {cloud ? "Test" : "Check Ollama"}
                  </Button>
                  <Button
                    variant="ghost"
                    size="sm"
                    aria-label={`Edit ${p.displayName}`}
                    onClick={() => {
                      setShowErr(false);
                      setForm(aiFormFrom(p));
                    }}
                  >
                    Edit
                  </Button>
                  {p.id !== "ollama" && (
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={p.isActive}
                      aria-label={`Remove ${p.displayName}`}
                      onClick={() => setToRemove(p)}
                    >
                      Remove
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
                  Auto-polish
                </h2>
                <p className="mt-1 text-sm text-text-secondary">
                  Clean up filler words and punctuation before the text is inserted. Adds a moment
                  to each dictation; if it takes longer than 8 seconds the original text is used.
                </p>
              </div>
              <Switch
                label="Auto-polish"
                hideLabel
                checked={s.autoPolish.enabled}
                disabled={saveSettings.isPending || list.length === 0}
                onCheckedChange={(on) => setPolish(on)}
              />
            </div>
            {s.autoPolish.enabled && (
              <div className="mt-3 flex flex-col gap-2">
                <Select
                  label="Polish with"
                  value={s.autoPolish.providerId ?? ""}
                  onChange={(e) => setPolish(true, e.target.value)}
                  options={list.map((p) => ({ value: p.id, label: p.displayName }))}
                />
                {polishWarning(polishProvider, localOnly) && (
                  <p role="status" className="flex gap-2 text-sm text-warning">
                    <TriangleAlert aria-hidden="true" className="mt-0.5 h-4 w-4 shrink-0" />
                    {polishWarning(polishProvider, localOnly)}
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
        title="AI"
        description="Auto-polish and AI providers."
        actions={
          !list.some((p) => p.kind === "anthropic") && (
            <Button
              icon={<Plus className="h-4 w-4" />}
              onClick={() => {
                setShowErr(false);
                setForm(claudeForm());
              }}
            >
              Add Claude
            </Button>
          )
        }
      />
      {localOnly && (
        <p role="status" className="mb-4 rounded-card border border-warning p-3 text-sm text-text">
          Local-only is on: Claude and other online AI can't be used. Ollama on this computer still
          works.
        </p>
      )}
      {body}

      <Dialog
        open={form !== null}
        onOpenChange={(o) => !o && setForm(null)}
        title={
          form?.kind === "anthropic" ? (form.id ? "Edit Claude" : "Add Claude") : "Edit Ollama"
        }
        description={
          form?.kind === "anthropic"
            ? "Your key is stored in Windows Credential Manager. Claude use is billed by Anthropic."
            : "SayAI talks to Ollama on this computer. Pull models with Ollama first."
        }
        footer={
          <>
            <Button variant="ghost" onClick={() => setForm(null)}>
              Cancel
            </Button>
            <Button
              loading={save.isPending}
              onClick={() => {
                setShowErr(true);
                if (form && !fe) save.mutate(form);
              }}
            >
              Save
            </Button>
          </>
        }
      >
        {form && (
          <div className="flex flex-col gap-3">
            {form.kind === "openai_compatible_chat" && (
              <Input
                label="Address"
                mono
                value={form.baseUrl}
                onChange={(e) => setForm({ ...form, baseUrl: e.target.value })}
              />
            )}
            <ModelField
              label="Model for clean-up"
              value={form.cleanupModel}
              onChange={(v) => setForm({ ...form, cleanupModel: v })}
              models={formModels.data?.map((m) => m.id)}
            />
            <ModelField
              label="Model for other actions"
              value={form.generalModel}
              onChange={(v) => setForm({ ...form, generalModel: v })}
              models={formModels.data?.map((m) => m.id)}
            />
            {form.kind === "anthropic" && (
              <PasswordInput
                label="Claude API key"
                value={form.apiKey}
                hint={
                  form.id
                    ? "Leave empty to keep the saved key."
                    : "From console.anthropic.com → API keys."
                }
                onChange={(e) => setForm({ ...form, apiKey: e.target.value })}
              />
            )}
            {formModels.isError && (
              <p className="text-sm text-text-muted">
                Couldn't list Ollama's models; type the model names instead.
              </p>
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
        title={`Send text to ${disclose?.p.displayName ?? "this provider"}?`}
        description="SayAI asks once per online AI provider."
        footer={
          <>
            <Button variant="ghost" onClick={() => setDisclose(null)}>
              Not now
            </Button>
            <Button
              loading={accept.isPending}
              onClick={() => disclose && accept.mutate(disclose.p.id)}
            >
              I understand
            </Button>
          </>
        }
      >
        {disclose && (
          <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
            <dt className="text-text-muted">Sent to</dt>
            <dd className="font-mono">{disclose.p.baseUrl?.replace(/^https?:\/\//, "")}</dd>
            <dt className="text-text-muted">What</dt>
            <dd>
              The text of transcripts or notes you run an AI action on, and dictations when
              Auto-polish uses it.
            </dd>
            <dt className="text-text-muted">Why</dt>
            <dd>The model cleans, summarizes or rewrites it and sends the result back.</dd>
            <dt className="text-text-muted">Privacy</dt>
            <dd className="break-all">https://www.anthropic.com/legal/privacy</dd>
          </dl>
        )}
      </Dialog>

      <Dialog
        open={toRemove !== null}
        onOpenChange={(open) => !open && setToRemove(null)}
        title={`Remove ${toRemove?.displayName ?? "provider"}?`}
        description="Its API key is deleted from this computer."
        footer={
          <>
            <Button variant="ghost" onClick={() => setToRemove(null)}>
              Cancel
            </Button>
            <Button
              variant="danger"
              loading={remove.isPending}
              onClick={() => toRemove && remove.mutate(toRemove.id)}
            >
              Remove
            </Button>
          </>
        }
      />
    </>
  );
}
