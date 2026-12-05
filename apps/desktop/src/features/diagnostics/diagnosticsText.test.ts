import { describe, expect, it } from "vitest";
import type { Diagnostics } from "@/lib/ipc/generated/Diagnostics";
import type { HardwareProfile } from "@/lib/ipc/generated/HardwareProfile";
import { diagnosticsText } from "./diagnosticsText";

const d: Diagnostics = {
  appVersion: "1.2.3",
  activeProviderId: "whisper-local",
  computeDevice: "gpu 1",
  language: "en",
  localOnly: true,
  dataFolder: "C:\\data",
  logFolder: "C:\\logs",
  modelFolder: "D:\\models",
  logLines: ["t DEBUG perf: stream closed"],
};

const hw = {
  os: {
    family: "windows",
    version: { status: "known", value: "11", source: "OS" },
    arch: "x86_64",
  },
  cpu: {
    brand: { status: "known", value: "Ryzen 7", source: "cpuid" },
    logicalCores: { status: "known", value: 16, source: "OS" },
    physicalCores: { status: "unknown", reason: "n/a" },
    features: [],
  },
  memory: {
    totalBytes: { status: "known", value: 16 * 1024 ** 3, source: "OS" },
    availableBytes: { status: "unknown", reason: "n/a" },
  },
  gpus: [
    {
      name: "RTX 3050",
      vendor: "nvidia",
      dedicatedMemoryBytes: { status: "known", value: 4 * 1024 ** 3, source: "DXGI" },
      integrated: false,
      backends: ["vulkan"],
    },
  ],
} as unknown as HardwareProfile;

describe("diagnosticsText", () => {
  it("lists version, hardware, speech setup, folders and log lines", () => {
    const t = diagnosticsText(d, hw);
    expect(t).toContain("App version: 1.2.3");
    expect(t).toContain("windows 11 (x86_64)");
    expect(t).toContain("Ryzen 7, unknown cores / 16 threads");
    expect(t).toContain("RAM: 16.0 GB");
    expect(t).toContain("RTX 3050 (4.0 GB VRAM)");
    expect(t).toContain("Model: none");
    expect(t).toContain("Compute device: gpu 1");
    expect(t).toContain("Local-only: on");
    expect(t).toContain("Logs: C:\\logs");
    expect(t).toContain("perf: stream closed");
    expect(t.toLowerCase()).not.toContain("transcript");
  });

  it("works before the hardware profile has loaded", () => {
    const t = diagnosticsText({ ...d, logLines: [], activeModelId: "m1" });
    expect(t).not.toContain("CPU:");
    expect(t).toContain("Model: m1");
    expect(t).toContain("(none)");
  });
});
