import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import type { AiProviderInfo, AiResult, RunTextActionArgs } from "@/lib/ipc/commands";
import { SayAIErrorException } from "@/lib/ipc/errors";
import { applyRunEvent } from "./aiRun";
import { AiPanel } from "./AiPanel";

const cmd = vi.hoisted(() => ({
  listAiProviders: vi.fn<() => Promise<AiProviderInfo[]>>(),
  listAiResults: vi.fn<() => Promise<AiResult[]>>(),
  runTextAction: vi.fn<(a: RunTextActionArgs) => Promise<string>>(),
  cancelTextAction: vi.fn<(id: string) => Promise<boolean>>(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);

const handlers = new Map<string, (p: unknown) => void>();
vi.mock("@/lib/ipc/events", () => ({
  onEvent: (name: string, h: (p: unknown) => void) => {
    handlers.set(name, h);
    return Promise.resolve(() => handlers.delete(name));
  },
}));
const fire = (name: string, p: unknown) => act(() => handlers.get(name)?.(p));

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
  location: "cloud",
  hasKey: true,
  isActive: true,
};

const writeText = vi.fn<(t: string) => Promise<void>>();

function renderPanel(props: Partial<Parameters<typeof AiPanel>[0]> = {}) {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <MemoryRouter>
        <AiPanel sourceType="note" sourceId="n1" text="we agreed to ship friday" {...props} />
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  handlers.clear();
  cmd.listAiProviders.mockResolvedValue([OLLAMA, CLAUDE]);
  cmd.listAiResults.mockResolvedValue([]);
  cmd.runTextAction.mockResolvedValue("req-1");
  cmd.cancelTextAction.mockResolvedValue(true);
  writeText.mockResolvedValue();
  Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
});

describe("applyRunEvent", () => {
  it("joins deltas, ends on completed, ignores anything after", () => {
    let m = applyRunEvent({}, { type: "delta", ev: { requestId: "a", text: "Hel" } });
    m = applyRunEvent(m, { type: "delta", ev: { requestId: "a", text: "lo" } });
    expect(m.a).toEqual({ text: "Hello", done: false });
    m = applyRunEvent(m, {
      type: "completed",
      ev: { requestId: "a", text: "Hello.", resultId: "r1" },
    });
    expect(m.a).toEqual({ text: "Hello.", done: true, resultId: "r1" });
    expect(applyRunEvent(m, { type: "delta", ev: { requestId: "a", text: "x" } })).toBe(m);
    const f = applyRunEvent(
      {},
      {
        type: "failed",
        ev: {
          requestId: "b",
          error: { code: "AI_PROVIDER_TIMEOUT", message: "slow", retryable: true, details: {} },
        },
      },
    );
    expect(f.b?.done).toBe(true);
    expect(f.b?.error?.code).toBe("AI_PROVIDER_TIMEOUT");
  });
});

describe("AiPanel (UI_SPEC §8)", () => {
  it("defaults to the active provider and shows its location", async () => {
    renderPanel();
    await waitFor(() =>
      expect(screen.getByRole("combobox", { name: "AI provider" })).toHaveValue("claude"),
    );
    expect(screen.getByText("Cloud · Claude")).toBeInTheDocument();
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "AI provider" }), "ollama");
    expect(screen.getByText("Local")).toBeInTheDocument();
  });

  it("runs an action, streams Markdown, saves and refreshes earlier results", async () => {
    renderPanel();
    await screen.findByText("Cloud · Claude");
    await userEvent.click(screen.getByRole("button", { name: "Summarize" }));
    expect(cmd.runTextAction).toHaveBeenCalledWith({
      providerId: "claude",
      action: "summarize",
      text: "we agreed to ship friday",
      sourceType: "note",
      sourceId: "n1",
    });
    await waitFor(() => expect(screen.getByRole("button", { name: "Stop" })).toBeInTheDocument());
    fire("ai_delta", { requestId: "req-1", text: "- Ship on " });
    fire("ai_delta", { requestId: "req-1", text: "**Friday**" });
    fire("ai_delta", { requestId: "other", text: "not mine" });
    const output = screen.getByTestId("ai-output");
    expect(output).toHaveTextContent("Ship on Friday");
    expect(output.querySelector("strong")).toHaveTextContent("Friday");
    expect(output).not.toHaveTextContent("not mine");
    expect(screen.getAllByRole("button", { name: "Summarize" })[0]).toBeDisabled();
    cmd.listAiResults.mockResolvedValue([
      {
        id: "r1",
        sourceType: "note",
        sourceId: "n1",
        action: "summarize",
        promptTemplate: "summarize@1",
        instructions: null,
        providerId: "claude",
        modelId: "claude-sonnet-5-5",
        processingLocation: "cloud",
        outputText: "- Ship on **Friday**",
        inputTokens: 9,
        outputTokens: 5,
        createdAt: new Date().toISOString(),
      },
    ]);
    fire("ai_completed", { requestId: "req-1", text: "- Ship on **Friday**", resultId: "r1" });
    expect(await screen.findByText("Earlier results")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy" })).toBeInTheDocument();
  });

  it("events that arrive before the request id are not lost", async () => {
    let resolve: (id: string) => void = () => undefined;
    cmd.runTextAction.mockReturnValue(new Promise((r) => (resolve = r)));
    renderPanel();
    await userEvent.click(await screen.findByRole("button", { name: "Outline" }));
    fire("ai_delta", { requestId: "req-9", text: "# Plan" });
    await act(async () => resolve("req-9"));
    expect(screen.getByTestId("ai-output")).toHaveTextContent("Plan");
  });

  it("Rewrite asks for an instruction first", async () => {
    renderPanel();
    await userEvent.click(await screen.findByRole("button", { name: "Rewrite…" }));
    const input = screen.getByLabelText("How should it be rewritten?");
    expect(screen.getByRole("button", { name: "Run" })).toBeDisabled();
    await userEvent.type(input, "more formal");
    await userEvent.click(screen.getByRole("button", { name: "Run" }));
    expect(cmd.runTextAction).toHaveBeenCalledWith(
      expect.objectContaining({ action: "rewrite", instructions: "more formal" }),
    );
  });

  it("Insert into note and Copy use the result", async () => {
    const onInsert = vi.fn();
    renderPanel({ onInsert });
    await userEvent.click(await screen.findByRole("button", { name: "Action items" }));
    await waitFor(() => expect(cmd.runTextAction).toHaveBeenCalled());
    fire("ai_completed", { requestId: "req-1", text: "- [ ] Priya — send report" });
    await userEvent.click(screen.getByRole("button", { name: "Insert into note" }));
    expect(onInsert).toHaveBeenCalledWith("- [ ] Priya — send report");
    await userEvent.click(screen.getByRole("button", { name: "Copy" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith("- [ ] Priya — send report"));
  });

  it("Replace shows a before/after preview first", async () => {
    const onReplace = vi.fn();
    renderPanel({ sourceType: "transcript", sourceId: "t1", onReplace });
    await userEvent.click(await screen.findByRole("button", { name: "Clean up" }));
    await waitFor(() => expect(cmd.runTextAction).toHaveBeenCalled());
    fire("ai_completed", { requestId: "req-1", text: "We agreed to ship on Friday." });
    expect(screen.queryByRole("button", { name: "Insert into note" })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Replace edited text" }));
    const dialog = screen.getByRole("dialog", { name: "Replace the edited text?" });
    expect(within(dialog).getByTestId("diff-before")).toHaveTextContent("we agreed to ship friday");
    expect(within(dialog).getByTestId("diff-after")).toHaveTextContent(
      "We agreed to ship on Friday.",
    );
    await userEvent.click(within(dialog).getByRole("button", { name: "Replace" }));
    expect(onReplace).toHaveBeenCalledWith("We agreed to ship on Friday.");
  });

  it("a failed run shows the error copy with its fix link", async () => {
    renderPanel();
    await userEvent.click(await screen.findByRole("button", { name: "Summarize" }));
    await waitFor(() => expect(cmd.runTextAction).toHaveBeenCalled());
    fire("ai_failed", {
      requestId: "req-1",
      error: {
        code: "AI_PROVIDER_UNAVAILABLE",
        message: "Ollama isn't running. Start it, then try again.",
        retryable: true,
        details: {},
      },
    });
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Ollama isn't running. Start it, then try again.",
    );
    expect(screen.getByRole("link", { name: "Open AI settings" })).toHaveAttribute(
      "href",
      "/settings/ai",
    );
    await userEvent.click(screen.getByRole("button", { name: "Discard" }));
    expect(screen.queryByTestId("ai-output")).not.toBeInTheDocument();
  });

  it("a refused start (disclosure needed) is explained", async () => {
    cmd.runTextAction.mockRejectedValue(
      new SayAIErrorException({
        code: "CLOUD_DISCLOSURE_REQUIRED",
        message: "x",
        retryable: false,
        details: {},
      }),
    );
    renderPanel();
    await userEvent.click(await screen.findByRole("button", { name: "Summarize" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Confirm what is sent");
  });

  it("Stop cancels the running request", async () => {
    renderPanel();
    await userEvent.click(await screen.findByRole("button", { name: "Summarize" }));
    await userEvent.click(await screen.findByRole("button", { name: "Stop" }));
    expect(cmd.cancelTextAction).toHaveBeenCalledWith("req-1");
    expect(screen.queryByTestId("ai-output")).not.toBeInTheDocument();
  });

  it("no text disables the actions; no provider links to settings", async () => {
    cmd.listAiProviders.mockResolvedValue([]);
    renderPanel({ text: "  " });
    expect(await screen.findByRole("link", { name: "Set up AI" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Summarize" })).toBeDisabled();
    expect(screen.getByText(/There is no text yet/)).toBeInTheDocument();
  });
});
