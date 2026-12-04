import { describe, expect, it } from "vitest";
import type { GpuDevice } from "@/lib/ipc/generated/GpuDevice";
import { deviceToValue, gpuLabel, processorOptions, valueToDevice } from "./speechDevice";

const RTX: GpuDevice = { index: 1, name: "NVIDIA GeForce RTX 3050 Laptop GPU", vramMb: 4096 };
const IGPU: GpuDevice = { index: 0, name: "AMD Radeon Graphics", vramMb: null };

describe("speechDevice", () => {
  it("round-trips every choice through the Select value", () => {
    for (const d of [{ kind: "auto" }, { kind: "cpu" }, { kind: "gpu", index: 2 }] as const) {
      expect(valueToDevice(deviceToValue(d))).toEqual(d);
    }
    expect(deviceToValue({ kind: "gpu", index: 1 })).toBe("gpu:1");
  });

  it("treats unknown values as automatic", () => {
    expect(valueToDevice("")).toEqual({ kind: "auto" });
    expect(valueToDevice("gpu:x")).toEqual({ kind: "auto" });
  });

  it("labels GPUs with memory in GB when known", () => {
    expect(gpuLabel(RTX)).toBe("NVIDIA GeForce RTX 3050 Laptop GPU · 4 GB");
    expect(gpuLabel(IGPU)).toBe("AMD Radeon Graphics");
    expect(gpuLabel({ ...IGPU, vramMb: 512 })).toBe("AMD Radeon Graphics · 0.5 GB");
  });

  it("lists automatic, CPU, then one option per GPU", () => {
    const opts = processorOptions([IGPU, RTX], { kind: "auto" });
    expect(opts.map((o) => o.value)).toEqual(["auto", "cpu", "gpu:0", "gpu:1"]);
    expect(opts[0]?.label).toBe("Automatic (recommended)");
    expect(opts[1]?.label).toBe("CPU only");
  });

  it("keeps a saved GPU that disappeared selectable", () => {
    const opts = processorOptions([IGPU], { kind: "gpu", index: 3 });
    expect(opts.at(-1)).toEqual({ value: "gpu:3", label: "Graphics card 4 (not found)" });
  });
});
