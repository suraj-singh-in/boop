import { translate, type Language } from "@/i18n";
import { formatWindowsSize } from "@/lib/format/bytes";
import type { Fact } from "@/lib/ipc/generated/Fact";
import type { GpuBackend } from "@/lib/ipc/generated/GpuBackend";
import type { HardwareProfile } from "@/lib/ipc/generated/HardwareProfile";

/** react-query key for the cached hardware profile (shared with the model step). */
export const HARDWARE_QUERY_KEY = ["hardware-profile"] as const;

/** One line on a hardware card. `value` null means "Couldn't detect" (never 0). */
export interface FactRow {
  label: string;
  value: string | null;
  /** "How we know" for known values; the reason for unknown ones. */
  note: string;
}

export interface HardwareCardView {
  id: "cpu" | "memory" | "graphics" | "storage";
  title: string;
  rows: FactRow[];
}

function row<T>(label: string, fact: Fact<T>, show: (v: T) => string): FactRow {
  return fact.status === "known"
    ? { label, value: show(fact.value), note: fact.source }
    : { label, value: null, note: fact.reason };
}

const BACKEND_NAME: Record<GpuBackend, string> = { vulkan: "Vulkan", cuda: "CUDA", metal: "Metal" };

/** Backends SayAI can use on this GPU; CPU always works. */
export function backendsLabel(backends: GpuBackend[]): string {
  return ["CPU", ...backends.map((b) => BACKEND_NAME[b])].join(", ");
}

/** The four S3 cards (UI_SPEC §7 S3) from a hardware profile. */
export function hardwareCards(p: HardwareProfile, lang: Language = "en"): HardwareCardView[] {
  const t = (key: Parameters<typeof translate>[1], vars?: Record<string, string>) =>
    translate(lang, key, vars);
  const cores = p.cpu.physicalCores.status === "known" ? p.cpu.physicalCores : p.cpu.logicalCores;
  const graphics: FactRow[] =
    p.gpus.length === 0
      ? [
          {
            label: t("onboarding.hw.graphics"),
            value: null,
            note: t("onboarding.hw.noAdapter"),
          },
        ]
      : p.gpus.flatMap((g) => [
          {
            label: g.integrated ? t("onboarding.hw.integrated") : t("onboarding.hw.dedicated"),
            value: g.name,
            note: t("onboarding.hw.backends", { list: backendsLabel(g.backends) }),
          },
          row(t("onboarding.hw.videoMemory"), g.dedicatedMemoryBytes, formatWindowsSize),
        ]);
  return [
    {
      id: "cpu",
      title: t("onboarding.hw.processor"),
      rows: [
        row(t("onboarding.hw.model"), p.cpu.brand, (v) => v),
        row(
          p.cpu.physicalCores.status === "known"
            ? t("onboarding.hw.cores")
            : t("onboarding.hw.threads"),
          cores,
          (v) => `${v}`,
        ),
      ],
    },
    {
      id: "memory",
      title: t("onboarding.hw.memory"),
      rows: [
        row(t("onboarding.hw.total"), p.memory.totalBytes, formatWindowsSize),
        row(t("onboarding.hw.availableNow"), p.memory.availableBytes, formatWindowsSize),
      ],
    },
    { id: "graphics", title: t("onboarding.hw.graphics"), rows: graphics },
    {
      id: "storage",
      title: t("onboarding.hw.storage"),
      rows: [
        {
          label: t("onboarding.hw.modelFolder"),
          value: p.disk.modelRoot,
          note: t("onboarding.hw.modelFolderNote"),
        },
        row(t("onboarding.hw.freeSpace"), p.disk.freeBytes, formatWindowsSize),
      ],
    },
  ];
}
