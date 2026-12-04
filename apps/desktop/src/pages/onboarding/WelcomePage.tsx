import { Cloud, Laptop } from "lucide-react";
import { useNavigate } from "react-router";
import { Button } from "@/components/ui/Button";
import { OnboardingStep } from "./OnboardingStep";

/** S1 — what SayAI does and where your voice goes (P0-01). */
export function WelcomePage() {
  const navigate = useNavigate();
  return (
    <OnboardingStep
      step={1}
      title="Welcome to SayAI"
      description="Hold a key, speak, and your words appear wherever you are typing."
      footer={<Button onClick={() => void navigate("/onboarding/mic")}>Get started</Button>}
    >
      <p className="mb-4 text-base text-text">
        Your voice stays on this computer unless you choose an online provider.
      </p>
      <ul className="flex flex-col gap-3">
        <li className="flex gap-3 rounded-card border border-border p-4">
          <Laptop aria-hidden="true" className="mt-0.5 h-5 w-5 shrink-0 text-icon" />
          <div>
            <p className="font-medium text-text">On this computer (default)</p>
            <p className="text-sm text-text-muted">
              Speech is turned into text by a model on this PC. Works offline. No account needed.
            </p>
          </div>
        </li>
        <li className="flex gap-3 rounded-card border border-border p-4">
          <Cloud aria-hidden="true" className="mt-0.5 h-5 w-5 shrink-0 text-icon" />
          <div>
            <p className="font-medium text-text">Online provider (optional)</p>
            <p className="text-sm text-text-muted">
              You can add your own key for a service such as Groq or OpenAI later. Audio is then
              sent to that service, and SayAI always shows when that happens.
            </p>
          </div>
        </li>
      </ul>
    </OnboardingStep>
  );
}
