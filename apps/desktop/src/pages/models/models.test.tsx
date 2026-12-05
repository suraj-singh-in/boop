import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, RouterProvider } from "react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import type { CatalogueEntry } from "@/lib/ipc/generated/CatalogueEntry";
import type { InstalledBenchmark } from "@/lib/ipc/generated/InstalledBenchmark";
import type { InstalledModel } from "@/lib/ipc/generated/InstalledModel";
import type { ModelDownloadProgress } from "@/lib/ipc/generated/ModelDownloadProgress";
import type { ModelRootInfo } from "@/lib/ipc/generated/ModelRootInfo";
import type { Recommendation } from "@/lib/ipc/generated/Recommendation";
import { ModelsPage } from "./ModelsPage";
import { availableModels, describeSpeed, modelName, rtfLabel, statusLabel } from "./modelsView";
import { useToasts } from "@/components/toast/toastStore";

const cmd = vi.hoisted(() => ({
  getModelRecommendations: vi.fn<() => Promise<Recommendation>>(),
  getModelCatalogue: vi.fn<() => Promise<CatalogueEntry[]>>(),
  listInstalledModels: vi.fn<() => Promise<InstalledModel[]>>(),
  getModelRoot: vi.fn<() => Promise<ModelRootInfo>>(),
  setModelRoot: vi.fn<(p: string) => Promise<ModelRootInfo>>(),
  activateModel: vi.fn<(id: string) => Promise<void>>(),
  deleteModel: vi.fn<(id: string) => Promise<void>>(),
  openModelFolder: vi.fn<() => Promise<void>>(),
  downloadModel: vi.fn<(id: string) => Promise<string>>(),
  cancelModelDownload: vi.fn<(job?: string) => Promise<void>>(),
  runBenchmark: vi.fn<(id: string) => Promise<InstalledBenchmark>>(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: () => Promise.resolve("E:\\models") }));

const handlers = new Map<string, (p: ModelDownloadProgress) => void>();
vi.mock("@/lib/ipc/events", () => ({
  onEvent: (name: string, h: (p: ModelDownloadProgress) => void) => {
    handlers.set(name, h);
    return Promise.resolve(() => handlers.delete(name));
  },
}));

const MiB = 1024 ** 2;
const GiB = 1024 ** 3;

const entry = (
  id: string,
  name: string,
  sizeMb: number,
  languages = ["en"],
  tier: CatalogueEntry["tier"] = "balanced",
): CatalogueEntry => ({
  id,
  displayName: name,
  tier,
  sizeBytes: sizeMb * MiB,
  languages,
  license: "MIT",
  sourceName: "whisper.cpp",
  sourceUrl: "https://huggingface.co/ggerganov/whisper.cpp",
  downloadHost: "huggingface.co",
  hasChecksum: true,
  cpuOnly: false,
  notes: [],
});

const CATALOGUE = [
  entry("base-en", "Whisper Base (EN)", 142, ["en"], "fast"),
  entry("small-en", "Whisper Small (EN)", 466),
  entry("small", "Whisper Small", 466, ["en", "de"]),
  entry("turbo", "Whisper Large v3 Turbo", 547, ["en", "de"], "quality"),
];

const PARAKEET: CatalogueEntry = {
  ...entry("parakeet", "Parakeet TDT 0.6B v3", 640, ["en", "de", "fr"], "balanced"),
  license: "CC-BY-4.0",
  cpuOnly: true,
};

const installedModel = (id: string, extra: Partial<InstalledModel> = {}): InstalledModel => ({
  artifactId: id,
  filePath: `D:\\SayAI\\models\\${id}.bin`,
  sizeBytes: 142 * MiB,
  sha256: "x",
  installedAt: "2026-12-03T00:00:00Z",
  status: "installed",
  isActive: false,
  isCustom: false,
  ...extra,
});

const INSTALLED = [
  installedModel("base-en", {
    isActive: true,
    benchmark: { rtf: 0.081, backend: "vulkan", loadMs: 900, measuredAt: "" },
  }),
  installedModel("small", { sizeBytes: 466 * MiB }),
];

const REC = {
  policyVersion: 1,
  confidence: "high",
  recommended: {
    artifactId: "small-en",
    displayName: "Whisper Small (EN)",
    tier: "balanced",
    estimatedResourceClass: "moderate",
    sizeBytes: 466 * MiB,
    requiredDiskBytes: 500 * MiB,
    backend: "vulkan",
    confidence: "high",
    score: 1,
    latencyFit: 1,
    reasons: ["Fits in your 4 GB graphics memory"],
    warnings: [],
  },
  suggestOnline: false,
  hardwareWarnings: [],
  infeasible: [],
} satisfies Recommendation;

function renderPage() {
  const router = createMemoryRouter([{ path: "/models", element: <ModelsPage /> }], {
    initialEntries: ["/models"],
  });
  render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
}

const region = (name: string) => screen.getByRole("region", { name });

beforeEach(() => {
  vi.clearAllMocks();
  handlers.clear();
  cmd.getModelRecommendations.mockResolvedValue(REC);
  cmd.getModelCatalogue.mockResolvedValue(CATALOGUE);
  cmd.listInstalledModels.mockResolvedValue(INSTALLED);
  cmd.getModelRoot.mockResolvedValue({
    current: "D:\\SayAI\\models",
    suggested: "D:\\SayAI\\models",
    freeBytes: 100 * GiB,
  });
  cmd.setModelRoot.mockImplementation((p) =>
    Promise.resolve({ current: p, suggested: "", freeBytes: 50 * GiB }),
  );
  cmd.activateModel.mockResolvedValue();
  cmd.deleteModel.mockResolvedValue();
  cmd.openModelFolder.mockResolvedValue();
  cmd.downloadModel.mockResolvedValue("job-1");
  cmd.cancelModelDownload.mockResolvedValue();
  cmd.runBenchmark.mockResolvedValue({
    rtf: 0.12,
    backend: "vulkan",
    loadMs: 2000,
    measuredAt: "2026-12-04T13:00:00Z",
  });
  useToasts.getState().clear();
});

describe("modelsView", () => {
  it("available = not installed, filtered, smallest first", () => {
    const ids = (l: CatalogueEntry[]) => l.map((e) => e.id);
    expect(ids(availableModels(CATALOGUE, INSTALLED, "all", "all"))).toEqual(["small-en", "turbo"]);
    expect(ids(availableModels(CATALOGUE, INSTALLED, "multilingual", "all"))).toEqual(["turbo"]);
    expect(ids(availableModels(CATALOGUE, INSTALLED, "english", "quality"))).toEqual([]);
    // A missing file can be downloaded again.
    const missing = [installedModel("small-en", { status: "missing" })];
    expect(ids(availableModels(CATALOGUE, missing, "english", "balanced"))).toEqual(["small-en"]);
  });

  it("describes speed like MODEL_STRATEGY §5", () => {
    expect(describeSpeed(0.15, "vulkan")).toBe(
      "About 0.15× real time on Vulkan — a 10-second dictation takes about 1.5 s.",
    );
    expect(describeSpeed(1.4, "cpu")).toMatch(
      /^About 1.4× real time on the processor — .* about 14 s. That is slower than real time/,
    );
    expect(describeSpeed(Number.NaN, "cpu")).toBe("Speed unknown.");
  });

  it("labels", () => {
    expect(rtfLabel(0.081)).toBe("12× faster than real time");
    expect(rtfLabel(0.5)).toBe("2× faster than real time");
    expect(rtfLabel(1.4)).toBe("1.4× slower than real time");
    expect(rtfLabel(undefined)).toBe("Not measured");
    expect(statusLabel(INSTALLED[0] as InstalledModel)).toBe("In use");
    expect(statusLabel(installedModel("x", { status: "missing" }))).toBe("File missing");
    expect(modelName("gone", CATALOGUE)).toBe("gone");
  });
});

describe("ModelsPage (S11)", () => {
  it("shows recommendation, installed table with speed, and available models", async () => {
    renderPage();
    expect(await screen.findByText("Fits in your 4 GB graphics memory")).toBeInTheDocument();
    const installed = region("Installed");
    expect(await within(installed).findByText("Whisper Base (EN)")).toBeInTheDocument();
    expect(within(installed).getByText("12× faster than real time")).toBeInTheDocument();
    expect(within(installed).getByText("Vulkan")).toBeInTheDocument();
    expect(within(installed).getByText("In use")).toBeInTheDocument();
    expect(within(installed).getByRole("radio", { name: "Use Whisper Base (EN)" })).toBeChecked();
    const available = region("Available");
    expect(within(available).getByText("Whisper Large v3 Turbo")).toBeInTheDocument();
    expect(within(available).queryByText("Whisper Base (EN)")).not.toBeInTheDocument();
  });

  it("switching the active model", async () => {
    renderPage();
    await userEvent.click(await screen.findByRole("radio", { name: "Use Whisper Small" }));
    await waitFor(() => expect(cmd.activateModel).toHaveBeenCalledWith("small"));
  });

  it("shows a custom model as unverified and lets you use, test and delete it", async () => {
    cmd.listInstalledModels.mockResolvedValue([
      ...INSTALLED,
      installedModel("custom:ggml-medium-q5_0.bin", { isCustom: true, sizeBytes: 515 * MiB }),
    ]);
    renderPage();
    const installed = region("Installed");
    const row = (await within(installed).findByText("Custom: medium-q5_0")).closest("tr");
    expect(row).not.toBeNull();
    expect(within(row as HTMLElement).getByText("Unverified")).toBeInTheDocument();
    await userEvent.click(
      within(installed).getByRole("radio", { name: "Use Custom: medium-q5_0" }),
    );
    await waitFor(() =>
      expect(cmd.activateModel).toHaveBeenCalledWith("custom:ggml-medium-q5_0.bin"),
    );
    await userEvent.click(
      within(installed).getByRole("button", { name: "Test speed of Custom: medium-q5_0" }),
    );
    await waitFor(() =>
      expect(cmd.runBenchmark).toHaveBeenCalledWith("custom:ggml-medium-q5_0.bin"),
    );
    await userEvent.click(
      within(installed).getByRole("button", { name: "Delete Custom: medium-q5_0" }),
    );
    const dialog = screen.getByRole("dialog", { name: "Delete Custom: medium-q5_0?" });
    await userEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    await waitFor(() =>
      expect(cmd.deleteModel).toHaveBeenCalledWith("custom:ggml-medium-q5_0.bin"),
    );
  });

  it("the model in use cannot be deleted; another one can, after confirming", async () => {
    renderPage();
    const installed = region("Installed");
    const deletes = await within(installed).findAllByRole("button", { name: /^Delete / });
    expect(deletes[0]).toBeDisabled();
    await userEvent.click(deletes[1] as HTMLElement);
    const dialog = screen.getByRole("dialog", { name: "Delete Whisper Small?" });
    expect(dialog).toHaveTextContent("Frees 466 MB");
    await userEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(cmd.deleteModel).toHaveBeenCalledWith("small"));
  });

  it("filters the catalogue", async () => {
    renderPage();
    const available = region("Available");
    await within(available).findByText("Whisper Large v3 Turbo");
    await userEvent.selectOptions(
      within(available).getByRole("combobox", { name: "Type" }),
      "quality",
    );
    expect(within(available).queryByText("Whisper Small (EN)")).not.toBeInTheDocument();
    await userEvent.selectOptions(
      within(available).getByRole("combobox", { name: "Language" }),
      "english",
    );
    expect(
      within(available).getByText("Every model that matches is already installed."),
    ).toBeInTheDocument();
  });

  it("downloads from the catalogue with D3 and shows progress, then refreshes Installed", async () => {
    renderPage();
    await userEvent.click(
      await screen.findByRole("button", { name: "Download Whisper Large v3 Turbo" }),
    );
    const dialog = screen.getByRole("dialog", { name: "Download Whisper Large v3 Turbo?" });
    expect(dialog).toHaveTextContent("huggingface.co");
    await userEvent.click(within(dialog).getByRole("button", { name: "Download" }));
    expect(cmd.downloadModel).toHaveBeenCalledWith("turbo");
    act(() =>
      handlers.get("model_download_progress")?.({
        jobId: "job-1",
        artifactId: "turbo",
        state: "downloading",
        bytesDownloaded: 100,
        totalBytes: 400,
        bytesPerSecond: 20_000_000,
        etaSeconds: 30,
      }),
    );
    const downloads = region("Downloads");
    expect(within(downloads).getByRole("progressbar")).toHaveAttribute("aria-valuenow", "25");
    expect(within(downloads).getByText(/25% · 20\.0 MB\/s · 30 s left/)).toBeInTheDocument();
    // Only one download at a time.
    expect(screen.getByRole("button", { name: "Download Whisper Small (EN)" })).toBeDisabled();
    act(() =>
      handlers.get("model_download_state")?.({
        jobId: "job-1",
        artifactId: "turbo",
        state: "ready",
        bytesDownloaded: 400,
        totalBytes: 400,
      }),
    );
    expect(await within(region("Downloads")).findByText(/is installed/)).toBeInTheDocument();
    await waitFor(() => expect(cmd.listInstalledModels).toHaveBeenCalledTimes(2));
  });

  it("downloads the recommendation from its card", async () => {
    renderPage();
    await userEvent.click(await screen.findByRole("button", { name: "Download 466 MB" }));
    await userEvent.click(
      within(screen.getByRole("dialog")).getByRole("button", { name: "Download" }),
    );
    expect(cmd.downloadModel).toHaveBeenCalledWith("small-en");
  });

  it("changes the folder with an explanation and opens it in Explorer", async () => {
    renderPage();
    const folder = region("Model folder");
    expect(
      within(folder).getByText(/Models you already have stay where they are/),
    ).toBeInTheDocument();
    await userEvent.click(
      await within(folder).findByRole("button", { name: "Change Download folder" }),
    );
    await waitFor(() => expect(cmd.setModelRoot).toHaveBeenCalledWith("E:\\models"));
    expect(await within(folder).findByText("50 GB free")).toBeInTheDocument();
    await userEvent.click(within(folder).getByRole("button", { name: "Open in Explorer" }));
    expect(cmd.openModelFolder).toHaveBeenCalled();
  });

  it("Benchmark measures a model, reports its speed and refreshes the table", async () => {
    renderPage();
    await userEvent.click(
      await screen.findByRole("button", { name: "Test speed of Whisper Small" }),
    );
    expect(cmd.runBenchmark).toHaveBeenCalledWith("small");
    await waitFor(() =>
      expect(useToasts.getState().toasts.map((t) => t.message)).toContain(
        "Whisper Small: About 0.12× real time on Vulkan — a 10-second dictation takes about 1.2 s.",
      ),
    );
    await waitFor(() => expect(cmd.listInstalledModels).toHaveBeenCalledTimes(2));
    expect(cmd.getModelRecommendations).toHaveBeenCalledTimes(2);
  });

  it("Benchmark failure is reported", async () => {
    cmd.runBenchmark.mockRejectedValue(
      new Error("Finish the current dictation before testing speed."),
    );
    renderPage();
    await userEvent.click(
      await screen.findByRole("button", { name: "Test speed of Whisper Base (EN)" }),
    );
    await waitFor(() =>
      expect(useToasts.getState().toasts.map((t) => t.message)).toContain(
        "Speed test failed: Finish the current dictation before testing speed.",
      ),
    );
  });

  it("offers the CPU-only Parakeet model as running on the CPU, with its licence", async () => {
    cmd.getModelCatalogue.mockResolvedValue([...CATALOGUE, PARAKEET]);
    renderPage();
    const available = region("Available");
    expect(await within(available).findByText("Runs on: CPU")).toBeInTheDocument();
    await userEvent.click(
      within(available).getByRole("button", { name: "Download Parakeet TDT 0.6B v3" }),
    );
    expect(await screen.findByText("CPU only (no graphics card needed)")).toBeInTheDocument();
    expect(screen.getByText("CC-BY-4.0")).toBeInTheDocument();
  });

  it("an installed Parakeet model says it runs on the processor before any speed test", async () => {
    cmd.getModelCatalogue.mockResolvedValue([...CATALOGUE, PARAKEET]);
    cmd.listInstalledModels.mockResolvedValue([
      installedModel("parakeet", { sizeBytes: 640 * MiB }),
    ]);
    renderPage();
    const row = (await within(region("Installed")).findByText("Parakeet TDT 0.6B v3")).closest(
      "tr",
    );
    expect(row).not.toBeNull();
    expect(within(row as HTMLElement).getByText("Processor")).toBeInTheDocument();
  });

  it("error loading models with retry", async () => {
    cmd.listInstalledModels.mockRejectedValueOnce(new Error("Database is busy"));
    renderPage();
    expect(await screen.findByText("Couldn't load models")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await within(region("Installed")).findByText("Whisper Base (EN)")).toBeInTheDocument();
  });
});
