import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, RouterProvider } from "react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import type { HardwareProfile } from "@/lib/ipc/generated/HardwareProfile";
import { HardwarePage } from "./HardwarePage";
import { formatWindowsSize } from "@/lib/format/bytes";
import { backendsLabel, hardwareCards } from "./hardwareView";

const cmd = vi.hoisted(() => ({
  getHardwareProfile: vi.fn<() => Promise<HardwareProfile>>(),
  rescanHardware: vi.fn<() => Promise<HardwareProfile>>(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);

const GiB = 1024 ** 3;
const known = <T,>(value: T, source = "WMI") => ({ status: "known" as const, value, source });
const unknown = (reason: string) => ({ status: "unknown" as const, reason });

/** This laptop: Ryzen + RTX 3050 + Radeon iGPU. */
const LAPTOP: HardwareProfile = {
  scannedAt: "2026-12-04T07:00:00Z",
  os: { family: "windows", version: known("11"), arch: "x86_64" },
  cpu: {
    brand: known("AMD Ryzen 7 5800H", "cpuid"),
    logicalCores: known(16),
    physicalCores: known(8),
    features: ["avx2"],
  },
  memory: { totalBytes: known(16 * GiB), availableBytes: known(6.5 * GiB) },
  gpus: [
    {
      name: "NVIDIA GeForce RTX 3050 Laptop GPU",
      vendor: "nvidia",
      dedicatedMemoryBytes: known(4 * GiB, "DXGI"),
      integrated: false,
      backends: ["vulkan"],
    },
    {
      name: "AMD Radeon Graphics",
      vendor: "amd",
      dedicatedMemoryBytes: unknown("Shared with system memory"),
      integrated: true,
      backends: ["vulkan"],
    },
  ],
  disk: { modelRoot: "D:\\SayAI\\models", freeBytes: known(120 * GiB) },
  runtimeCapabilities: ["cpu", "vulkan"],
  confidence: "high",
};

/** A machine where detection mostly failed. */
const UNKNOWN: HardwareProfile = {
  ...LAPTOP,
  cpu: {
    brand: unknown("CPU name not reported"),
    logicalCores: known(4),
    physicalCores: unknown("Not reported"),
    features: [],
  },
  memory: { totalBytes: unknown("Query failed"), availableBytes: unknown("Query failed") },
  gpus: [],
  disk: {
    modelRoot: "C:\\Users\\me\\AppData\\Local\\SayAI\\models",
    freeBytes: unknown("Drive not ready"),
  },
  confidence: "low",
};

function renderPage() {
  const router = createMemoryRouter(
    [
      { path: "/onboarding/hardware", element: <HardwarePage /> },
      { path: "*", element: <p>elsewhere</p> },
    ],
    { initialEntries: ["/onboarding/hardware"] },
  );
  render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
  return router;
}

const card = (name: string) => screen.getByRole("region", { name });

beforeEach(() => {
  vi.clearAllMocks();
  cmd.getHardwareProfile.mockResolvedValue(LAPTOP);
  cmd.rescanHardware.mockResolvedValue(LAPTOP);
});

describe("hardwareView", () => {
  it("formats sizes the way Windows does", () => {
    expect(formatWindowsSize(16 * GiB)).toBe("16 GB");
    expect(formatWindowsSize(6.5 * GiB)).toBe("6.5 GB");
    expect(formatWindowsSize(512 * 1024 ** 2)).toBe("512 MB");
    expect(formatWindowsSize(-1)).toBe("—");
  });

  it("CPU is always listed first among backends", () => {
    expect(backendsLabel([])).toBe("CPU");
    expect(backendsLabel(["vulkan", "cuda"])).toBe("CPU, Vulkan, CUDA");
  });

  it("unknown facts have no value, never 0", () => {
    const cards = hardwareCards(UNKNOWN);
    const values = cards.flatMap((c) => c.rows.map((r) => r.value));
    expect(values).not.toContain("0");
    expect(values).not.toContain("0 GB");
    const mem = cards.find((c) => c.id === "memory");
    expect(mem?.rows.map((r) => r.value)).toEqual([null, null]);
  });

  it("falls back to threads when physical cores are unknown", () => {
    const cpu = hardwareCards(UNKNOWN).find((c) => c.id === "cpu");
    expect(cpu?.rows[1]).toEqual({ label: "Threads", value: "4", note: "WMI" });
  });
});

describe("HardwarePage (S3)", () => {
  it("shows the four cards for a known profile", async () => {
    renderPage();
    expect(await screen.findByRole("region", { name: "Processor" })).toHaveTextContent(
      "AMD Ryzen 7 5800H",
    );
    expect(card("Processor")).toHaveTextContent("8");
    expect(card("Memory")).toHaveTextContent("16 GB");
    expect(card("Memory")).toHaveTextContent("6.5 GB");
    const gfx = card("Graphics");
    expect(gfx).toHaveTextContent("NVIDIA GeForce RTX 3050 Laptop GPU");
    expect(gfx).toHaveTextContent("4 GB");
    expect(gfx).toHaveTextContent("AMD Radeon Graphics");
    expect(card("Storage")).toHaveTextContent("D:\\SayAI\\models");
    expect(card("Storage")).toHaveTextContent("120 GB");
  });

  it("shows Couldn't detect for unknowns, with the reason in a tooltip", async () => {
    cmd.getHardwareProfile.mockResolvedValue(UNKNOWN);
    renderPage();
    const memory = await screen.findByRole("region", { name: "Memory" });
    expect(within(memory).getAllByText("Couldn't detect")).toHaveLength(2);
    expect(card("Graphics")).toHaveTextContent("Couldn't detect");
    expect(card("Storage")).toHaveTextContent("Couldn't detect");
    await userEvent.hover(
      within(card("Storage")).getByRole("button", { name: "Why Free space is unknown" }),
    );
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Drive not ready");
  });

  it("source tooltip says how we know", async () => {
    renderPage();
    const cpu = await screen.findByRole("region", { name: "Processor" });
    await userEvent.hover(within(cpu).getByRole("button", { name: "How we know Model" }));
    expect(await screen.findByRole("tooltip")).toHaveTextContent("How we know: cpuid");
  });

  it("GPU rows list the usable backends", async () => {
    renderPage();
    const gfx = await screen.findByRole("region", { name: "Graphics" });
    await userEvent.hover(within(gfx).getByRole("button", { name: "How we know Dedicated" }));
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Backends: CPU, Vulkan");
  });

  it("Scan again replaces the profile", async () => {
    cmd.rescanHardware.mockResolvedValue({
      ...LAPTOP,
      memory: { ...LAPTOP.memory, availableBytes: known(9 * GiB) },
    });
    renderPage();
    await screen.findByRole("region", { name: "Memory" });
    await userEvent.click(screen.getByRole("button", { name: "Scan again" }));
    await waitFor(() => expect(card("Memory")).toHaveTextContent("9 GB"));
    expect(cmd.rescanHardware).toHaveBeenCalledTimes(1);
  });

  it("shows a rescan error", async () => {
    cmd.rescanHardware.mockRejectedValue(new Error("Scan timed out"));
    renderPage();
    await screen.findByRole("region", { name: "Memory" });
    await userEvent.click(screen.getByRole("button", { name: "Scan again" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Scan timed out");
  });

  it("loading, then error state with retry and continue still possible", async () => {
    cmd.getHardwareProfile.mockRejectedValueOnce(new Error("WMI unavailable"));
    const router = renderPage();
    expect(document.querySelector('[aria-busy="true"]')).not.toBeNull();
    expect(await screen.findByText("Couldn't scan this computer")).toBeInTheDocument();
    expect(screen.getByText(/WMI unavailable/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("region", { name: "Processor" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(router.state.location.pathname).toBe("/onboarding/model");
  });
});
