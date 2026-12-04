import type { ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { Navigate } from "react-router";
import { SETTINGS_QUERY_KEY } from "@/app/queryKeys";
import { getSettings } from "@/lib/ipc/commands";

/**
 * Sends a first run to onboarding. While settings load, or if they fail to load,
 * the main app shows (pages report their own errors).
 */
export function OnboardingGate({ children }: { children: ReactNode }) {
  const settings = useQuery({ queryKey: SETTINGS_QUERY_KEY, queryFn: getSettings });
  if (settings.data && !settings.data.ui.onboardingCompleted) {
    return <Navigate to="/onboarding/welcome" replace />;
  }
  return <>{children}</>;
}
