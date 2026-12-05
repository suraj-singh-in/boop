import { Outlet } from "react-router";
import { Sidebar } from "@/components/Sidebar";
import { Toaster } from "@/components/toast/Toaster";
import { DiagnosticsDialog } from "@/features/diagnostics/DiagnosticsDialog";

/** Main window frame: sidebar + an inset content panel (S6 layout). */
export function Shell() {
  return (
    <div className="flex h-screen bg-sidebar text-text">
      <Sidebar />
      <main className="m-2 ml-0 flex-1 overflow-y-auto overscroll-contain rounded-card border border-border bg-surface">
        <div className="mx-auto max-w-4xl px-10 py-8">
          <Outlet />
        </div>
      </main>
      <Toaster />
      <DiagnosticsDialog />
    </div>
  );
}

/** Onboarding has no sidebar: one centred card over the app background. */
export function OnboardingFrame() {
  return (
    <div className="flex h-full overflow-y-auto overscroll-contain bg-sidebar p-6 text-text">
      <main className="m-auto w-full max-w-xl rounded-card border border-border bg-surface p-8 shadow-card">
        <Outlet />
      </main>
      <Toaster />
    </div>
  );
}
