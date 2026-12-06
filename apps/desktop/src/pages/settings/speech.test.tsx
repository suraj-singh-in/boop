import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter, RouterProvider } from "react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import { useToasts } from "@/components/toast/toastStore";
import type { SpeechProviderInfo, SpeechProviderInput } from "@/lib/ipc/commands";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";
import type { GpuDevice } from "@/lib/ipc/generated/GpuDevice";
import { emptyForm, formError, hostOf, providerStatus, toInput } from "./speechView";
import { SpeechSettingsPage } from "./SpeechSettingsPage";

const cmd = vi.hoisted(() => ({
  listSpeechProviders: vi.fn<() => Promise<SpeechProviderInfo[]>>(),
  getSettings: vi.fn<() => Promise<AppSettings>>(),
  listGpus: vi.fn<() => Promise<GpuDevice[]>>(),
  updateSettings: vi.fn<(s: AppSettings) => Promise<AppSettings>>(),
  saveSpeechProvider: vi.fn<(i: SpeechProviderInput) => Promise<SpeechProviderInfo>>(),
  deleteSpeechProvider: vi.fn<(id: string) => Promise<void>>(),
  testSpeechProvider: vi.fn<(id: string) => Promise<void>>(),
  selectSpeechProvider: vi.fn<(id: string) => Promise<void>>(),
  acceptProviderDisclosure: vi.fn<(id: string) => Promise<void>>(),
}));
vi.mock("@/lib/ipc/commands", () => cmd);

const LOCAL: SpeechProviderInfo = {
  id: "whisper-local",
  kind: "whisper_local",
  displayName: "Whisper (this computer)",
  preset: null,
  baseUrl: null,
  model: null,
  location: "local",
  hasKey: false,
  keyMask: null,
  isActive: true,
  disclosureAccepted: true,
};
const GROQ: SpeechProviderInfo = {
  id: "groq-1",
  kind: "openai_compatible",
  displayName: "Groq",
  preset: "groq",
  baseUrl: "https://api.groq.com/openai/v1",
  model: "whisper-large-v3-turbo",
  location: "cloud",
  hasKey: true,
  keyMask: "gsk_…a1b2",
  isActive: false,
  disclosureAccepted: false,
};

const SETTINGS = {
  localOnly: false,
  text: { removeFillers: true, vocabulary: ["SayAI"] },
  whisper: { unloadAfterIdleMinutes: 10, device: { kind: "auto" } },
} as AppSettings;

function renderPage() {
  const router = createMemoryRouter(
    [{ path: "/settings/speech", element: <SpeechSettingsPage /> }],
    {
      initialEntries: ["/settings/speech"],
    },
  );
  render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
}

const row = (name: string) => screen.getByRole("listitem", { name });
const toasts = () => useToasts.getState().toasts.map((t) => t.message);

beforeEach(() => {
  vi.clearAllMocks();
  useToasts.getState().clear();
  cmd.listSpeechProviders.mockResolvedValue([LOCAL, GROQ]);
  cmd.getSettings.mockResolvedValue(SETTINGS);
  cmd.listGpus.mockResolvedValue([
    { index: 0, name: "NVIDIA GeForce RTX 3050 Laptop GPU", vramMb: 4096 },
  ]);
  cmd.saveSpeechProvider.mockImplementation((i) =>
    Promise.resolve({ ...GROQ, id: i.id ?? "new-1", displayName: i.displayName }),
  );
  cmd.updateSettings.mockImplementation((s) => Promise.resolve(s));
  cmd.deleteSpeechProvider.mockResolvedValue();
  cmd.testSpeechProvider.mockResolvedValue();
  cmd.selectSpeechProvider.mockResolvedValue();
  cmd.acceptProviderDisclosure.mockResolvedValue();
});

