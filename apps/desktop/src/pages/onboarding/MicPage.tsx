import { useEffect, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { CircleAlert, CircleCheck, MicOff } from "lucide-react";
import { useNavigate } from "react-router";
import { LevelMeter } from "@/components/LevelMeter";
import { Button } from "@/components/ui/Button";
import { EmptyState } from "@/components/ui/EmptyState";
import { Select } from "@/components/ui/Select";
import { Skeleton } from "@/components/ui/Skeleton";
import {
  getSettings,
  listInputDevices,
  setInputDevice,
  startMicTest,
  stopMicTest,
} from "@/lib/ipc/commands";
import { onEvent } from "@/lib/ipc/events";
import { SETTINGS_QUERY_KEY } from "@/app/queryKeys";
import { micVerdict, MIC_TEST_MS, VERDICT_TEXT, type MicVerdict } from "./micCheck";
import { OnboardingStep } from "./OnboardingStep";

/** Select value for "follow the Windows default microphone". */
const SYSTEM_DEFAULT = "";

const errorText = (e: unknown) => (e instanceof Error ? e.message : "Something went wrong.");

function usePrefersReducedMotion(): boolean {
  const [reduced] = useState(
    () =>
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches,
  );
  return reduced;
}

/** S2 — pick a microphone, watch the live meter, run a 3 s check (P0-09). */
export function MicPage() {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const reducedMotion = usePrefersReducedMotion();
  const devices = useQuery({ queryKey: ["input-devices"], queryFn: listInputDevices });
  const settings = useQuery({ queryKey: SETTINGS_QUERY_KEY, queryFn: getSettings });

  const [level, setLevel] = useState({ rms: 0, peak: 0 });
  const [meterError, setMeterError] = useState<string | null>(null);
  const [testing, setTesting] = useState(false);
  const [verdict, setVerdict] = useState<MicVerdict | null>(null);
  const [selectError, setSelectError] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const testMax = useRef<{ rms: number; peak: number } | null>(null);

  // Live meter while this screen is open; nothing is recorded.
  useEffect(() => {
    let alive = true;
    const off = onEvent("audio_level", ({ rms, peak }) => {
      if (!alive) return;
      setLevel({ rms, peak });
      const m = testMax.current;
      if (m) testMax.current = { rms: Math.max(m.rms, rms), peak: Math.max(m.peak, peak) };
    });
    startMicTest().catch((e: unknown) => alive && setMeterError(errorText(e)));
    return () => {
      alive = false;
      void off.then((f) => f()).catch(() => undefined);
      void stopMicTest().catch(() => undefined);
    };
  }, []);

  useEffect(() => {
    if (!testing) return;
    const id = setTimeout(() => {
      const m = testMax.current ?? { rms: 0, peak: 0 };
      testMax.current = null;
      setVerdict(micVerdict(m.rms, m.peak));
      setTesting(false);
    }, MIC_TEST_MS);
    return () => clearTimeout(id);
  }, [testing]);

  const current = selected ?? settings.data?.inputDeviceId ?? SYSTEM_DEFAULT;

  const choose = async (value: string) => {
    setSelected(value);
    setSelectError(null);
    setVerdict(null);
    setMeterError(null);
    try {
      await setInputDevice(value === SYSTEM_DEFAULT ? null : value);
      void queryClient.invalidateQueries({ queryKey: SETTINGS_QUERY_KEY });
      // Restart the meter on the new device.
      await stopMicTest();
      await startMicTest();
    } catch (e) {
      setSelectError(errorText(e));
    }
  };

  const runTest = () => {
    setVerdict(null);
    testMax.current = { rms: 0, peak: 0 };
    setTesting(true);
  };

  const footer = (
    <>
      <Button variant="ghost" onClick={() => void navigate("/onboarding/welcome")}>
        Back
      </Button>
      <Button onClick={() => void navigate("/onboarding/hardware")}>Continue</Button>
    </>
  );

  let body;
  if (devices.isPending) {
    body = <Skeleton height={40} />;
  } else if (devices.isError) {
    body = (
      <EmptyState
        icon={<CircleAlert />}
        title="Couldn't list microphones"
        description={errorText(devices.error)}
        action={
          <Button variant="secondary" onClick={() => void devices.refetch()}>
            Try again
          </Button>
        }
      />
    );
  } else if (devices.data.length === 0) {
    body = (
      <EmptyState
        icon={<MicOff />}
        title="No microphone found"
        description="Plug in a microphone or headset, then scan again."
        action={
          <Button variant="secondary" onClick={() => void devices.refetch()}>
            Scan again
          </Button>
        }
      />
    );
  } else {
    const options = [
      { value: SYSTEM_DEFAULT, label: "Windows default" },
      ...devices.data.map((d) => ({
        value: d.id,
        label: d.isDefault ? `${d.name} (default)` : d.name,
      })),
    ];
    body = (
      <div className="flex flex-col gap-5">
        <Select
          label="Microphone"
          options={options}
          value={current}
          error={selectError ?? undefined}
          onChange={(e) => void choose(e.target.value)}
        />
        <div className="flex flex-col gap-2">
          <LevelMeter rms={level.rms} peak={level.peak} reducedMotion={reducedMotion} />
          {meterError ? (
            <p role="alert" className="text-sm text-danger">
              {meterError}
            </p>
          ) : (
            <p className="text-sm text-text-muted">Speak and watch the bars move.</p>
          )}
        </div>
        <div className="flex flex-col items-start gap-2">
          <Button variant="secondary" loading={testing} onClick={runTest}>
            {testing ? "Listening for 3 seconds…" : "Test for 3 seconds"}
          </Button>
          {verdict && (
            <p
              role="status"
              className={`flex items-center gap-2 text-sm ${verdict === "heard" ? "text-success" : "text-warning"}`}
            >
              {verdict === "heard" ? (
                <CircleCheck aria-hidden="true" className="h-4 w-4" />
              ) : (
                <CircleAlert aria-hidden="true" className="h-4 w-4" />
              )}
              {VERDICT_TEXT[verdict]}
            </p>
          )}
        </div>
      </div>
    );
  }

  return (
    <OnboardingStep
      step={2}
      title="Microphone"
      description="Pick the microphone SayAI should listen to."
      footer={footer}
    >
      {body}
    </OnboardingStep>
  );
}
