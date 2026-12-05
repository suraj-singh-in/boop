import { translate, type Language } from "@/i18n";
import type { ComputeDevice } from "@/lib/ipc/generated/ComputeDevice";
import type { GpuDevice } from "@/lib/ipc/generated/GpuDevice";

/** English hint (tests); the page reads `settings.speech.processorHint`. */
export const PROCESSOR_HINT = translate("en", "settings.speech.processorHint");

const AUTO = "auto";
const CPU = "cpu";

/** Select value for a stored choice: "auto", "cpu" or "gpu:<index>". */
export function deviceToValue(device: ComputeDevice): string {
  return device.kind === "gpu" ? `gpu:${device.index}` : device.kind;
}

/** Stored choice for a Select value; anything unrecognised means automatic. */
export function valueToDevice(value: string): ComputeDevice {
  if (value === CPU) return { kind: "cpu" };
  const match = /^gpu:(\d+)$/.exec(value);
  if (match?.[1] !== undefined) return { kind: "gpu", index: Number(match[1]) };
  return { kind: AUTO };
}

/** "NVIDIA GeForce RTX 3050 Laptop GPU · 4 GB" (memory omitted when unknown). */
export function gpuLabel(gpu: GpuDevice): string {
  if (gpu.vramMb === null || gpu.vramMb <= 0) return gpu.name;
  const gb = gpu.vramMb / 1024;
  const text = gb >= 1 ? String(Math.round(gb)) : gb.toFixed(1);
  return `${gpu.name} · ${text} GB`;
}

export interface ProcessorOption {
  value: string;
  label: string;
}

/**
 * Picker options. A saved GPU that is no longer present stays selectable (as
 * "Graphics card N (not found)") so the Select never shows a wrong value; the engine
 * falls back to automatic for it.
 */
export function processorOptions(
  gpus: GpuDevice[],
  current: ComputeDevice,
  lang: Language = "en",
): ProcessorOption[] {
  const options: ProcessorOption[] = [
    { value: AUTO, label: translate(lang, "settings.speech.processorAuto") },
    { value: CPU, label: translate(lang, "settings.speech.processorCpu") },
    ...gpus.map((g) => ({
      value: deviceToValue({ kind: "gpu", index: g.index }),
      label: gpuLabel(g),
    })),
  ];
  if (current.kind === "gpu" && !gpus.some((g) => g.index === current.index)) {
    options.push({
      value: deviceToValue(current),
      label: translate(lang, "settings.speech.processorMissing", { n: current.index + 1 }),
    });
  }
  return options;
}
