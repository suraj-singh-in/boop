import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { CircleCheck, KeyRound } from "lucide-react";
import { useNavigate } from "react-router";
import { AI_PROVIDERS_KEY } from "@/app/queryKeys";
import { Button } from "@/components/ui/Button";
import { OllamaSetupCard } from "@/features/ai/OllamaSetupCard";
import { useT } from "@/i18n";
import { listAiProviders } from "@/lib/ipc/commands";
import { AiProviderDialog } from "@/pages/settings/AiProviderDialog";
import { claudeForm, type AiForm } from "@/pages/settings/aiSettings";
import { OnboardingStep } from "./OnboardingStep";

/** Step 5 — AI features: local Ollama, an API key, or skip. */
export function AiPage() {
  const navigate = useNavigate();
  const t = useT();
  const queryClient = useQueryClient();
  const providers = useQuery({ queryKey: AI_PROVIDERS_KEY, queryFn: listAiProviders });
  const [form, setForm] = useState<AiForm | null>(null);
  const cloud = providers.data?.filter((p) => p.location === "cloud" && p.hasKey) ?? [];
  const goOn = () => void navigate("/onboarding/try");
  // Installing Ollama or downloading a model: stay on this step until it finishes.
  const [busy, setBusy] = useState(false);

  return (
    <OnboardingStep
      step={5}
      title={t("onboarding.ai.title")}
      description={t("onboarding.ai.description")}
      footer={
        <>
          {busy && (
            <p role="status" className="mr-auto text-sm text-text-muted">
              {t("onboarding.ai.waitForDownload")}
            </p>
          )}
          <Button
            variant="ghost"
            disabled={busy}
            onClick={() => void navigate("/onboarding/model")}
          >
            {t("onboarding.back")}
          </Button>
          <Button disabled={busy} onClick={goOn}>
            {t("onboarding.continue")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        <OllamaSetupCard onBusyChange={setBusy} />

        <section
          aria-labelledby="ai-key-title"
          className="flex flex-col items-start gap-3 rounded-card border border-border p-4"
        >
          <h2 id="ai-key-title" className="font-medium text-text">
            {t("onboarding.ai.keyTitle")}
          </h2>
          <p className="text-sm text-text-secondary">{t("onboarding.ai.keyBody")}</p>
          {cloud.map((p) => (
            <p key={p.id} role="status" className="text-sm text-success">
              <CircleCheck aria-hidden="true" className="mr-2 inline h-4 w-4" />
              {t("onboarding.ai.keyAdded", { name: p.displayName })}{" "}
              <span className="text-text-muted">{t("onboarding.ai.keyAddedHint")}</span>
            </p>
          ))}
          {!cloud.some((p) => p.kind === "anthropic") && (
            <Button
              variant="secondary"
              icon={<KeyRound className="h-4 w-4" />}
              onClick={() => setForm(claudeForm())}
            >
              {t("onboarding.ai.addKey")}
            </Button>
          )}
        </section>

        <section
          aria-labelledby="ai-skip-title"
          className="flex flex-col items-start gap-3 rounded-card border border-border p-4"
        >
          <h2 id="ai-skip-title" className="font-medium text-text">
            {t("onboarding.ai.skipTitle")}
          </h2>
          <p className="text-sm text-text-secondary">{t("onboarding.ai.skipBody")}</p>
          {/* Skip stays available: the download carries on or fails in the background. */}
          <Button variant="ghost" onClick={goOn}>
            {t("onboarding.ai.skip")}
          </Button>
        </section>
      </div>

      <AiProviderDialog
        form={form}
        onChange={setForm}
        onClose={() => setForm(null)}
        onSaved={() => {
          setForm(null);
          void queryClient.invalidateQueries({ queryKey: AI_PROVIDERS_KEY });
        }}
      />
    </OnboardingStep>
  );
}
