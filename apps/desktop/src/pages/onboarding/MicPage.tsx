import { useNavigate } from "react-router";
import { Button } from "@/components/ui/Button";
import { MicCheck } from "@/features/audio/MicCheck";
import { OnboardingStep } from "./OnboardingStep";

/** S2 — pick a microphone, watch the live meter, run a 3 s check (P0-09). */
export function MicPage() {
  const navigate = useNavigate();
  return (
    <OnboardingStep
      step={2}
      title="Microphone"
      description="Pick the microphone SayAI should listen to."
      footer={
        <>
          <Button variant="ghost" onClick={() => void navigate("/onboarding/welcome")}>
            Back
          </Button>
          <Button onClick={() => void navigate("/onboarding/hardware")}>Continue</Button>
        </>
      }
    >
      <MicCheck />
    </OnboardingStep>
  );
}
