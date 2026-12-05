import { useNavigate } from "react-router";
import { useT } from "@/i18n";
import { Button } from "@/components/ui/Button";
import { MicCheck } from "@/features/audio/MicCheck";
import { OnboardingStep } from "./OnboardingStep";

/** S2 — pick a microphone, watch the live meter, run a 3 s check (P0-09). */
export function MicPage() {
  const t = useT();
  const navigate = useNavigate();
  return (
    <OnboardingStep
      step={2}
      title={t("onboarding.mic.title")}
      description={t("onboarding.mic.description")}
      footer={
        <>
          <Button variant="ghost" onClick={() => void navigate("/onboarding/welcome")}>
            {t("onboarding.back")}
          </Button>
          <Button onClick={() => void navigate("/onboarding/hardware")}>
            {t("onboarding.continue")}
          </Button>
        </>
      }
    >
      <MicCheck />
    </OnboardingStep>
  );
}