describe("speechView", () => {
  it("status: local ready, missing key, unconfirmed, ready", () => {
    expect(providerStatus(LOCAL)).toBe("ready");
    expect(providerStatus({ ...GROQ, hasKey: false })).toBe("needs_key");
    expect(providerStatus(GROQ)).toBe("needs_confirmation");
    expect(providerStatus({ ...GROQ, disclosureAccepted: true })).toBe("ready");
  });

  it("validates the form", () => {
    expect(formError({ ...emptyForm(), apiKey: "" })).toMatch(/API key/);
    expect(formError({ ...emptyForm(), apiKey: "k" })).toBeNull();
    expect(formError({ ...emptyForm("custom"), displayName: "Box", apiKey: "k" })).toMatch(
      /base URL/,
    );
    expect(
      formError({
        ...emptyForm("custom"),
        displayName: "Box",
        baseUrl: "http://localhost:8000/v1",
        apiKey: "k",
      }),
    ).toMatch(/model/);
    // An edit may keep the stored key.
    expect(formError({ ...emptyForm(), id: "groq-1" })).toBeNull();
  });

  it("sends the key only when typed, and the base URL only for custom", () => {
    expect(toInput({ ...emptyForm(), apiKey: " gsk " })).toEqual({
      preset: "groq",
      displayName: "Groq",
      model: "whisper-large-v3-turbo",
      apiKey: "gsk",
    });
    const edit = toInput({
      ...emptyForm("custom"),
      id: "c1",
      displayName: "Box",
      baseUrl: "http://x/v1",
      model: "m",
    });
    expect(edit).toEqual({
      id: "c1",
      preset: "custom",
      displayName: "Box",
      baseUrl: "http://x/v1",
      model: "m",
    });
    expect(hostOf("https://api.groq.com/openai/v1")).toBe("api.groq.com");
    expect(hostOf("not a url")).toBe("not a url");
  });
});

