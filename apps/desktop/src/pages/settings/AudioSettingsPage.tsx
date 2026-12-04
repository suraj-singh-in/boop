import { PageHeader } from "@/components/PageHeader";
import { MicCheck } from "@/features/audio/MicCheck";
import { SettingsTabs } from "./SettingsTabs";

/** S13 — microphone choice, live meter and 3 s test (P0-09). */
export function AudioSettingsPage() {
  return (
    <>
      <SettingsTabs />
      <PageHeader title="Audio" description="Microphone and level test." />
      <MicCheck />
    </>
  );
}
