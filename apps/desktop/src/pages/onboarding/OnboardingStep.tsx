import type { ReactNode } from "react";

import { useT } from "@/i18n";

export const ONBOARDING_STEPS = 6;

export interface OnboardingStepProps {
  /** 1-based step number. */
  step: number;
  title: string;
  description?: string;
  children: ReactNode;
  /** Buttons row (Back / Continue). */
  footer: ReactNode;
}

/** Shared layout for the six onboarding cards: step counter, title, body, footer. */
export function OnboardingStep({
  step,
  title,
  description,
  children,
  footer,
}: OnboardingStepProps) {
  const t = useT();
  return (
    <section aria-labelledby="onboarding-title" className="flex flex-col gap-6">
      <div>
        <p className="text-xs font-medium uppercase tracking-wide text-text-muted">
          {t("onboarding.step", { step, total: ONBOARDING_STEPS })}
        </p>
        <div aria-hidden="true" className="mt-2 flex gap-1" data-testid="step-dots">
          {Array.from({ length: ONBOARDING_STEPS }, (_, i) => (
            <span
              key={i}
              className={`h-1 flex-1 rounded-pill ${i < step ? "bg-primary" : "bg-border"}`}
            />
          ))}
        </div>
        <h1 id="onboarding-title" className="mt-4 text-xl font-semibold text-text">
          {title}
        </h1>
        {description && <p className="mt-1 text-sm text-text-muted">{description}</p>}
      </div>
      <div>{children}</div>
      {/* Sticky: on long steps (Model, AI) Continue stays in the same place on screen. */}
      <div className="sticky bottom-0 -mx-8 -mb-8 flex items-center justify-end gap-2 rounded-b-card border-t border-border bg-surface px-8 py-4">
        {footer}
      </div>
    </section>
  );
}
