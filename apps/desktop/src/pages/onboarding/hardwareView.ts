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

/**
 * Sizes in binary units labelled GB, matching what Windows shows
 * (a 16 GiB laptop reads "16 GB", not "17.2 GB").
 */
export function formatWindowsSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "—";
  const gib = bytes / 1024 ** 3;
  if (gib >= 1) return `${gib >= 10 ? Math.round(gib) : Math.round(gib * 10) / 10} GB`;
  return `${Math.round(bytes / 1024 ** 2)} MB`;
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
export function hardwareCards(p: HardwareProfile): HardwareCardView[] {
  const cores = p.cpu.physicalCores.status === "known" ? p.cpu.physicalCores : p.cpu.logicalCores;
  const graphics: FactRow[] =
    p.gpus.length === 0
      ? [{ label: "Graphics", value: null, note: "No graphics adapter was reported by Windows." }]
      : p.gpus.flatMap((g) => [
          {
            label: g.integrated ? "Integrated" : "Dedicated",
            value: g.name,
            note: `Backends: ${backendsLabel(g.backends)}`,
          },
          row("Video memory", g.dedicatedMemoryBytes, formatWindowsSize),
        ]);
  return [
    {
      id: "cpu",
      title: "Processor",
      rows: [
        row("Model", p.cpu.brand, (v) => v),
        row(p.cpu.physicalCores.status === "known" ? "Cores" : "Threads", cores, (v) => `${v}`),
      ],
    },
    {
      id: "memory",
      title: "Memory",
      rows: [
        row("Total", p.memory.totalBytes, formatWindowsSize),
        row("Available now", p.memory.availableBytes, formatWindowsSize),
      ],
    },
    { id: "graphics", title: "Graphics", rows: graphics },
    {
      id: "storage",
      title: "Storage",
      rows: [
        { label: "Model folder", value: p.disk.modelRoot, note: "Change it in the next step." },
        row("Free space", p.disk.freeBytes, formatWindowsSize),
      ],
    },
  ];
}
