import type { Diagnostics } from "@/lib/ipc/generated/Diagnostics";
import type { Fact } from "@/lib/ipc/generated/Fact";
import type { HardwareProfile } from "@/lib/ipc/generated/HardwareProfile";

const GIB = 1024 ** 3;

function fact<T>(f: Fact<T>, show: (v: T) => string = String): string {
  return f.status === "known" ? show(f.value) : "unknown";
}

/** "windows 11 (x86_64)" style OS line. */
export function osLine(hw: HardwareProfile): string {
  return `${hw.os.family} ${fact(hw.os.version)} (${hw.os.arch})`;
}

export function cpuLine(hw: HardwareProfile): string {
  const phys = fact(hw.cpu.physicalCores);
  const logical = fact(hw.cpu.logicalCores);
  return `${fact(hw.cpu.brand)}, ${phys} cores / ${logical} threads`;
}

export function ramLine(hw: HardwareProfile): string {
  return fact(hw.memory.totalBytes, (b) => `${(b / GIB).toFixed(1)} GB`);
}

export function gpuLines(hw: HardwareProfile): string[] {
  return hw.gpus.map((g) => {
    const vram = fact(g.dedicatedMemoryBytes, (b) => `${(b / GIB).toFixed(1)} GB`);
    return `${g.name} (${g.integrated ? "integrated" : `${vram} VRAM`})`;
  });
}

/** Plain-text report for "Copy diagnostics". Holds no transcript text, prompts or keys. */
export function diagnosticsText(d: Diagnostics, hw?: HardwareProfile): string {
  const lines = ["SayAI diagnostics", `App version: ${d.appVersion}`];
  if (hw) {
    lines.push(`OS: ${osLine(hw)}`, `CPU: ${cpuLine(hw)}`, `RAM: ${ramLine(hw)}`);
    const gpus = gpuLines(hw);
    lines.push(`GPUs: ${gpus.length > 0 ? gpus.join("; ") : "none found"}`);
  }
  lines.push(
    "",
    "Speech",
    `Provider: ${d.activeProviderId}`,
    `Model: ${d.activeModelId ?? "none"}`,
    `Compute device: ${d.computeDevice}`,
    `Language: ${d.language}`,
    `Local-only: ${d.localOnly ? "on" : "off"}`,
    "",
    "Folders",
    `Data: ${d.dataFolder}`,
    `Logs: ${d.logFolder}`,
    `Models: ${d.modelFolder}`,
    "",
    "Recent log lines (perf, capture, cli, hook)",
    ...(d.logLines.length > 0 ? d.logLines : ["(none)"]),
  );
  return lines.join("\n");
}
