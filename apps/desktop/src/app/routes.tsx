import { Navigate, type RouteObject } from "react-router";
import { OnboardingFrame, Shell } from "@/app/Shell";
import { HardwarePage } from "@/pages/onboarding/HardwarePage";
import { ModelPage } from "@/pages/onboarding/ModelPage";
import { TryPage } from "@/pages/onboarding/TryPage";
import { OnboardingGate } from "@/app/OnboardingGate";
import { MicPage } from "@/pages/onboarding/MicPage";
import { WelcomePage } from "@/pages/onboarding/WelcomePage";
import { Placeholder } from "@/pages/Placeholder";

/** Route table (UI_SPEC §2). Pages arrive in T-065…T-077 and replace placeholders. */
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
      {
        index: true,
        element: <Placeholder title="Home" description="Your recent dictations and notes." />,
      },
      {
        path: "history",
        element: <Placeholder title="History" description="Search everything you dictated." />,
      },
      {
        path: "history/:id",
        element: <Placeholder title="Transcript" description="Text, segments and actions." />,
      },
      {
        path: "notes",
        element: <Placeholder title="Notes" description="Longer recordings and typed notes." />,
      },
      {
        path: "notes/:id",
        element: <Placeholder title="Note" description="Record, pause and edit." />,
      },
      {
        path: "models",
        element: <Placeholder title="Models" description="Speech models on this computer." />,
      },
      { path: "settings", element: <Navigate to="/settings/general" replace /> },
      {
        path: "settings/general",
        element: <Placeholder title="General" description="Hotkey, language and theme." />,
      },
      {
        path: "settings/audio",
        element: <Placeholder title="Audio" description="Microphone and level test." />,
      },
      {
        path: "settings/speech",
        element: <Placeholder title="Speech providers" description="On this computer or online." />,
      },
      {
        path: "settings/ai",
        element: <Placeholder title="AI" description="Auto-polish and AI providers." />,
      },
      {
        path: "settings/privacy",
        element: (
          <Placeholder title="Privacy" description="Local-only mode and history retention." />
        ),
      },
      { path: "*", element: <Navigate to="/" replace /> },
    ],
  },
];
