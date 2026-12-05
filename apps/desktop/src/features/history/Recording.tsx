import { useCallback, useEffect, useRef, useState, type KeyboardEvent } from "react";
import { Pause, Play } from "lucide-react";
import { IconButton } from "@/components/ui/IconButton";
import { FOCUS_RING } from "@/components/ui/fieldStyles";
import { useT } from "@/i18n";
import { getSessionAudio } from "@/lib/ipc/commands";
import { clock } from "./clock";

const SPEEDS = [1, 1.5, 2] as const;

function Player({ url }: { url: string }) {
  const t = useT();
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const [playing, setPlaying] = useState(false);
  const [current, setCurrent] = useState(0);
  const [duration, setDuration] = useState(0);
  const [speedIndex, setSpeedIndex] = useState(0);
  const speed = SPEEDS[speedIndex] ?? 1;

  useEffect(() => {
    const audio = new Audio(url);
    audioRef.current = audio;
    const sync = () => {
      setCurrent(audio.currentTime || 0);
      if (Number.isFinite(audio.duration)) setDuration(audio.duration);
    };
    const onEnded = () => {
      setPlaying(false);
      setCurrent(0);
      audio.currentTime = 0;
    };
    const onPause = () => setPlaying(false);
    audio.addEventListener("timeupdate", sync);
    audio.addEventListener("loadedmetadata", sync);
    audio.addEventListener("durationchange", sync);
    audio.addEventListener("ended", onEnded);
    audio.addEventListener("pause", onPause);
    return () => {
      audio.pause();
      audio.removeEventListener("timeupdate", sync);
      audio.removeEventListener("loadedmetadata", sync);
      audio.removeEventListener("durationchange", sync);
      audio.removeEventListener("ended", onEnded);
      audio.removeEventListener("pause", onPause);
      audioRef.current = null;
    };
  }, [url]);

  const toggle = useCallback(() => {
    const audio = audioRef.current;
    if (!audio) return;
    if (playing) {
      audio.pause();
      setPlaying(false);
    } else {
      setPlaying(true);
      void Promise.resolve(audio.play()).catch(() => setPlaying(false));
    }
  }, [playing]);

  const seek = (value: number) => {
    const audio = audioRef.current;
    if (audio) audio.currentTime = value;
    setCurrent(value);
  };

  const cycleSpeed = () => {
    const next = (speedIndex + 1) % SPEEDS.length;
    setSpeedIndex(next);
    if (audioRef.current) audioRef.current.playbackRate = SPEEDS[next] ?? 1;
  };

  // Buttons handle Space themselves; anywhere else in the player it toggles playback.
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === " " && !(e.target instanceof HTMLButtonElement)) {
      e.preventDefault();
      toggle();
    }
  };

  const valueText = t("recording.position", { current: clock(current), total: clock(duration) });

  return (
    <div
      role="group"
      aria-labelledby="recording-title"
      onKeyDown={onKeyDown}
      className="flex items-center gap-3 rounded-card border border-border bg-surface p-4"
    >
      <IconButton
        variant="secondary"
        label={playing ? t("recording.pause") : t("recording.play")}
        icon={playing ? <Pause className="h-5 w-5" /> : <Play className="h-5 w-5" />}
        onClick={toggle}
      />
      <input
        type="range"
        aria-label={t("recording.seek")}
        aria-valuetext={valueText}
        min={0}
        max={duration}
        step={0.1}
        value={Math.min(current, duration)}
        disabled={duration <= 0}
        onChange={(e) => seek(Number(e.target.value))}
        className={`h-2 min-w-0 flex-1 cursor-pointer accent-primary motion-reduce:transition-none ${FOCUS_RING}`}
      />
      <span className="shrink-0 text-sm tabular-nums text-text-secondary">
        {clock(current)} / {clock(duration)}
      </span>
      <button
        type="button"
        aria-label={t("recording.speed", { rate: String(speed) })}
        onClick={cycleSpeed}
        className={`press h-8 shrink-0 rounded-nav border border-border px-2 text-sm font-medium tabular-nums text-text hover:bg-surface-muted ${FOCUS_RING}`}
      >
        {`${speed}×`}
      </button>
    </div>
  );
}

/** Plays a session's kept recording (T-105). Renders nothing while loading or when none was kept. */
export function Recording({ sessionId }: { sessionId: string }) {
  const t = useT();
  const [url, setUrl] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    let made: string | null = null;
    getSessionAudio(sessionId)
      .then((bytes) => {
        if (!alive || bytes.byteLength === 0) return;
        made = URL.createObjectURL(new Blob([bytes], { type: "audio/wav" }));
        setUrl(made);
      })
      // No recording or no access: the player just doesn't appear.
      .catch(() => undefined);
    return () => {
      alive = false;
      if (made) URL.revokeObjectURL(made);
      setUrl(null);
    };
  }, [sessionId]);

  if (!url) return null;
  return (
    <section aria-labelledby="recording-title" className="mt-6">
      <h2 id="recording-title" className="mb-2 text-sm font-medium text-text">
        {t("recording.title")}
      </h2>
      <Player url={url} />
    </section>
  );
}
