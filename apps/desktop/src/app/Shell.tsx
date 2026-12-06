import { useEffect } from "react";
import { Outlet, useNavigate } from "react-router";
import { onEvent } from "@/lib/ipc/events";
import { Sidebar } from "@/components/Sidebar";
import { Toaster } from "@/components/toast/Toaster";
import { HinglishOffer } from "@/features/hinglish/HinglishOffer";
import { DiagnosticsDialog } from "@/features/diagnostics/DiagnosticsDialog";

/** Main window frame: sidebar + an inset content panel (S6 layout). */
export function Shell() {
  const navigate = useNavigate();
  // A note finished transcribing: Rust brought the window forward; show the note.
  useEffect(() => {
    const off = onEvent("open_note", (id) => void navigate(`/notes/${id}`));
    return () => void off.then((f) => f()).catch(() => undefined);
  }, [navigate]);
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
      <HinglishOffer />
    </div>
  );
}

/** Onboarding has no sidebar: one centred card over the app background. */
export function OnboardingFrame() {
  return (
    <div className="flex h-full overflow-y-auto overscroll-contain bg-sidebar p-6 text-text">
      <main className="mx-auto mt-8 mb-6 h-fit w-full max-w-xl rounded-card border border-border bg-surface p-8 shadow-card">
        <Outlet />
      </main>
      <Toaster />
    </div>
  );
}
