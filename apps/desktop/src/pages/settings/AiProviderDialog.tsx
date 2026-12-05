import { useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { PasswordInput } from "@/components/ui/PasswordInput";
import { Select } from "@/components/ui/Select";
import { listAiModels, saveAiProvider, type AiProviderInfo } from "@/lib/ipc/commands";
import { useLanguage, useT } from "@/i18n";
import { errorMessage } from "@/lib/ipc/errors";
import { aiFormError, toAiInput, type AiForm } from "./aiSettings";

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

export interface AiProviderDialogProps {
  /** The form being edited; null closes the dialog. */
  form: AiForm | null;
  onChange: (form: AiForm) => void;
  onClose: () => void;
  /** Called after the provider (and its key, in the vault) was saved. */
  onSaved: (saved: AiProviderInfo) => void;
}

/** Add or edit an AI provider. Shared by Settings › AI and the onboarding AI step. The key
 * is sent once to the backend vault (Windows Credential Manager) and never kept here. */
export function AiProviderDialog({ form, onChange, onClose, onSaved }: AiProviderDialogProps) {
  const t = useT();
  const lang = useLanguage();
  const [showErr, setShowErr] = useState(false);
  const open = form !== null;

  const formModels = useQuery({
    queryKey: ["ai-models", form?.id ?? ""],
    queryFn: () => listAiModels(form?.id ?? ""),
    enabled: Boolean(form?.id) && form?.kind === "openai_compatible_chat",
    retry: false,
  });
  const save = useMutation({
    mutationFn: (f: AiForm) => saveAiProvider(toAiInput(f)),
    onSuccess: (saved) => {
      setShowErr(false);
      onSaved(saved);
    },
  });

  const close = () => {
    setShowErr(false);
    onClose();
  };
  const fe = form ? aiFormError(form, lang) : null;
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => !o && close()}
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
          <Button variant="ghost" onClick={close}>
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
              onChange={(e) => onChange({ ...form, baseUrl: e.target.value })}
            />
          )}
          <ModelField
            label={t("settings.ai.cleanupModel")}
            value={form.cleanupModel}
            onChange={(v) => onChange({ ...form, cleanupModel: v })}
            models={formModels.data?.map((m) => m.id)}
          />
          <ModelField
            label={t("settings.ai.generalModel")}
            value={form.generalModel}
            onChange={(v) => onChange({ ...form, generalModel: v })}
            models={formModels.data?.map((m) => m.id)}
          />
          {form.kind === "anthropic" && (
            <PasswordInput
              label={t("settings.ai.claudeKey")}
              value={form.apiKey}
              hint={form.id ? t("settings.ai.keepKeyHint") : t("settings.ai.newKeyHint")}
              onChange={(e) => onChange({ ...form, apiKey: e.target.value })}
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
  );
}
