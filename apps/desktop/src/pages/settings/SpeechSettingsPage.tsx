import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CircleAlert, Plus, X } from "lucide-react";
import { GPUS_KEY, SETTINGS_QUERY_KEY, SPEECH_PROVIDERS_KEY } from "@/app/queryKeys";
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
import {
  acceptProviderDisclosure,
  deleteSpeechProvider,
  getSettings,
  listGpus,
  listSpeechProviders,
  saveSpeechProvider,
  selectSpeechProvider,
  testSpeechProvider,
  type SpeechProviderInfo,
} from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";
import { mergeWords, parseWords, removeWord } from "./customWords";
import { SettingsTabs } from "./SettingsTabs";
import { deviceToValue, PROCESSOR_HINT, processorOptions, valueToDevice } from "./speechDevice";
import {
  emptyForm,
  formError,
  formFrom,
  hostOf,
  presetInfo,
  PRESETS,
  providerStatus,
  STATUS_LABEL,
  toInput,
  type PresetId,
  type ProviderForm,
} from "./speechView";
import { useSettings } from "./useSettings";

/** Custom words (T-101): names and terms the local Whisper model should spell right. */
function CustomWords() {
  const { query, save } = useSettings();
  const [draft, setDraft] = useState("");
  const [error, setError] = useState<string | null>(null);

  if (!query.data) return null;
  const settings = query.data;
  const words = settings.text.vocabulary;

  const write = (vocabulary: string[]) =>
    save.mutate(
      { ...settings, text: { ...settings.text, vocabulary } },
      { onError: (e) => toast.error(errorMessage(e)) },
    );

  const addText = (text: string): boolean => {
    const incoming = parseWords(text);
    if (incoming.length === 0) return true;
    const result = mergeWords(words, incoming);
    setError(result.error);
    if (result.added > 0) write(result.words);
    return result.error === null;
  };

  return (
    <section aria-labelledby="custom-words-title" className="mt-8">
      <h2 id="custom-words-title" className="text-lg font-semibold text-text">
        Custom words
      </h2>
      <div className="mt-3 flex items-start gap-2">
        <Input
          label="Add custom words"
          wrapperClassName="flex-1"
          value={draft}
          error={error ?? undefined}
          hint="Names and terms SayAI should spell right, like product names or colleagues. Works with local Whisper models."
          placeholder="SayAI, Kubernetes, Priya"
          onChange={(e) => {
            setDraft(e.target.value);
            setError(null);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              if (addText(draft)) setDraft("");
            }
          }}
          onPaste={(e) => {
            const text = e.clipboardData.getData("text");
            if (!/[\n\r,]/.test(text)) return;
            e.preventDefault();
            addText(text);
          }}
        />
        <Button
          className="mt-6"
          variant="secondary"
          onClick={() => {
            if (addText(draft)) setDraft("");
          }}
        >
          Add
        </Button>
      </div>
      {words.length > 0 && (
        <ul aria-label="Custom words" className="mt-3 flex flex-wrap gap-2">
          {words.map((w) => (
            <li
              key={w}
              className="inline-flex items-center gap-1 rounded-pill border border-border bg-surface py-1 pl-3 pr-1 text-sm text-text"
            >
              {w}
              <button
                type="button"
                aria-label={`Remove ${w}`}
                onClick={() => write(removeWord(words, w))}
                className="press inline-flex h-5 w-5 items-center justify-center rounded-pill text-text-muted hover:bg-surface-muted focus-visible:outline-2 focus-visible:outline-primary"
              >
                <X aria-hidden="true" className="h-3 w-3" />
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

/** Processor (T-109): automatic, CPU only, or a specific graphics card for local Whisper. */
function Processor() {
  const { query, save } = useSettings();
  const gpus = useQuery({ queryKey: GPUS_KEY, queryFn: listGpus, staleTime: Infinity });
  if (!query.data) return null;
  const settings = query.data;
  const current = settings.whisper.device;
  return (
    <section aria-labelledby="processor-title" className="mt-8">
      <h2 id="processor-title" className="text-lg font-semibold text-text">
        Local Whisper
      </h2>
      <div className="mt-3 max-w-md">
        <Select
          label="Processor"
          hint={PROCESSOR_HINT}
          value={deviceToValue(current)}
          disabled={save.isPending}
          options={processorOptions(gpus.data ?? [], current)}
          onChange={(e) =>
            save.mutate(
              {
                ...settings,
                whisper: { ...settings.whisper, device: valueToDevice(e.target.value) },
              },
              { onError: (err) => toast.error(errorMessage(err)) },
            )
          }
        />
      </div>
    </section>
  );
}

/** S14 — local Whisper and online providers: add, edit, test, confirm (D1), set default. */
export function SpeechSettingsPage() {
  const queryClient = useQueryClient();
  const providers = useQuery({ queryKey: SPEECH_PROVIDERS_KEY, queryFn: listSpeechProviders });
  const settings = useQuery({ queryKey: SETTINGS_QUERY_KEY, queryFn: getSettings });
  const [form, setForm] = useState<ProviderForm | null>(null);
  const [showFormError, setShowFormError] = useState(false);
  /** Provider waiting for the D1 disclosure; `thenSelect` makes it the default after OK. */
  const [disclose, setDisclose] = useState<{ p: SpeechProviderInfo; thenSelect: boolean } | null>(
    null,
  );
  const [toDelete, setToDelete] = useState<SpeechProviderInfo | null>(null);

  const refresh = () => {
    void queryClient.invalidateQueries({ queryKey: SPEECH_PROVIDERS_KEY });
    void queryClient.invalidateQueries({ queryKey: SETTINGS_QUERY_KEY });
  };

  const save = useMutation({
    mutationFn: (f: ProviderForm) => saveSpeechProvider(toInput(f)),
    onSuccess: (saved) => {
      setForm(null);
      refresh();
      toast.success("Provider saved.");
      if (!saved.disclosureAccepted) setDisclose({ p: saved, thenSelect: false });
    },
  });
  const select = useMutation({
    mutationFn: (id: string) => selectSpeechProvider(id),
    onSuccess: () => {
      refresh();
      toast.success("Default speech provider changed.");
    },
    onError: (e) => toast.error(errorMessage(e)),
  });
  const accept = useMutation({
    mutationFn: (v: { id: string; thenSelect: boolean }) => acceptProviderDisclosure(v.id),
    onSuccess: (_r, v) => {
      setDisclose(null);
      refresh();
      if (v.thenSelect) select.mutate(v.id);
    },
  });
  const test = useMutation({
    mutationFn: (id: string) => testSpeechProvider(id),
    onSuccess: () => toast.success("Connection works."),
    onError: (e) => toast.error(`Test failed: ${errorMessage(e)}`),
  });
  const remove = useMutation({
    mutationFn: (id: string) => deleteSpeechProvider(id),
    onSuccess: () => {
      setToDelete(null);
      refresh();
      toast.success("Provider removed. Its key was deleted from this computer.");
    },
  });

  const localOnly = settings.data?.localOnly ?? false;
  const makeDefault = (p: SpeechProviderInfo) => {
    if (p.location === "cloud" && !p.disclosureAccepted) setDisclose({ p, thenSelect: true });
    else select.mutate(p.id);
  };

  const setField = <K extends keyof ProviderForm>(k: K, v: ProviderForm[K]) =>
    setForm((f) => (f ? { ...f, [k]: v } : f));
  const changePreset = (preset: PresetId) =>
    setForm((f) => {
      if (!f) return f;
      const next = emptyForm(preset);
      return { ...next, id: f.id, apiKey: f.apiKey };
    });

  let list;
  if (providers.isPending) {
    list = <Skeleton height={120} />;
  } else if (providers.isError) {
    list = (
      <EmptyState
        icon={<CircleAlert />}
        title="Couldn't load providers"
        description={errorMessage(providers.error)}
        action={
          <Button variant="secondary" onClick={() => void providers.refetch()}>
            Try again
          </Button>
        }
      />
    );
  } else {
    list = (
      <ul className="divide-y divide-border rounded-card border border-border">
        {providers.data.map((p) => {
          const status = providerStatus(p);
          const cloud = p.location === "cloud";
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
                    <Badge variant="cloud" provider={presetInfo(p.preset).label} />
                  ) : (
                    <Badge variant="local" />
                  )}
                  {p.isActive && <Badge variant="success">Default</Badge>}
                </p>
                <p className="text-sm text-text-muted">
                  {cloud
                    ? `${hostOf(p.baseUrl)} · ${p.model ?? ""}`
                    : "On this computer, using the model chosen in Models"}
                  {cloud && p.keyMask ? ` · key ${p.keyMask}` : ""}
                </p>
              </div>
              <Badge variant={status === "ready" ? "neutral" : "warning"}>
                {STATUS_LABEL[status]}
              </Badge>
              <div className="flex flex-wrap gap-1">
                {!p.isActive && (
                  <Button
                    variant="secondary"
                    size="sm"
                    disabled={(cloud && (localOnly || !p.hasKey)) || select.isPending}
                    onClick={() => makeDefault(p)}
                  >
                    Set as default
                  </Button>
                )}
                {cloud && (
                  <>
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={localOnly || !p.hasKey}
                      loading={test.isPending && test.variables === p.id}
                      onClick={() => test.mutate(p.id)}
                    >
                      Test connection
                    </Button>
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() => {
                        setShowFormError(false);
                        setForm(formFrom(p));
                      }}
                    >
                      Edit
                    </Button>
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={p.isActive}
                      title={
                        p.isActive ? "Choose another default before deleting this one." : undefined
                      }
                      onClick={() => setToDelete(p)}
                    >
                      Delete
                    </Button>
                  </>
                )}
              </div>
            </li>
          );
        })}
      </ul>
    );
  }

  const fe = form ? formError(form) : null;
  const preset = form ? presetInfo(form.preset) : null;

  return (
    <>
      <SettingsTabs />
      <PageHeader
        title="Speech providers"
        description="On this computer or online."
        actions={
          <Button
            icon={<Plus className="h-4 w-4" />}
            onClick={() => {
              setShowFormError(false);
              setForm(emptyForm());
            }}
          >
            Add online provider
          </Button>
        }
      />
      {localOnly && (
        <p role="status" className="mb-4 rounded-card border border-warning p-3 text-sm text-text">
          Local-only is on, so online providers can't be used or tested. Turn it off in Privacy to
          use them.
        </p>
      )}
      {list}
      <Processor />
      <CustomWords />

      <Dialog
        open={form !== null}
        onOpenChange={(open) => !open && setForm(null)}
        title={form?.id ? "Edit online provider" : "Add online provider"}
        description="Your key is stored in Windows Credential Manager, never in a file."
        footer={
          <>
            <Button variant="ghost" onClick={() => setForm(null)}>
              Cancel
            </Button>
            <Button
              loading={save.isPending}
              onClick={() => {
                setShowFormError(true);
                if (form && !fe) save.mutate(form);
              }}
            >
              Save
            </Button>
          </>
        }
      >
        {form && preset && (
          <div className="flex flex-col gap-3">
            <Select
              label="Service"
              value={form.preset}
              onChange={(e) => changePreset(e.target.value as PresetId)}
              options={PRESETS.map((p) => ({ value: p.id, label: p.label }))}
            />
            <Input
              label="Name"
              value={form.displayName}
              onChange={(e) => setField("displayName", e.target.value)}
            />
            <Input
              label="Base URL"
              mono
              value={form.baseUrl}
              readOnly={form.preset !== "custom"}
              placeholder="https://example.com/v1"
              onChange={(e) => setField("baseUrl", e.target.value)}
            />
            <Input
              label="Model"
              value={form.model}
              onChange={(e) => setField("model", e.target.value)}
            />
            <PasswordInput
              label="API key"
              value={form.apiKey}
              hint={form.id ? "Leave empty to keep the saved key." : undefined}
              onChange={(e) => setField("apiKey", e.target.value)}
            />
            {showFormError && fe && (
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
        onOpenChange={(open) => !open && setDisclose(null)}
        title={`Send audio to ${disclose?.p.displayName ?? "this provider"}?`}
        description="SayAI asks once per online provider."
        footer={
          <>
            <Button variant="ghost" onClick={() => setDisclose(null)}>
              Not now
            </Button>
            <Button
              loading={accept.isPending}
              onClick={() =>
                disclose && accept.mutate({ id: disclose.p.id, thenSelect: disclose.thenSelect })
              }
            >
              I understand
            </Button>
          </>
        }
      >
        {disclose && (
          <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
            <dt className="text-text-muted">Sent to</dt>
            <dd className="break-all font-mono">{hostOf(disclose.p.baseUrl)}</dd>
            <dt className="text-text-muted">What</dt>
            <dd>The audio of each dictation or note while this provider is the default.</dd>
            <dt className="text-text-muted">Why</dt>
            <dd>The service turns it into text and sends the text back.</dd>
            <dt className="text-text-muted">Privacy</dt>
            <dd className="break-all">
              {presetInfo(disclose.p.preset).privacyUrl ?? "See your provider's privacy policy."}
            </dd>
          </dl>
        )}
        {accept.isError && (
          <p role="alert" className="mt-2 text-sm text-danger">
            {errorMessage(accept.error)}
          </p>
        )}
      </Dialog>

      <Dialog
        open={toDelete !== null}
        onOpenChange={(open) => !open && setToDelete(null)}
        title={`Remove ${toDelete?.displayName ?? "provider"}?`}
        description="Its API key is deleted from this computer."
        footer={
          <>
            <Button variant="ghost" onClick={() => setToDelete(null)}>
              Cancel
            </Button>
            <Button
              variant="danger"
              loading={remove.isPending}
              onClick={() => toDelete && remove.mutate(toDelete.id)}
            >
              Remove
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
