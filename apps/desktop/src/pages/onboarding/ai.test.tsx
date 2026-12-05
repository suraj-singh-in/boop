import { QueryClientProvider } from "@tanstack/react-query";
import { configure, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, RouterProvider } from "react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import type { AiModelSuggestion } from "@/lib/ipc/generated/AiModelSuggestion";
import type { AiProviderInfo } from "@/lib/ipc/generated/AiProviderInfo";
import type { OllamaStatus } from "@/lib/ipc/generated/OllamaStatus";
import { AiPage } from "./AiPage";

// The suite runs many jsdom workers at once; the default 1 s is too tight on a busy machine.
configure({ asyncUtilTimeout: 5000 });

const cmd = vi.hoisted(() => ({
  ollamaStatus: vi.fn<() => Promise<OllamaStatus>>(),
  installOllama: vi.fn<() => Promise<OllamaStatus>>(),
  pullOllamaModel: vi.fn<(name: string) => Promise<void>>(),
  suggestAiModel: vi.fn<() => Promise<AiModelSuggestion>>(),
  listAiProviders: vi.fn<() => Promise<AiProviderInfo[]>>(),
  saveAiProvider: vi.fn(),
  selectAiProvider: vi.fn<(id: string) => Promise<void>>(),
  listAiModels: vi.fn(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);
vi.mock("@/lib/ipc/events", () => ({ onEvent: () => Promise.resolve(() => undefined) }));

const SUGGESTION: AiModelSuggestion = {
  model: "gemma3:4b",
  sizeMb: 3300,
  reason: "Good quality for summaries.",
};

function renderPage() {
  const router = createMemoryRouter(
    [
      { path: "/onboarding/ai", element: <AiPage /> },
      { path: "/onboarding/try", element: <p>try screen</p> },
      { path: "/onboarding/model", element: <p>model screen</p> },
    ],
    { initialEntries: ["/onboarding/ai"] },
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
  cmd.suggestAiModel.mockResolvedValue(SUGGESTION);
  cmd.listAiProviders.mockResolvedValue([]);
  cmd.pullOllamaModel.mockResolvedValue();
  cmd.saveAiProvider.mockResolvedValue({});
  cmd.selectAiProvider.mockResolvedValue();
});

describe("onboarding AI step", () => {
  it("offers to install Ollama when it is missing", async () => {
    cmd.ollamaStatus.mockResolvedValue({ installed: false, running: false, models: [] });
    cmd.installOllama.mockResolvedValue({ installed: true, running: false, models: [] });
    renderPage();
    expect(screen.getByText("Step 5 of 6")).toBeInTheDocument();
    await userEvent.click(await screen.findByRole("button", { name: "Install Ollama" }));
    expect(cmd.installOllama).toHaveBeenCalledOnce();
    expect(await screen.findByText(/installed but not running/i)).toBeInTheDocument();
  });

  it("can't continue or go back while Ollama is installing, but can still skip", async () => {
    cmd.ollamaStatus.mockResolvedValue({ installed: false, running: false, models: [] });
    let finish: (s: OllamaStatus) => void = () => undefined;
    cmd.installOllama.mockReturnValue(new Promise<OllamaStatus>((r) => (finish = r)));
    renderPage();
    const next = screen.getByRole("button", { name: "Continue" });
    expect(next).toBeEnabled();
    await userEvent.click(await screen.findByRole("button", { name: "Install Ollama" }));
    await waitFor(() => expect(next).toBeDisabled());
    expect(screen.getByRole("button", { name: "Back" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Skip for now" })).toBeEnabled();
    expect(screen.getByText("Wait for the download to finish…")).toBeInTheDocument();
    finish({ installed: true, running: true, models: [] });
    await waitFor(() => expect(next).toBeEnabled());
  });

  it("suggests a model and downloads it, then makes it the AI model", async () => {
    cmd.ollamaStatus.mockResolvedValue({ installed: true, running: true, models: [] });
    renderPage();
    expect(await screen.findByText("gemma3:4b")).toBeInTheDocument();
    expect(screen.getByText("Good quality for summaries.")).toBeInTheDocument();
    expect(screen.getByText("About 3.3 GB to download")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Download gemma3:4b" }));
    await waitFor(() => expect(cmd.selectAiProvider).toHaveBeenCalledWith("ollama"));
    expect(cmd.pullOllamaModel).toHaveBeenCalledWith("gemma3:4b");
    expect(cmd.saveAiProvider).toHaveBeenCalledWith(
      expect.objectContaining({
        id: "ollama",
        cleanupModel: "gemma3:4b",
        generalModel: "gemma3:4b",
      }),
    );
  });

  it("skips the download when the model is already on this PC", async () => {
    cmd.ollamaStatus.mockResolvedValue({ installed: true, running: true, models: ["gemma3:4b"] });
    renderPage();
    await userEvent.click(await screen.findByRole("button", { name: "Use gemma3:4b" }));
    await waitFor(() => expect(cmd.selectAiProvider).toHaveBeenCalledWith("ollama"));
    expect(cmd.pullOllamaModel).not.toHaveBeenCalled();
  });

  it("lists models already in Ollama and uses one without downloading", async () => {
    cmd.ollamaStatus.mockResolvedValue({
      installed: true,
      running: true,
      models: ["qwen2.5:7b", "nomic-embed-text:latest", "llama3.2:3b"],
    });
    renderPage();
    const list = await screen.findByRole("list", { name: "Models already on this computer" });
    // Embedding-only models can't write text, so they aren't offered.
    expect(
      within(list)
        .getAllByRole("listitem")
        .map((li) => li.textContent),
    ).toEqual(["llama3.2:3bUse", "qwen2.5:7bUse"]);
    // The suggestion (not installed) is still offered, below the list.
    expect(screen.getByText("Or download one suggested for this PC:")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Use llama3.2:3b" }));
    await waitFor(() =>
      expect(cmd.saveAiProvider).toHaveBeenCalledWith(
        expect.objectContaining({ cleanupModel: "llama3.2:3b", generalModel: "llama3.2:3b" }),
      ),
    );
    expect(cmd.selectAiProvider).toHaveBeenCalledWith("ollama");
    expect(cmd.pullOllamaModel).not.toHaveBeenCalled();
  });

  it("shows 'In use' and a confirmation right after Use", async () => {
    cmd.ollamaStatus.mockResolvedValue({
      installed: true,
      running: true,
      models: ["llama3.2:3b", "qwen2.5:7b"],
    });
    let saved: AiProviderInfo[] = [];
    cmd.listAiProviders.mockImplementation(() => Promise.resolve(saved));
    cmd.saveAiProvider.mockImplementation((i: Partial<AiProviderInfo>) => {
      saved = [{ ...i, isActive: false, location: "local" } as AiProviderInfo];
      return Promise.resolve(saved[0]);
    });
    cmd.selectAiProvider.mockImplementation(() => {
      saved = saved.map((p) => ({ ...p, isActive: true }));
      return Promise.resolve();
    });
    renderPage();
    await userEvent.click(await screen.findByRole("button", { name: "Use llama3.2:3b" }));
    const list = await screen.findByRole("list", { name: "Models already on this computer" });
    expect(await within(list).findByText("In use")).toBeInTheDocument();
    expect(
      screen.getByText("Using llama3.2:3b for clean-up and other AI actions."),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Use qwen2.5:7b" })).toBeEnabled();
  });

  it("rejects an invalid model name", async () => {
    cmd.ollamaStatus.mockResolvedValue({ installed: true, running: true, models: [] });
    renderPage();
    await userEvent.click(await screen.findByRole("button", { name: "Choose another model" }));
    const input = screen.getByLabelText("Model name");
    await userEvent.clear(input);
    await userEvent.type(input, "bad name!");
    expect(screen.getByText(/letters, numbers/i)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Download bad name!" })).toBeDisabled();
  });

  it("skip continues to the Try step", async () => {
    cmd.ollamaStatus.mockResolvedValue({ installed: false, running: false, models: [] });
    const router = renderPage();
    await userEvent.click(await screen.findByRole("button", { name: "Skip for now" }));
    expect(router.state.location.pathname).toBe("/onboarding/try");
  });

  it("shows an error with a retry when Ollama can't be checked", async () => {
    cmd.ollamaStatus.mockRejectedValue(new Error("boom"));
    renderPage();
    expect(await screen.findByRole("alert")).toHaveTextContent("Couldn't check Ollama");
    expect(screen.getByRole("button", { name: "Try again" })).toBeInTheDocument();
  });
});
