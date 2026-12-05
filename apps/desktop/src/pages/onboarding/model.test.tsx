import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, RouterProvider } from "react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import type { CatalogueEntry } from "@/lib/ipc/generated/CatalogueEntry";
import type { HardwareProfile } from "@/lib/ipc/generated/HardwareProfile";
import type { InstalledModel } from "@/lib/ipc/generated/InstalledModel";
import type { ModelDownloadProgress } from "@/lib/ipc/generated/ModelDownloadProgress";
import type { ModelRecommendation } from "@/lib/ipc/generated/ModelRecommendation";
import type { ModelRootInfo } from "@/lib/ipc/generated/ModelRootInfo";
import type { Recommendation } from "@/lib/ipc/generated/Recommendation";
import { backendSentence, languageTag, modelChoices, spaceError } from "./modelChoice";
import { ModelPage } from "./ModelPage";

const cmd = vi.hoisted(() => ({
  getModelRecommendations: vi.fn<() => Promise<Recommendation>>(),
  getModelCatalogue: vi.fn<() => Promise<CatalogueEntry[]>>(),
  getModelRoot: vi.fn<() => Promise<ModelRootInfo>>(),
  setModelRoot: vi.fn<(p: string) => Promise<ModelRootInfo>>(),
  listInstalledModels: vi.fn<() => Promise<InstalledModel[]>>(),
  getHardwareProfile: vi.fn<() => Promise<HardwareProfile>>(),
  downloadModel: vi.fn<(id: string) => Promise<string>>(),
  cancelModelDownload: vi.fn<(job?: string) => Promise<void>>(),
  activateModel: vi.fn<(id: string) => Promise<void>>(),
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

const GiB = 1024 ** 3;
const MiB = 1024 ** 2;

const rec = (id: string, name: string, extra: Partial<ModelRecommendation> = {}) =>
  ({
    artifactId: id,
    displayName: name,
    tier: "balanced",
    estimatedResourceClass: "moderate",
    sizeBytes: 466 * MiB,
    requiredDiskBytes: 500 * MiB,
    backend: "vulkan",
    confidence: "high",
    score: 0.8,
    latencyFit: 1,
    reasons: [],
    warnings: [],
    ...extra,
  }) satisfies ModelRecommendation;

const entry = (id: string, languages = ["en"]): CatalogueEntry => ({
  id,
  displayName: id,
  tier: "balanced",
  sizeBytes: 466 * MiB,
  languages,
  license: "MIT",
  sourceName: "whisper.cpp (ggerganov)",
  sourceUrl: "https://huggingface.co/ggerganov/whisper.cpp",
  downloadHost: "huggingface.co",
  hasChecksum: true,
  cpuOnly: false,
  notes: [],
});

const SMALL = rec("whisper-small-en", "Whisper Small (EN)", {
  reasons: ["Fits in your 4 GB graphics memory", "Fast enough for live dictation"],
  warnings: ["Close other GPU-heavy apps for best speed"],
});
const BASE = rec("whisper-base-en", "Whisper Base (EN)", { tier: "fast", sizeBytes: 142 * MiB });
const TURBO = rec("whisper-large-v3-turbo-q5", "Whisper Large v3 Turbo", { tier: "quality" });
const MULTI = rec("whisper-small", "Whisper Small", {});

const RECOMMENDATION: Recommendation = {
  policyVersion: 1,
  confidence: "high",
  recommended: SMALL,
  faster: BASE,
  moreAccurate: TURBO,
  smaller: BASE,
  languageVariant: MULTI,
  suggestOnline: false,
  hardwareWarnings: [],
  infeasible: [],
};

const CATALOGUE = [
  entry("whisper-small-en"),
  entry("whisper-base-en"),
  entry("whisper-large-v3-turbo-q5", ["en", "de", "fr"]),
  { ...entry("whisper-small", ["en", "de"]), hasChecksum: false },
];

const HW = {
  gpus: [
    { name: "AMD Radeon Graphics", integrated: true, backends: ["vulkan"] },
    { name: "NVIDIA GeForce RTX 3050 Laptop GPU", integrated: false, backends: ["vulkan"] },
  ],
} as unknown as HardwareProfile;

const ROOT: ModelRootInfo = {
  current: "D:\\SayAI\\models",
  suggested: "D:\\SayAI\\models",
  freeBytes: 100 * GiB,
};

function emit(
  name: "model_download_progress" | "model_download_state",
  p: Partial<ModelDownloadProgress>,
) {
  act(() =>
    handlers.get(name)?.({
      jobId: "job-1",
      artifactId: "whisper-small-en",
      state: "downloading",
      bytesDownloaded: 0,
      totalBytes: 466 * MiB,
      ...p,
    }),
  );
}

function renderPage() {
  const router = createMemoryRouter(
    [
      { path: "/onboarding/model", element: <ModelPage /> },
      { path: "*", element: <p>elsewhere</p> },
    ],
    { initialEntries: ["/onboarding/model"] },
  );
  render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
  return router;
}

beforeEach(() => {
  vi.clearAllMocks();
  handlers.clear();
  cmd.getModelRecommendations.mockResolvedValue(RECOMMENDATION);
  cmd.getModelCatalogue.mockResolvedValue(CATALOGUE);
  cmd.getModelRoot.mockResolvedValue(ROOT);
  cmd.setModelRoot.mockImplementation((p) => Promise.resolve({ ...ROOT, current: p }));
  cmd.listInstalledModels.mockResolvedValue([]);
  cmd.getHardwareProfile.mockResolvedValue(HW);
  cmd.downloadModel.mockResolvedValue("job-1");
  cmd.cancelModelDownload.mockResolvedValue();
  cmd.activateModel.mockResolvedValue();
});

describe("modelChoice helpers", () => {
  it("lists recommended first and skips repeated models", () => {
    const choices = modelChoices(RECOMMENDATION, CATALOGUE);
    expect(choices.map((c) => c.label)).toEqual([
      "Recommended",
      "Faster",
      "More accurate",
      "Multilingual",
    ]);
  });

  it("labels an English-only language variant", () => {
    const choices = modelChoices(
      { ...RECOMMENDATION, recommended: MULTI, languageVariant: SMALL },
      CATALOGUE,
    );
    expect(choices.at(-1)?.label).toBe("English-only");
  });

  it("language tag and backend sentence", () => {
    expect(languageTag(entry("x"))).toBe("English");
    expect(languageTag(entry("x", ["en", "de"]))).toBe("Multilingual");
    expect(backendSentence(SMALL, HW)).toBe(
      "Runs on your NVIDIA GeForce RTX 3050 Laptop GPU with Vulkan",
    );
    expect(backendSentence({ ...SMALL, backend: "cpu" }, HW)).toBe("Runs on your processor");
    expect(backendSentence(SMALL, undefined)).toBe("Runs on your graphics card with Vulkan");
  });

  it("space error only when known free space is too small", () => {
    expect(spaceError(500 * MiB, undefined)).toBeNull();
    expect(spaceError(500 * MiB, GiB)).toBeNull();
    expect(spaceError(2 * GiB, GiB)).toMatch(/needs 2 GB.*has 1 GB free/);
  });
});

describe("ModelPage (S4)", () => {
  it("shows the recommendation with reasons, warnings, backend and alternatives", async () => {
    renderPage();
    const radio = await screen.findByRole("radio", { name: /Whisper Small \(EN\)/ });
    expect(radio).toBeChecked();
    expect(screen.getByText("Fits in your 4 GB graphics memory")).toBeInTheDocument();
    expect(screen.getByText("Close other GPU-heavy apps for best speed")).toBeInTheDocument();
    expect(
      await screen.findByText("Runs on your NVIDIA GeForce RTX 3050 Laptop GPU with Vulkan"),
    ).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: /Faster.*Whisper Base/ })).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: /More accurate/ })).toBeInTheDocument();
    expect(screen.getByText("Use an online provider instead")).toBeInTheDocument();
    expect(await screen.findByTestId("path-value")).toHaveTextContent("D:\\SayAI\\models");
    expect(screen.getByText("100 GB free")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Continue" })).toBeDisabled();
  });

  it("D3 confirm shows size, folder, source, license and checksum, then downloads", async () => {
    renderPage();
    await userEvent.click(await screen.findByRole("button", { name: "Download 466 MB" }));
    const dialog = screen.getByRole("dialog", { name: "Download Whisper Small (EN)?" });
    expect(dialog).toHaveTextContent("466 MB");
    expect(dialog).toHaveTextContent("D:\\SayAI\\models");
    expect(dialog).toHaveTextContent("huggingface.co");
    expect(dialog).toHaveTextContent("MIT");
    expect(dialog).toHaveTextContent("Verified after download (SHA-256)");
    await userEvent.click(within(dialog).getByRole("button", { name: "Download" }));
    expect(cmd.downloadModel).toHaveBeenCalledWith("whisper-small-en");
  });

  it("warns when an alternative has no checksum", async () => {
    renderPage();
    await userEvent.click(await screen.findByRole("radio", { name: /^Multilingual/ }));
    await userEvent.click(screen.getByRole("button", { name: "Download 466 MB" }));
    expect(screen.getByRole("dialog")).toHaveTextContent("No published checksum");
  });

  it("shows inline progress, then activates and enables Continue", async () => {
    const router = renderPage();
    await userEvent.click(await screen.findByRole("button", { name: "Download 466 MB" }));
    await userEvent.click(
      within(screen.getByRole("dialog")).getByRole("button", { name: "Download" }),
    );
    emit("model_download_progress", {
      bytesDownloaded: 233 * MiB,
      bytesPerSecond: 12_500_000,
      etaSeconds: 20,
    });
    expect(screen.getByRole("progressbar", { name: /Downloading/ })).toHaveAttribute(
      "aria-valuenow",
      "50",
    );
    expect(screen.getByText(/50% · 12\.5 MB\/s · 20 s left/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Back" })).toBeDisabled();
    emit("model_download_state", { state: "verifying", bytesDownloaded: 466 * MiB });
    expect(screen.getByText("Checking the file…")).toBeInTheDocument();
    emit("model_download_state", { state: "ready", bytesDownloaded: 466 * MiB });
    await waitFor(() => expect(cmd.activateModel).toHaveBeenCalledWith("whisper-small-en"));
    expect(await screen.findByText("Whisper Small (EN) is ready.")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(router.state.location.pathname).toBe("/onboarding/try");
  });

  it("cancel pauses with Resume, which downloads again", async () => {
    renderPage();
    await userEvent.click(await screen.findByRole("button", { name: "Download 466 MB" }));
    await userEvent.click(
      within(screen.getByRole("dialog")).getByRole("button", { name: "Download" }),
    );
    emit("model_download_progress", { bytesDownloaded: 10 * MiB });
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(cmd.cancelModelDownload).toHaveBeenCalledWith("job-1");
    emit("model_download_state", { state: "cancelled", bytesDownloaded: 10 * MiB });
    expect(screen.getByText(/Download paused/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Resume" }));
    expect(cmd.downloadModel).toHaveBeenCalledTimes(2);
  });

  it("network failure pauses; checksum failure shows an error and Download again", async () => {
    renderPage();
    await userEvent.click(await screen.findByRole("button", { name: "Download 466 MB" }));
    await userEvent.click(
      within(screen.getByRole("dialog")).getByRole("button", { name: "Download" }),
    );
    emit("model_download_state", {
      state: "failed",
      error: {
        code: "DOWNLOAD_INTERRUPTED",
        message: "Connection lost",
        retryable: true,
        details: {},
      },
    });
    expect(screen.getByText("Download paused — Connection lost")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Resume" }));
    emit("model_download_state", {
      state: "failed",
      error: {
        code: "MODEL_CHECKSUM_MISMATCH",
        message: "The file is damaged",
        retryable: false,
        details: {},
      },
    });
    expect(screen.getByRole("alert")).toHaveTextContent("The file is damaged");
    expect(screen.getByRole("button", { name: "Download 466 MB" })).toBeEnabled();
  });

  it("blocks download when the folder lacks space, and a new folder clears it", async () => {
    cmd.getModelRoot.mockResolvedValue({ ...ROOT, freeBytes: 100 * MiB });
    cmd.setModelRoot.mockResolvedValue({ ...ROOT, current: "E:\\models", freeBytes: 50 * GiB });
    renderPage();
    expect(await screen.findByText(/Not enough space/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Download 466 MB" })).toBeDisabled();
    await userEvent.click(screen.getByRole("button", { name: "Change Model folder" }));
    await waitFor(() => expect(cmd.setModelRoot).toHaveBeenCalledWith("E:\\models"));
    expect(await screen.findByText("50 GB free")).toBeInTheDocument();
    expect(screen.queryByText(/Not enough space/)).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Download 466 MB" })).toBeEnabled();
  });

  it("shows a folder error from the backend", async () => {
    cmd.setModelRoot.mockRejectedValue(new Error("That folder is not writable."));
    renderPage();
    await userEvent.click(await screen.findByRole("button", { name: "Change Model folder" }));
    expect(await screen.findByText("That folder is not writable.")).toBeInTheDocument();
  });

  it("an installed model can be used without downloading", async () => {
    cmd.listInstalledModels.mockResolvedValue([
      {
        artifactId: "whisper-small-en",
        filePath: "D:\\SayAI\\models\\ggml-small.en.bin",
        sizeBytes: 466 * MiB,
        sha256: "x",
        installedAt: "2026-12-03T00:00:00Z",
        status: "installed",
        isActive: false,
        isCustom: false,
      },
    ]);
    renderPage();
    await userEvent.click(await screen.findByRole("button", { name: "Use this model" }));
    await waitFor(() => expect(cmd.activateModel).toHaveBeenCalledWith("whisper-small-en"));
  });

  it("Continue is allowed when another model is already active", async () => {
    cmd.listInstalledModels.mockResolvedValue([
      {
        artifactId: "whisper-base-en",
        filePath: "D:\\x.bin",
        sizeBytes: 1,
        sha256: "x",
        installedAt: "2026-12-03T00:00:00Z",
        status: "installed",
        isActive: true,
        isCustom: false,
      },
    ]);
    renderPage();
    await waitFor(() => expect(screen.getByRole("button", { name: "Continue" })).toBeEnabled());
  });

  it("no local fit offers an online provider", async () => {
    cmd.getModelRecommendations.mockResolvedValue({
      ...RECOMMENDATION,
      recommended: undefined,
      faster: undefined,
      moreAccurate: undefined,
      smaller: undefined,
      languageVariant: undefined,
      suggestOnline: true,
      onlineMessage: "This PC has 4 GB of memory; an online provider will be faster.",
    });
    const router = renderPage();
    expect(await screen.findByText("No local model fits this computer")).toBeInTheDocument();
    expect(screen.getByText(/an online provider will be faster/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Set up an online provider" }));
    expect(router.state.location.pathname).toBe("/settings/speech");
  });

  it("load error with retry, and Skip for now goes on", async () => {
    cmd.getModelRecommendations.mockRejectedValueOnce(new Error("Hardware scan failed"));
    const router = renderPage();
    expect(await screen.findByText("Couldn't load model suggestions")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("radio", { name: /Whisper Small \(EN\)/ })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Skip for now" }));
    expect(router.state.location.pathname).toBe("/onboarding/try");
  });
});
