import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  CircleAlert,
  Cpu,
  HardDrive,
  Info,
  MemoryStick,
  MonitorCog,
  RefreshCw,
} from "lucide-react";
import type { ReactNode } from "react";
import { useNavigate } from "react-router";
import { useLanguage, useT } from "@/i18n";
import { Button } from "@/components/ui/Button";
import { EmptyState } from "@/components/ui/EmptyState";
import { Skeleton } from "@/components/ui/Skeleton";
import { Tooltip } from "@/components/ui/Tooltip";
import { getHardwareProfile, rescanHardware } from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";
import {
  HARDWARE_QUERY_KEY,
  hardwareCards,
  type FactRow,
  type HardwareCardView,
} from "./hardwareView";
import { OnboardingStep } from "./OnboardingStep";

const ICONS: Record<HardwareCardView["id"], ReactNode> = {
  cpu: <Cpu />,
  memory: <MemoryStick />,
  graphics: <MonitorCog />,
  storage: <HardDrive />,
};

function FactLine({ row }: { row: FactRow }) {
  const t = useT();
  const known = row.value !== null;
  return (
    <div className="flex items-start justify-between gap-3 py-1">
      <dt className="shrink-0 text-sm text-text-muted">{row.label}</dt>
      <dd className="flex min-w-0 items-center gap-1 text-right text-sm text-text">
        <span className={known ? "break-words" : "text-text-muted"} title={row.value ?? undefined}>
          {row.value ?? t("onboarding.hw.cantDetect")}
        </span>
        <Tooltip content={known ? t("onboarding.hw.howWeKnow", { note: row.note }) : row.note}>
          <button
            type="button"
            aria-label={
              known
                ? t("onboarding.hw.howWeKnowLabel", { label: row.label })
                : t("onboarding.hw.whyUnknown", { label: row.label })
            }
            className="inline-flex shrink-0 rounded-sm text-icon focus-visible:outline-2 focus-visible:outline-primary"
          >
            <Info aria-hidden="true" className="h-3.5 w-3.5" />
          </button>
        </Tooltip>
      </dd>
    </div>
  );
}

function HardwareCard({ card }: { card: HardwareCardView }) {
  return (
    <section
      aria-labelledby={`hw-${card.id}`}
      className="rounded-card border border-border bg-surface p-4"
    >
      <h2 id={`hw-${card.id}`} className="mb-2 flex items-center gap-2 font-medium text-text">
        <span aria-hidden="true" className="inline-flex h-4 w-4 text-icon [&>svg]:h-4 [&>svg]:w-4">
          {ICONS[card.id]}
        </span>
        {card.title}
      </h2>
      <dl>
        {card.rows.map((r, i) => (
          <FactLine key={`${r.label}-${i}`} row={r} />
        ))}
      </dl>
    </section>
  );
}

/** S3 — what Boop found on this PC, scanned locally (P0-02). */
export function HardwarePage() {
  const navigate = useNavigate();
  const t = useT();
  const lang = useLanguage();
  const queryClient = useQueryClient();
  const profile = useQuery({ queryKey: HARDWARE_QUERY_KEY, queryFn: getHardwareProfile });
  const rescan = useMutation({
    mutationFn: rescanHardware,
    onSuccess: (p) => queryClient.setQueryData(HARDWARE_QUERY_KEY, p),
  });

  let body: ReactNode;
  if (profile.isPending) {
    body = (
      <div aria-busy="true" className="grid gap-3 sm:grid-cols-2">
        {[0, 1, 2, 3].map((i) => (
          <Skeleton key={i} height={112} />
        ))}
      </div>
    );
  } else if (profile.isError) {
    body = (
      <EmptyState
        icon={<CircleAlert />}
        title={t("onboarding.hardware.loadErrorTitle")}
        description={t("onboarding.hardware.loadErrorBody", { error: errorMessage(profile.error) })}
        action={
          <Button variant="secondary" onClick={() => void profile.refetch()}>
            {t("common.tryAgain")}
          </Button>
        }
      />
    );
  } else {
    body = (
      <div className="grid gap-3 sm:grid-cols-2">
        {hardwareCards(profile.data, lang).map((c) => (
          <HardwareCard key={c.id} card={c} />
        ))}
      </div>
    );
  }

  return (
    <OnboardingStep
      step={3}
      title={t("onboarding.hardware.title")}
      description={t("onboarding.hardware.description")}
      footer={
        <>
          <Button
            variant="ghost"
            icon={<RefreshCw className="h-4 w-4" />}
            loading={rescan.isPending}
            disabled={profile.isPending}
            onClick={() => rescan.mutate()}
            className="mr-auto"
          >
            {t("onboarding.hardware.scanAgain")}
          </Button>
          <Button variant="ghost" onClick={() => void navigate("/onboarding/mic")}>
            {t("onboarding.back")}
          </Button>
          <Button onClick={() => void navigate("/onboarding/model")}>
            {t("onboarding.continue")}
          </Button>
        </>
      }
    >
      {body}
      {rescan.isError && (
        <p role="alert" className="mt-3 text-sm text-danger">
          {errorMessage(rescan.error)}
        </p>
      )}
    </OnboardingStep>
  );
}
