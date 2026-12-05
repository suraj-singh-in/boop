import type { ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { CircleAlert } from "lucide-react";
import { Navigate } from "react-router";
import { SETTINGS_QUERY_KEY } from "@/app/queryKeys";
import { Logo } from "@/components/Logo";
import { Button } from "@/components/ui/Button";
import { EmptyState } from "@/components/ui/EmptyState";
import { useT } from "@/i18n";
import { errorMessage } from "@/lib/ipc/errors";
import { getSettings } from "@/lib/ipc/commands";

/** About 5 s of retries while the backend starts. */
export const START_RETRIES = 10;

/**
 * Sends a first run to onboarding. The main app is shown only once settings say
 * onboarding is done: on a fresh install the first load can take a few seconds, and
 * showing the main screens meanwhile made them fail before the redirect.
 */
export function OnboardingGate({ children }: { children: ReactNode }) {
  const t = useT();
  const settings = useQuery({
    queryKey: SETTINGS_QUERY_KEY,
    queryFn: getSettings,
    // The backend may still be starting on the very first launch: keep the start-up
    // screen for a few seconds before calling it an error.
    retry: START_RETRIES,
    retryDelay: 500,
  });
  if (settings.isPending) {
    return (
      <div
        role="status"
        aria-busy="true"
        aria-label={t("common.starting")}
        className="flex h-screen items-center justify-center bg-bg"
      >
        <div className="animate-pulse">
          <Logo />
        </div>
      </div>
    );
  }
  // A failed refresh with settings already loaded keeps the app (it has good data).
  if (settings.isError && !settings.data) {
    return (
      <div className="flex h-screen items-center justify-center bg-bg p-6">
        <EmptyState
          icon={<CircleAlert />}
          title={t("common.settingsLoadError")}
          description={errorMessage(settings.error)}
          action={
            <Button variant="secondary" onClick={() => void settings.refetch()}>
              {t("common.tryAgain")}
            </Button>
          }
        />
      </div>
    );
  }
  if (!settings.data?.ui.onboardingCompleted) {
    return <Navigate to="/onboarding/welcome" replace />;
  }
  return <>{children}</>;
}
