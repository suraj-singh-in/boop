import { useEffect, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { CircleAlert, CircleCheck, MicOff } from "lucide-react";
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
import { useT } from "@/i18n";
import { errorMessage } from "@/lib/ipc/errors";
import { onEvent } from "@/lib/ipc/events";
import { useReducedMotion } from "@/lib/useReducedMotion";
import { SETTINGS_QUERY_KEY } from "@/app/queryKeys";
import { micVerdict, MIC_TEST_MS, type MicVerdict } from "@/pages/onboarding/micCheck";

const VERDICT_KEYS = {
  heard: "micCheck.heard",
  silent: "micCheck.silent",
  too_loud: "micCheck.tooLoud",
} as const;

/** Select value for "follow the Windows default microphone". */
const SYSTEM_DEFAULT = "";

/**
 * Microphone picker, live level meter and 3 s check (P0-09). Used by onboarding S2 and
 * Settings → Audio. The meter runs while mounted; nothing is recorded.
 */
export function MicCheck() {
  const t = useT();
  const queryClient = useQueryClient();
  const reducedMotion = useReducedMotion();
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
    startMicTest().catch((e: unknown) => alive && setMeterError(errorMessage(e)));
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
      setSelectError(errorMessage(e));
    }
  };

  const runTest = () => {
    setVerdict(null);
    testMax.current = { rms: 0, peak: 0 };
    setTesting(true);
  };

  let body;
  if (devices.isPending) {
    body = <Skeleton height={40} />;
  } else if (devices.isError) {
    body = (
      <EmptyState
        icon={<CircleAlert />}
        title={t("micCheck.listErrorTitle")}
        description={errorMessage(devices.error)}
        action={
          <Button variant="secondary" onClick={() => void devices.refetch()}>
            {t("common.tryAgain")}
          </Button>
        }
      />
    );
  } else if (devices.data.length === 0) {
    body = (
      <EmptyState
        icon={<MicOff />}
        title={t("micCheck.noneTitle")}
        description={t("micCheck.noneBody")}
        action={
          <Button variant="secondary" onClick={() => void devices.refetch()}>
            {t("micCheck.scanAgain")}
          </Button>
        }
      />
    );
  } else {
    const options = [
      { value: SYSTEM_DEFAULT, label: t("micCheck.windowsDefault") },
      ...devices.data.map((d) => ({
        value: d.id,
        label: d.isDefault ? t("micCheck.defaultSuffix", { name: d.name }) : d.name,
      })),
    ];
    body = (
      <div className="flex flex-col gap-5">
        <Select
          label={t("micCheck.microphone")}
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
            <p className="text-sm text-text-muted">{t("micCheck.speakHint")}</p>
          )}
        </div>
        <div className="flex flex-col items-start gap-2">
          <Button variant="secondary" loading={testing} onClick={runTest}>
            {testing ? t("micCheck.testing") : t("micCheck.test")}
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
              {t(VERDICT_KEYS[verdict])}
            </p>
          )}
        </div>
      </div>
    );
  }

  return body;
}
