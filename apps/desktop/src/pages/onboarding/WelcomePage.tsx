import { Cloud, Laptop } from "lucide-react";
import { useNavigate } from "react-router";
import { useT } from "@/i18n";
import { Button } from "@/components/ui/Button";
import { OnboardingStep } from "./OnboardingStep";

/** S1 — what SayAI does and where your voice goes (P0-01). */
export function WelcomePage() {
  const t = useT();
  const navigate = useNavigate();
  return (
    <OnboardingStep
      step={1}
      title={t("onboarding.welcome.title")}
      description={t("onboarding.welcome.description")}
      footer={
        <Button onClick={() => void navigate("/onboarding/mic")}>
          {t("onboarding.welcome.getStarted")}
        </Button>
      }
    >
      <p className="mb-4 text-base text-text">{t("onboarding.welcome.intro")}</p>
      <ul className="flex flex-col gap-3">
        <li className="flex gap-3 rounded-card border border-border p-4">
          <Laptop aria-hidden="true" className="mt-0.5 h-5 w-5 shrink-0 text-icon" />
          <div>
            <p className="font-medium text-text">{t("onboarding.welcome.localTitle")}</p>
            <p className="text-sm text-text-muted">{t("onboarding.welcome.localBody")}</p>
          </div>
        </li>
        <li className="flex gap-3 rounded-card border border-border p-4">
          <Cloud aria-hidden="true" className="mt-0.5 h-5 w-5 shrink-0 text-icon" />
          <div>
            <p className="font-medium text-text">{t("onboarding.welcome.onlineTitle")}</p>
            <p className="text-sm text-text-muted">{t("onboarding.welcome.onlineBody")}</p>
          </div>
        </li>
      </ul>
    </OnboardingStep>
  );
}
