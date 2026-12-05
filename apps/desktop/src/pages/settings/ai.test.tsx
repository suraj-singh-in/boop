import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, RouterProvider } from "react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import type { AiModelInfo, AiProviderInfo, AiProviderInput } from "@/lib/ipc/commands";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";
import { aiFormError, claudeForm, polishWarning, toAiInput } from "./aiSettings";
import { AiSettingsPage } from "./AiSettingsPage";

const cmd = vi.hoisted(() => ({
  getSettings: vi.fn<() => Promise<AppSettings>>(),
  updateSettings: vi.fn<(s: AppSettings) => Promise<AppSettings>>(),
  listAiProviders: vi.fn<() => Promise<AiProviderInfo[]>>(),
  saveAiProvider: vi.fn<(i: AiProviderInput) => Promise<AiProviderInfo>>(),
  deleteAiProvider: vi.fn<(id: string) => Promise<void>>(),
  acceptAiDisclosure: vi.fn<(id: string) => Promise<void>>(),
  selectAiProvider: vi.fn<(id: string) => Promise<void>>(),
  testAiProvider: vi.fn<(id: string) => Promise<void>>(),
  listAiModels: vi.fn<(id: string) => Promise<AiModelInfo[]>>(),
  ollamaStatus: vi.fn(),
  installOllama: vi.fn(),
  pullOllamaModel: vi.fn(),
  suggestAiModel: vi.fn(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);
vi.mock("@/lib/ipc/events", () => ({ onEvent: () => Promise.resolve(() => undefined) }));

const OLLAMA: AiProviderInfo = {
  id: "ollama",
  kind: "openai_compatible_chat",
  displayName: "Ollama (this computer)",
  baseUrl: "http://127.0.0.1:11434/v1",
  cleanupModel: "gemma4:12b",
  generalModel: "gpt-oss:20b",
  location: "local",
  hasKey: false,
  keyMask: null,
  isActive: false,
  disclosureAccepted: true,
};
const CLAUDE: AiProviderInfo = {
  ...OLLAMA,
  id: "claude",
  kind: "anthropic",
  displayName: "Claude",
  baseUrl: "https://api.anthropic.com",
  cleanupModel: "claude-haiku-5-5",
  generalModel: "claude-sonnet-5-5",
  location: "cloud",
  hasKey: true,
  keyMask: "sk-ant-…WXYZ",
  disclosureAccepted: false,
};

const SETTINGS = {
  localOnly: false,
  autoPolish: { enabled: false },
} as unknown as AppSettings;

function renderPage() {
  const router = createMemoryRouter([{ path: "/settings/ai", element: <AiSettingsPage /> }], {
    initialEntries: ["/settings/ai"],
  });
  render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
}

const row = (name: string) => screen.getByRole("listitem", { name });
const lastSettings = () => cmd.updateSettings.mock.calls.at(-1)?.[0];

beforeEach(() => {
  vi.clearAllMocks();
  cmd.getSettings.mockResolvedValue(SETTINGS);
  cmd.updateSettings.mockImplementation((s) => Promise.resolve(s));
  cmd.listAiProviders.mockResolvedValue([OLLAMA]);
  cmd.ollamaStatus.mockResolvedValue({ installed: false, running: false, models: [] });
  cmd.saveAiProvider.mockImplementation((i) =>
    Promise.resolve({ ...CLAUDE, ...i } as AiProviderInfo),
  );
  cmd.deleteAiProvider.mockResolvedValue();
  cmd.acceptAiDisclosure.mockResolvedValue();
  cmd.selectAiProvider.mockResolvedValue();
  cmd.testAiProvider.mockResolvedValue();
  cmd.listAiModels.mockResolvedValue([
    { id: "gemma4:12b", displayName: "gemma4:12b" },
    { id: "llama3.2:3b", displayName: "llama3.2:3b" },
  ]);
});

describe("aiSettings helpers", () => {
  it("validates forms and sends the key only when typed", () => {
    expect(aiFormError(claudeForm())).toMatch(/API key/);
    expect(aiFormError({ ...claudeForm(), apiKey: "k" })).toBeNull();
    expect(aiFormError({ ...claudeForm(), id: "claude" })).toBeNull();
    expect(aiFormError({ ...claudeForm(), generalModel: " " })).toMatch(/both models/);
    expect(toAiInput({ ...claudeForm(), apiKey: " k " })).toEqual({
      kind: "anthropic",
      displayName: "Claude",
      cleanupModel: "claude-haiku-5-5",
      generalModel: "claude-sonnet-5-5",
      apiKey: "k",
    });
  });

  it("polish warning for cloud providers", () => {
    expect(polishWarning(OLLAMA, false)).toBeNull();
    expect(polishWarning(CLAUDE, false)).toBe(
      "Your transcripts will be sent to Anthropic before insertion.",
    );
    expect(polishWarning(CLAUDE, true)).toMatch(/Local-only is on/);
  });
});

describe("AiSettingsPage (S15)", () => {
  it("shows the Ollama set-up card above the provider list", async () => {
    renderPage();
    expect(await screen.findByRole("button", { name: "Install Ollama" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Local AI (Ollama)" })).toBeInTheDocument();
  });

  it("shows Ollama with its models and checks whether it is running", async () => {
    renderPage();
    const o = await screen.findByRole("listitem", { name: "Ollama (this computer)" });
    expect(
      within(o).getByText(/Clean-up: gemma4:12b · Other actions: gpt-oss:20b/),
    ).toBeInTheDocument();
    expect(within(o).queryByRole("button", { name: /^Remove/ })).not.toBeInTheDocument();
    await userEvent.click(within(o).getByRole("button", { name: "Check Ollama" }));
    expect(await within(o).findByText("Ollama is running.")).toBeInTheDocument();
    cmd.testAiProvider.mockRejectedValue(
      new Error("Ollama isn't running. Start it, then try again."),
    );
    await userEvent.click(within(o).getByRole("button", { name: "Check Ollama" }));
    expect(await within(o).findByText(/Ollama isn't running/)).toBeInTheDocument();
  });

  it("marks the Ollama row Not installed or Not running instead of looking ready", async () => {
    renderPage();
    const o = await screen.findByRole("listitem", { name: "Ollama (this computer)" });
    expect(await within(o).findByText("Not installed")).toBeInTheDocument();
  });

  it("says Not running when Ollama is installed but stopped, and nothing when it runs", async () => {
    cmd.ollamaStatus.mockResolvedValue({ installed: true, running: false, models: [] });
    renderPage();
    const o = await screen.findByRole("listitem", { name: "Ollama (this computer)" });
    expect(await within(o).findByText("Not running")).toBeInTheDocument();
  });

  it("shows no warning badge when Ollama is running", async () => {
    cmd.ollamaStatus.mockResolvedValue({ installed: true, running: true, models: [] });
    renderPage();
    const o = await screen.findByRole("listitem", { name: "Ollama (this computer)" });
    await screen.findByText("Ollama is running.");
    expect(within(o).queryByText(/Not (installed|running)/)).not.toBeInTheDocument();
  });

  it("edits Ollama with model dropdowns from /models", async () => {
    renderPage();
    const o = await screen.findByRole("listitem", { name: "Ollama (this computer)" });
    await userEvent.click(within(o).getByRole("button", { name: "Edit Ollama (this computer)" }));
    const dialog = screen.getByRole("dialog", { name: "Edit Ollama" });
    const cleanup = await within(dialog).findByRole("combobox", { name: "Model for clean-up" });
    await userEvent.selectOptions(cleanup, "llama3.2:3b");
    await userEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(cmd.saveAiProvider).toHaveBeenCalledWith(
        expect.objectContaining({
          id: "ollama",
          cleanupModel: "llama3.2:3b",
          baseUrl: "http://127.0.0.1:11434/v1",
        }),
      ),
    );
    expect(cmd.listAiModels).toHaveBeenCalledWith("ollama");
  });

  it("adds Claude with a key field and default model IDs", async () => {
    renderPage();
    await userEvent.click(await screen.findByRole("button", { name: "Add Claude" }));
    const dialog = screen.getByRole("dialog", { name: "Add Claude" });
    expect(within(dialog).getByLabelText("Model for clean-up")).toHaveValue("claude-haiku-5-5");
    await userEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    expect(within(dialog).getByRole("alert")).toHaveTextContent("Paste your Claude API key.");
    await userEvent.type(within(dialog).getByLabelText("Claude API key"), "sk-ant-test");
    await userEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(cmd.saveAiProvider).toHaveBeenCalledWith(
        expect.objectContaining({ kind: "anthropic", apiKey: "sk-ant-test" }),
      ),
    );
  });

  it("making Claude the default asks for the disclosure first", async () => {
    cmd.listAiProviders.mockResolvedValue([OLLAMA, CLAUDE]);
    renderPage();
    const c = await screen.findByRole("listitem", { name: "Claude" });
    expect(within(c).getByText(/key sk-ant-…WXYZ/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Add Claude" })).not.toBeInTheDocument();
    await userEvent.click(within(c).getByRole("button", { name: "Set Claude as default" }));
    const d1 = screen.getByRole("dialog", { name: "Send text to Claude?" });
    expect(d1).toHaveTextContent("api.anthropic.com");
    await userEvent.click(within(d1).getByRole("button", { name: "I understand" }));
    await waitFor(() => expect(cmd.selectAiProvider).toHaveBeenCalledWith("claude"));
    expect(cmd.acceptAiDisclosure).toHaveBeenCalledWith("claude");
  });

  it("removing a provider asks first, because its key is deleted", async () => {
    cmd.listAiProviders.mockResolvedValue([OLLAMA, CLAUDE]);
    renderPage();
    const c = await screen.findByRole("listitem", { name: "Claude" });
    await userEvent.click(within(c).getByRole("button", { name: "Remove Claude" }));
    expect(cmd.deleteAiProvider).not.toHaveBeenCalled();
    const d = screen.getByRole("dialog", { name: "Remove Claude?" });
    await userEvent.click(within(d).getByRole("button", { name: "Remove" }));
    await waitFor(() => expect(cmd.deleteAiProvider).toHaveBeenCalledWith("claude"));
  });

  it("Auto-polish toggles on with a provider and warns about cloud", async () => {
    cmd.listAiProviders.mockResolvedValue([
      { ...OLLAMA, isActive: true },
      { ...CLAUDE, disclosureAccepted: true },
    ]);
    renderPage();
    await userEvent.click(await screen.findByRole("switch", { name: "Auto-polish" }));
    await waitFor(() =>
      expect(lastSettings()?.autoPolish).toEqual({ enabled: true, providerId: "ollama" }),
    );
    cmd.getSettings.mockResolvedValue({
      ...SETTINGS,
      autoPolish: { enabled: true, providerId: "claude" },
    } as AppSettings);
  });

  it("shows the cloud warning when polishing with Claude", async () => {
    cmd.getSettings.mockResolvedValue({
      ...SETTINGS,
      autoPolish: { enabled: true, providerId: "claude" },
    } as AppSettings);
    cmd.listAiProviders.mockResolvedValue([OLLAMA, { ...CLAUDE, disclosureAccepted: true }]);
    renderPage();
    expect(
      await screen.findByText("Your transcripts will be sent to Anthropic before insertion."),
    ).toBeInTheDocument();
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Polish with" }), "ollama");
    await waitFor(() =>
      expect(lastSettings()?.autoPolish).toEqual({ enabled: true, providerId: "ollama" }),
    );
  });

  it("Local-only explains what still works and blocks Claude", async () => {
    cmd.getSettings.mockResolvedValue({ ...SETTINGS, localOnly: true } as AppSettings);
    cmd.listAiProviders.mockResolvedValue([OLLAMA, CLAUDE]);
    renderPage();
    expect(await screen.findByText(/Ollama on this computer still works/)).toBeInTheDocument();
    const c = row("Claude");
    expect(within(c).getByRole("button", { name: "Set Claude as default" })).toBeDisabled();
    expect(within(c).getByRole("button", { name: "Test Claude" })).toBeDisabled();
  });

  it("load error with retry", async () => {
    cmd.listAiProviders.mockRejectedValueOnce(new Error("Database is busy"));
    renderPage();
    expect(await screen.findByText("Couldn't load AI providers")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(
      await screen.findByRole("listitem", { name: "Ollama (this computer)" }),
    ).toBeInTheDocument();
  });
});