describe("SpeechSettingsPage (S14)", () => {
  it("lists local and online providers with badges and status", async () => {
    renderPage();
    const local = await screen.findByRole("listitem", { name: "Whisper (this computer)" });
    expect(within(local).getByText("Default")).toBeInTheDocument();
    expect(within(local).queryByRole("button", { name: "Delete" })).not.toBeInTheDocument();
    const groq = row("Groq");
    expect(within(groq).getByText("Cloud · Groq")).toBeInTheDocument();
    expect(within(groq).getByText("Needs your OK")).toBeInTheDocument();
    expect(
      within(groq).getByText(/api\.groq\.com · whisper-large-v3-turbo · key gsk_…a1b2/),
    ).toBeInTheDocument();
  });

  it("adds a provider from a preset; first save shows D1, confirming records it", async () => {
    renderPage();
    await userEvent.click(await screen.findByRole("button", { name: "Add online provider" }));
    const dialog = screen.getByRole("dialog", { name: "Add online provider" });
    expect(within(dialog).getByLabelText("Base URL")).toHaveValue("https://api.groq.com/openai/v1");
    expect(within(dialog).getByLabelText("Base URL")).toHaveAttribute("readonly");
    await userEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    expect(within(dialog).getByRole("alert")).toHaveTextContent("API key");
    expect(cmd.saveSpeechProvider).not.toHaveBeenCalled();
    await userEvent.type(within(dialog).getByLabelText("API key"), "gsk_secret");
    await userEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(cmd.saveSpeechProvider).toHaveBeenCalledWith({
        preset: "groq",
        displayName: "Groq",
        model: "whisper-large-v3-turbo",
        apiKey: "gsk_secret",
      }),
    );
    const d1 = await screen.findByRole("dialog", { name: "Send audio to Groq?" });
    expect(d1).toHaveTextContent("api.groq.com");
    expect(d1).toHaveTextContent("https://groq.com/privacy-policy/");
    await userEvent.click(within(d1).getByRole("button", { name: "I understand" }));
    await waitFor(() => expect(cmd.acceptProviderDisclosure).toHaveBeenCalledWith("new-1"));
    expect(cmd.selectSpeechProvider).not.toHaveBeenCalled();
  });

  it("custom preset makes the base URL editable", async () => {
    renderPage();
    await userEvent.click(await screen.findByRole("button", { name: "Add online provider" }));
    const dialog = screen.getByRole("dialog");
    await userEvent.selectOptions(
      within(dialog).getByRole("combobox", { name: "Service" }),
      "custom",
    );
    const url = within(dialog).getByLabelText("Base URL");
    expect(url).not.toHaveAttribute("readonly");
    expect(url).toHaveValue("");
  });

  it("Set as default on an unconfirmed online provider asks first, then selects", async () => {
    renderPage();
    await userEvent.click(
      await within(await screen.findByRole("listitem", { name: "Groq" })).findByRole("button", {
        name: "Set as default",
      }),
    );
    const d1 = screen.getByRole("dialog", { name: "Send audio to Groq?" });
    await userEvent.click(within(d1).getByRole("button", { name: "I understand" }));
    await waitFor(() => expect(cmd.selectSpeechProvider).toHaveBeenCalledWith("groq-1"));
  });

  it("Not now leaves the default unchanged", async () => {
    renderPage();
    await userEvent.click(
      await within(await screen.findByRole("listitem", { name: "Groq" })).findByRole("button", {
        name: "Set as default",
      }),
    );
    await userEvent.click(screen.getByRole("button", { name: "Not now" }));
    expect(cmd.acceptProviderDisclosure).not.toHaveBeenCalled();
    expect(cmd.selectSpeechProvider).not.toHaveBeenCalled();
  });

  it("a confirmed provider is selected directly; local can be made default again", async () => {
    cmd.listSpeechProviders.mockResolvedValue([
      { ...LOCAL, isActive: false },
      { ...GROQ, disclosureAccepted: true, isActive: true },
    ]);
    renderPage();
    const local = await screen.findByRole("listitem", { name: "Whisper (this computer)" });
    await userEvent.click(within(local).getByRole("button", { name: "Set as default" }));
    await waitFor(() => expect(cmd.selectSpeechProvider).toHaveBeenCalledWith("whisper-local"));
    expect(within(row("Groq")).getByRole("button", { name: "Delete" })).toBeDisabled();
  });

  it("Test connection reports success and failure", async () => {
    renderPage();
    const groq = await screen.findByRole("listitem", { name: "Groq" });
    await userEvent.click(within(groq).getByRole("button", { name: "Test connection" }));
    await waitFor(() => expect(toasts()).toContain("Connection works."));
    cmd.testSpeechProvider.mockRejectedValue(new Error("The API key was rejected."));
    await userEvent.click(within(groq).getByRole("button", { name: "Test connection" }));
    await waitFor(() => expect(toasts()).toContain("Test failed: The API key was rejected."));
  });

  it("edit keeps the stored key when the field is left empty", async () => {
    renderPage();
    await userEvent.click(
      within(await screen.findByRole("listitem", { name: "Groq" })).getByRole("button", {
        name: "Edit",
      }),
    );
    const dialog = screen.getByRole("dialog", { name: "Edit online provider" });
    expect(within(dialog).getByText("Leave empty to keep the saved key.")).toBeInTheDocument();
    await userEvent.clear(within(dialog).getByLabelText("Name"));
    await userEvent.type(within(dialog).getByLabelText("Name"), "Groq work");
    await userEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(cmd.saveSpeechProvider).toHaveBeenCalledWith({
        id: "groq-1",
        preset: "groq",
        displayName: "Groq work",
        model: "whisper-large-v3-turbo",
      }),
    );
  });

  it("delete asks and removes", async () => {
    renderPage();
    await userEvent.click(
      within(await screen.findByRole("listitem", { name: "Groq" })).getByRole("button", {
        name: "Delete",
      }),
    );
    await userEvent.click(
      within(screen.getByRole("dialog", { name: "Remove Groq?" })).getByRole("button", {
        name: "Remove",
      }),
    );
    await waitFor(() => expect(cmd.deleteSpeechProvider).toHaveBeenCalledWith("groq-1"));
  });

  it("Local-only blocks online providers and explains why", async () => {
    cmd.getSettings.mockResolvedValue({ ...SETTINGS, localOnly: true });
    renderPage();
    expect(await screen.findByText(/Local-only is on/)).toBeInTheDocument();
    const groq = row("Groq");
    expect(within(groq).getByRole("button", { name: "Set as default" })).toBeDisabled();
    expect(within(groq).getByRole("button", { name: "Test connection" })).toBeDisabled();
  });

  it("load error with retry", async () => {
    cmd.listSpeechProviders.mockRejectedValueOnce(new Error("Database is busy"));
    renderPage();
    expect(await screen.findByText("Couldn't load providers")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("listitem", { name: "Groq" })).toBeInTheDocument();
  });

  it("custom words: add several at once (deduped), then remove one", async () => {
    renderPage();
    const input = await screen.findByLabelText("Add custom words");
    expect(screen.getByText(/Names and terms Boop should spell right/)).toBeInTheDocument();
    await userEvent.type(input, "Kubernetes, sayai, Priya{Enter}");
    await waitFor(() =>
      expect(cmd.updateSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          text: { removeFillers: true, vocabulary: ["SayAI", "Kubernetes", "Priya"] },
        }),
      ),
    );
    expect(input).toHaveValue("");
    expect(await screen.findByRole("button", { name: "Remove Kubernetes" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Remove SayAI" }));
    await waitFor(() =>
      expect(cmd.updateSettings).toHaveBeenLastCalledWith(
        expect.objectContaining({
          text: { removeFillers: true, vocabulary: ["Kubernetes", "Priya"] },
        }),
      ),
    );
  });

  it("custom words: shows an inline message for a too-long word", async () => {
    renderPage();
    await userEvent.type(await screen.findByLabelText("Add custom words"), "x".repeat(49));
    await userEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(await screen.findByText(/at most 48 characters/)).toBeInTheDocument();
    expect(cmd.updateSettings).not.toHaveBeenCalled();
  });

  it("processor: lists automatic, CPU only and each GPU; choosing CPU only saves it", async () => {
    renderPage();
    const select = await screen.findByLabelText("Processor");
    expect(select).toHaveValue("auto");
    expect(await screen.findByRole("option", { name: "Automatic (recommended)" })).toBeVisible();
    expect(
      await screen.findByRole("option", { name: "NVIDIA GeForce RTX 3050 Laptop GPU · 4 GB" }),
    ).toBeInTheDocument();
    expect(screen.getByText("Changing this reloads the speech model.")).toBeInTheDocument();
    await userEvent.selectOptions(select, "CPU only");
    await waitFor(() =>
      expect(cmd.updateSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          whisper: { unloadAfterIdleMinutes: 10, device: { kind: "cpu" } },
        }),
      ),
    );
  });

  it("processor: choosing a GPU saves its index", async () => {
    renderPage();
    const select = await screen.findByLabelText("Processor");
    await screen.findByRole("option", { name: /RTX 3050/ });
    await userEvent.selectOptions(select, "gpu:0");
    await waitFor(() =>
      expect(cmd.updateSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          whisper: expect.objectContaining({ device: { kind: "gpu", index: 0 } }),
        }),
      ),
    );
  });

  it("custom words: Hinglish note only when the language is Hinglish", async () => {
    const note = /Custom words aren't used for Hinglish/;
    cmd.getSettings.mockResolvedValue({ ...SETTINGS, language: "hinglish" });
    const first = render(
      <QueryClientProvider client={createQueryClient()}>
        <RouterProvider
          router={createMemoryRouter([{ path: "/s", element: <SpeechSettingsPage /> }], {
            initialEntries: ["/s"],
          })}
        />
      </QueryClientProvider>,
    );
    expect(await screen.findByText(note)).toBeInTheDocument();
    first.unmount();
    cmd.getSettings.mockResolvedValue({ ...SETTINGS, language: "en" });
    renderPage();
    expect(await screen.findByText(/Names and terms Boop should spell right/)).toBeInTheDocument();
    expect(screen.queryByText(note)).toBeNull();
  });
});
