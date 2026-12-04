import { Navigate, type RouteObject } from "react-router";
import { OnboardingFrame, Shell } from "@/app/Shell";
import { Placeholder } from "@/pages/Placeholder";

/** Route table (UI_SPEC §2). Pages arrive in T-065…T-077 and replace placeholders. */
export const routes: RouteObject[] = [
  {
    path: "/onboarding",
    element: <OnboardingFrame />,
    children: [
      { index: true, element: <Navigate to="welcome" replace /> },
      {
        path: "welcome",
        element: (
          <Placeholder title="Welcome to SayAI" description="Speak anywhere; text appears." />
        ),
      },
      {
        path: "mic",
        element: <Placeholder title="Microphone" description="Pick and test your microphone." />,
      },
      {
        path: "hardware",
        element: <Placeholder title="Your computer" description="What SayAI found on this PC." />,
      },
      {
        path: "model",
        element: (
          <Placeholder title="Choose a model" description="Our recommendation for this PC." />
        ),
      },
      {
        path: "try",
        element: <Placeholder title="Try it" description="Hold your hotkey and speak." />,
      },
    ],
  },
  {
    path: "/",
    element: <Shell />,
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
