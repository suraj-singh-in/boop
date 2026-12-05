import { Navigate, type RouteObject } from "react-router";
import { OnboardingFrame, Shell } from "@/app/Shell";
import { HardwarePage } from "@/pages/onboarding/HardwarePage";
import { AiPage } from "@/pages/onboarding/AiPage";
import { ModelPage } from "@/pages/onboarding/ModelPage";
import { TryPage } from "@/pages/onboarding/TryPage";
import { OnboardingGate } from "@/app/OnboardingGate";
import { HomePage } from "@/pages/home/HomePage";
import { HistoryPage } from "@/pages/history/HistoryPage";
import { TranscriptPage } from "@/pages/history/TranscriptPage";
import { NoteEditorPage } from "@/pages/notes/NoteEditorPage";
import { NotesPage } from "@/pages/notes/NotesPage";
import { ModelsPage } from "@/pages/models/ModelsPage";
import { AudioSettingsPage } from "@/pages/settings/AudioSettingsPage";
import { GeneralSettingsPage } from "@/pages/settings/GeneralSettingsPage";
import { SpeechSettingsPage } from "@/pages/settings/SpeechSettingsPage";
import { PrivacySettingsPage } from "@/pages/settings/PrivacySettingsPage";
import { AiSettingsPage } from "@/pages/settings/AiSettingsPage";
import { MicPage } from "@/pages/onboarding/MicPage";
import { WelcomePage } from "@/pages/onboarding/WelcomePage";

/** Route table (UI_SPEC §2). */
export const routes: RouteObject[] = [
  {
    path: "/onboarding",
    element: <OnboardingFrame />,
    children: [
      { index: true, element: <Navigate to="welcome" replace /> },
      { path: "welcome", element: <WelcomePage /> },
      { path: "mic", element: <MicPage /> },
      { path: "hardware", element: <HardwarePage /> },
      { path: "model", element: <ModelPage /> },
      { path: "ai", element: <AiPage /> },
      { path: "try", element: <TryPage /> },
    ],
  },
  {
    path: "/",
    element: (
      <OnboardingGate>
        <Shell />
      </OnboardingGate>
    ),
    children: [
      { index: true, element: <HomePage /> },
      { path: "history", element: <HistoryPage /> },
      { path: "history/:id", element: <TranscriptPage /> },
      { path: "notes", element: <NotesPage /> },
      { path: "notes/:id", element: <NoteEditorPage /> },
      { path: "models", element: <ModelsPage /> },
      { path: "settings", element: <Navigate to="/settings/general" replace /> },
      { path: "settings/general", element: <GeneralSettingsPage /> },
      { path: "settings/audio", element: <AudioSettingsPage /> },
      { path: "settings/speech", element: <SpeechSettingsPage /> },
      { path: "settings/ai", element: <AiSettingsPage /> },
      { path: "settings/privacy", element: <PrivacySettingsPage /> },
      { path: "*", element: <Navigate to="/" replace /> },
    ],
  },
];
