import { useState } from "react";
import { Volume2 } from "lucide-react";
import { PageHeader } from "@/components/PageHeader";
import { toast } from "@/components/toast/toastStore";
import { Button } from "@/components/ui/Button";
import { Switch } from "@/components/ui/Switch";
import { MicCheck } from "@/features/audio/MicCheck";
import { useT } from "@/i18n";
import { previewCue } from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";
import { SettingsTabs } from "./SettingsTabs";
import { useSettings } from "./useSettings";

/** T-104: start/stop/error cue sounds. */
function SoundCues() {
  const t = useT();
  const { query, save } = useSettings();
  // Volume follows the slider while dragging; saved when released.
  const [dragVolume, setDragVolume] = useState<number | null>(null);
  if (!query.data) return null;
  const settings = query.data;
  const sounds = settings.sounds;
  const volume = dragVolume ?? sounds.volume;

  const write = (patch: Partial<typeof sounds>) =>
    save.mutate(
      { ...settings, sounds: { ...sounds, ...patch } },
      { onError: (e) => toast.error(errorMessage(e)) },
    );
  const commitVolume = () => {
    if (dragVolume !== null && dragVolume !== sounds.volume) write({ volume: dragVolume });
    setDragVolume(null);
  };

  return (
    <section aria-labelledby="sound-cues-title" className="mt-8 flex flex-col gap-4">
      <h2 id="sound-cues-title" className="text-lg font-semibold text-text">
        {t("settings.audio.soundsTitle")}
      </h2>
      <Switch
        label={t("settings.audio.soundCues")}
        description={t("settings.audio.soundCuesHint")}
        checked={sounds.enabled}
        onCheckedChange={(enabled) => write({ enabled })}
      />
      <div className="flex flex-wrap items-center gap-3">
        <label htmlFor="cue-volume" className="text-sm text-text">
          {t("settings.audio.volume")}
        </label>
        <input
          id="cue-volume"
          type="range"
          min={0}
          max={100}
          step={5}
          value={volume}
          disabled={!sounds.enabled}
          aria-valuetext={`${volume}%`}
          className="w-48 accent-primary"
          onChange={(e) => setDragVolume(Number(e.target.value))}
          onPointerUp={commitVolume}
          onKeyUp={commitVolume}
          onBlur={commitVolume}
        />
        <span className="w-10 text-sm text-text-secondary tabular-nums">{volume}%</span>
        <Button
          variant="secondary"
          size="sm"
          icon={<Volume2 className="h-4 w-4" />}
          disabled={!sounds.enabled}
          onClick={() => void previewCue("start").catch((e) => toast.error(errorMessage(e)))}
        >
          {t("settings.audio.play")}
        </Button>
      </div>
    </section>
  );
}

/** S13 — microphone choice, live meter and 3 s test (P0-09); cue sounds (T-104). */
export function AudioSettingsPage() {
  const t = useT();
  return (
    <>
      <SettingsTabs />
      <PageHeader title={t("settings.audio.title")} description={t("settings.audio.description")} />
      <MicCheck />
      <SoundCues />
    </>
  );
}
