import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { SETTINGS_QUERY_KEY } from "@/app/queryKeys";
import { useAppStore } from "@/app/store";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";
import type { CatalogueEntry } from "@/lib/ipc/generated/CatalogueEntry";
import type { InstalledModel } from "@/lib/ipc/generated/InstalledModel";
import { HinglishHint } from "./HinglishHint";
import { HinglishOffer } from "./HinglishOffer";

const cmd = vi.hoisted(() => ({
  getSettings: vi.fn<() => Promise<AppSettings>>(),
  getModelCatalogue: vi.fn<() => Promise<CatalogueEntry[]>>(),
  listInstalledModels: vi.fn<() => Promise<InstalledModel[]>>(),
  downloadModel: vi.fn<(id: string) => Promise<string>>(),
  cancelModelDownload: vi.fn<(job?: string) => Promise<void>>(),
  activateModel: vi.fn<(id: string) => Promise<void>>(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);
const events = vi.hoisted(() => ({ handlers: new Map<string, (p: unknown) => void>() }));
vi.mock("@/lib/ipc/events", () => ({
  onEvent: (name: string, handler: (p: unknown) => void) => {
    events.handlers.set(name, handler);
    return Promise.resolve(() => undefined);
  },
}));

const MiB = 1024 ** 2;
const entry = (id: string, mb: number, languages: string[]): CatalogueEntry => ({
  id,
  displayName: id,
  tier: "balanced",
  sizeBytes: mb * MiB,
  languages,
  license: "MIT",
  sourceName: "src",
  sourceUrl: "https://example.com",
  downloadHost: "huggingface.co",
  hasChecksum: true,
  cpuOnly: false,
  notes: [],
});
const CATALOGUE = [
  entry("whisper-small", 466, ["en", "hi"]),
  entry("some-hinglish-model", 148, ["hinglish"]),
];
const installed = (artifactId: string): InstalledModel => ({
  artifactId,
  filePath: `D:\\${artifactId}.bin`,
  sizeBytes: 1,
  sha256: "x",
  installedAt: "2026-01-01T00:00:00Z",
  status: "installed",
  isActive: false,
  isCustom: false,
});
const settings = (language: string, provider = "whisper-local") =>
  ({
    language,
    activeSpeechProviderId: provider,
    text: { vocabulary: [] },
  }) as unknown as AppSettings;

const settle = () => new Promise((r) => setTimeout(r, 30));

function mount(initial: AppSettings, ui: ReactNode = <HinglishOffer />) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  client.setQueryData(SETTINGS_QUERY_KEY, initial);
  cmd.getSettings.mockResolvedValue(initial);
  render(<QueryClientProvider client={client}>{ui}</QueryClientProvider>);
  // What SettingsSync does when the tray or the settings page changes the language.
  const switchTo = (s: AppSettings) => act(() => client.setQueryData(SETTINGS_QUERY_KEY, s));
  return { switchTo };
}

beforeEach(() => {
  vi.clearAllMocks();
  useAppStore.setState({ hinglishOfferOpen: false });
  cmd.getModelCatalogue.mockResolvedValue(CATALOGUE);
  cmd.listInstalledModels.mockResolvedValue([installed("whisper-small")]);
  cmd.downloadModel.mockResolvedValue("job-1");
});

describe("HinglishOffer", () => {
  it("offers the Hinglish model with its catalogue size after switching to Hinglish", async () => {
    const { switchTo } = mount(settings("en"));
    await waitFor(() => expect(cmd.listInstalledModels).toHaveBeenCalled());
    expect(screen.queryByRole("dialog")).toBeNull();
    switchTo(settings("hinglish"));
    expect(
      await screen.findByRole("dialog", { name: "Download the Hinglish model?" }),
    ).toBeTruthy();
    expect(screen.getByText(/Swift model \(148 MB\)/)).toBeTruthy();
  });

  it("does not offer when the Hinglish model is installed", async () => {
    cmd.listInstalledModels.mockResolvedValue([installed("some-hinglish-model")]);
    const { switchTo } = mount(settings("en"));
    await waitFor(() => expect(cmd.listInstalledModels).toHaveBeenCalled());
    switchTo(settings("hinglish"));
    await settle();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("Download starts the download of the catalogue entry's id", async () => {
    const { switchTo } = mount(settings("en"));
    await waitFor(() => expect(cmd.listInstalledModels).toHaveBeenCalled());
    switchTo(settings("hinglish"));
    await userEvent.click(await screen.findByRole("button", { name: "Download" }));
    expect(cmd.downloadModel).toHaveBeenCalledWith("some-hinglish-model");
  });

  it("a finished download becomes the model in use", async () => {
    cmd.activateModel.mockResolvedValue(undefined);
    const { switchTo } = mount(settings("en"));
    await waitFor(() => expect(cmd.listInstalledModels).toHaveBeenCalled());
    switchTo(settings("hinglish"));
    await userEvent.click(await screen.findByRole("button", { name: "Download" }));
    await waitFor(() => expect(cmd.downloadModel).toHaveBeenCalled());
    await screen.findByRole("progressbar");
    const done = {
      jobId: "job-1",
      artifactId: "some-hinglish-model",
      state: "ready",
      bytesDownloaded: 1,
      totalBytes: 1,
    };
    act(() => events.handlers.get("model_download_state")?.(done));
    await waitFor(() => expect(cmd.activateModel).toHaveBeenCalledWith("some-hinglish-model"));
    expect(cmd.activateModel).toHaveBeenCalledTimes(1);
  });

  it("Not now closes it, and switching away and back asks again", async () => {
    const { switchTo } = mount(settings("en"));
    await waitFor(() => expect(cmd.listInstalledModels).toHaveBeenCalled());
    switchTo(settings("hinglish"));
    await userEvent.click(await screen.findByRole("button", { name: "Not now" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    switchTo(settings("en"));
    await settle();
    switchTo(settings("hinglish"));
    expect(await screen.findByRole("dialog")).toBeTruthy();
  });

  it("does not offer while an online speech provider is active", async () => {
    const { switchTo } = mount(settings("en", "groq-1"));
    await waitFor(() => expect(cmd.listInstalledModels).toHaveBeenCalled());
    switchTo(settings("hinglish", "groq-1"));
    await settle();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("does not pop up when the app starts already on Hinglish", async () => {
    mount(settings("hinglish"));
    await waitFor(() => expect(cmd.listInstalledModels).toHaveBeenCalled());
    await settle();
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

describe("HinglishHint", () => {
  it("shows under the language row when Hinglish is set and the model is missing", async () => {
    mount(settings("hinglish"), <HinglishHint />);
    expect(await screen.findByText(/Hinglish works better with the Swift model/)).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Download" }));
    expect(useAppStore.getState().hinglishOfferOpen).toBe(true);
  });

  it("is hidden for other languages", async () => {
    mount(settings("en"), <HinglishHint />);
    await waitFor(() => expect(cmd.listInstalledModels).toHaveBeenCalled());
    await settle();
    expect(screen.queryByText(/works better with the Swift model/)).toBeNull();
  });

  it("is hidden when the model is installed", async () => {
    cmd.listInstalledModels.mockResolvedValue([installed("some-hinglish-model")]);
    mount(settings("hinglish"), <HinglishHint />);
    await waitFor(() => expect(cmd.listInstalledModels).toHaveBeenCalled());
    await settle();
    expect(screen.queryByText(/works better with the Swift model/)).toBeNull();
  });
});
