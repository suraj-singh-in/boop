/**
 * Browser preview only (`pnpm dev`, then open http://localhost:1420/): when the page is
 * not inside Tauri, answer IPC commands with sample data so every screen can be viewed
 * and compared with Figma. Never part of the desktop app: main.tsx loads this module
 * only in dev builds without `__TAURI_INTERNALS__`.
 */
import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";

const now = Date.now();
const ago = (min: number) => new Date(now - min * 60_000).toISOString();
const GiB = 1024 ** 3;
const MiB = 1024 ** 2;

/** Preview state for the Ollama set-up card: starts uninstalled so the install flow shows. */
const ollama = { installed: false, running: false, models: [] as string[] };

/** Settings of an app that finished onboarding (dev backend, and tests). */
export const MOCK_SETTINGS: AppSettings = {
  localOnly: false,
  modelRoot: "D:\\SayAI\\models",
  activeSpeechProviderId: "whisper-local",
  autoPolish: { enabled: false },
  language: "en",
  hotkeys: { dictate: "CapsLock", command: "Ctrl", mode: "hold", holdMs: 300 },
  insertion: { method: "paste", restoreClipboard: true, pasteRestoreDelayMs: 400, pasteDelayMs: 0 },
  retention: { history: "forever", keepAudio: false },
  overlay: { position: "bottom_center", showWhenIdle: false, miniBar: true },
  ui: {
    theme: "system",
    launchAtLogin: false,
    closeToTray: true,
    onboardingCompleted: true,
    appLanguage: "en",
    openNoteWhenDone: true,
  },
  whisper: { unloadAfterIdleMinutes: 10, device: { kind: "auto" } },
  text: { removeFillers: true, vocabulary: ["Boop"] },
  sounds: { enabled: true, volume: 60 },
  hook: { enabled: false },
};
const settings: AppSettings = structuredClone(MOCK_SETTINGS);

const history = [
  [
    "Send the quarterly report to Priya before Friday and copy the finance team.",
    4,
    4200,
    "dictation",
    "local",
  ],
  ["Remind me to book the dentist for next Tuesday morning.", 32, 3100, "dictation", "local"],
  [
    "Standup: shipped the Models page, benchmark numbers look great on the RTX 3050.",
    95,
    125_000,
    "note",
    "local",
  ],
  [
    "Thanks for the update, I will review the draft tonight and send comments.",
    60 * 26,
    5200,
    "dictation",
    "cloud",
  ],
  [
    "Ideas for the onboarding copy: keep it short, say on this computer, not on-device.",
    60 * 50,
    8800,
    "dictation",
    "local",
  ],
].map(([snippet, min, durationMs, mode, loc], i) => ({
  transcriptId: `t${i + 1}`,
  sessionId: `s${i + 1}`,
  mode,
  startedAt: ago(min as number),
  durationMs,
  processingLocation: loc,
  snippet,
}));

const catalogue = [
  ["whisper-base-en", "Whisper Base (EN)", "fast", 142, ["en"]],
  ["whisper-small-en", "Whisper Small (EN)", "balanced", 466, ["en"]],
  ["whisper-small", "Whisper Small", "balanced", 466, ["en", "de", "fr", "hi"]],
  [
    "whisper-large-v3-turbo-q5_0",
    "Whisper Large v3 Turbo (compressed)",
    "quality",
    547,
    ["en", "de", "fr", "hi"],
  ],
  ["whisper-hinglish-swift", "Hinglish (Swift)", "fast", 148, ["hinglish"]],
].map(([id, displayName, tier, mb, languages]) => ({
  id,
  displayName,
  tier,
  sizeBytes: (mb as number) * MiB,
  languages,
  license: "MIT",
  sourceName: "whisper.cpp (ggerganov)",
  sourceUrl: "https://huggingface.co/ggerganov/whisper.cpp",
  downloadHost: "huggingface.co",
  hasChecksum: true,
  cpuOnly: false,
  notes: [],
}));

const recommendation = (id: string, name: string, tier: string, mb: number, reasons: string[]) => ({
  artifactId: id,
  displayName: name,
  tier,
  estimatedResourceClass: "moderate",
  sizeBytes: mb * MiB,
  requiredDiskBytes: mb * MiB * 1.1,
  backend: "vulkan",
  confidence: "high",
  score: 0.9,
  latencyFit: 1,
  reasons,
  warnings: [],
});

const OLLAMA_PROVIDER = {
  id: "ollama",
  kind: "openai_compatible_chat",
  displayName: "Ollama (this computer)",
  baseUrl: "http://127.0.0.1:11434/v1",
  cleanupModel: "gemma4:12b",
  generalModel: "gpt-oss:20b",
  location: "local",
  hasKey: false,
  keyMask: null,
  isActive: true,
  disclosureAccepted: true,
};
type AiProvider = typeof OLLAMA_PROVIDER;
/** Preview state for AI providers: saving and selecting change what the list returns. */
const aiProviders: AiProvider[] = [{ ...OLLAMA_PROVIDER }];

/** Preview notes by id, so "New note" opens an empty one and each note opens its own text. */
interface MockNote {
  id: string;
  sessionId: null;
  title: string;
  bodyMarkdown: string;
  transcriptId: null;
  createdAt: string;
  updatedAt: string;
}
const notes = new Map<string, MockNote>(
  (
    [
      ["n1", "Standup 4 Dec", "- Shipped the Models page\n- Next: settings", 100, 90],
      ["n2", "Book ideas", "A short story about a jazz bar in Tokyo.", 60 * 31, 60 * 30],
    ] as const
  ).map(([id, title, bodyMarkdown, created, updated]) => [
    id,
    {
      id,
      sessionId: null,
      title,
      bodyMarkdown,
      transcriptId: null,
      createdAt: ago(created),
      updatedAt: ago(updated),
    },
  ]),
);
let noteCounter = 0;

const known = <T>(value: T, source: string) => ({ status: "known", value, source });

const responses: Record<string, (args: Record<string, unknown>) => unknown> = {
  get_settings: () => settings,
  update_settings: (a) => Object.assign(settings, a.next),
  preview_cue: () => null,
  get_session_audio: () => new ArrayBuffer(0),
  import_audio: () => "n1",
  check_for_update: () => null,
  install_update: () => null,
  cancel_import: () => null,
  get_usage_stats: () => ({
    wordsDictated: 2468,
    dictationMs: 14 * 60_000,
    dictations: 37,
    notes: 4,
  }),
  search_history: (a) => {
    const q = String(a.query ?? "").toLowerCase();
    return q ? history.filter((h) => String(h.snippet).toLowerCase().includes(q)) : history;
  },
  get_transcript: (a) => {
    const h = history.find((x) => x.transcriptId === a.transcriptId) ?? history[0];
    return {
      id: h?.transcriptId,
      sessionId: h?.sessionId,
      rawText: String(h?.snippet).toLowerCase(),
      normalizedText: h?.snippet,
      segments: [
        {
          id: "g1",
          sessionId: h?.sessionId,
          sequence: 0,
          text: h?.snippet,
          startMs: 0,
          endMs: h?.durationMs,
          isFinal: true,
        },
      ],
      providerId: "whisper-local",
      modelId: "whisper-base-en",
      language: "en",
      processingLocation: h?.processingLocation,
      createdAt: h?.startedAt,
    };
  },
  list_notes: () =>
    [...notes.values()]
      .sort((x, y) => y.updatedAt.localeCompare(x.updatedAt))
      .map((n) => ({
        id: n.id,
        title: n.title,
        preview: n.bodyMarkdown.split("\n")[0] ?? "",
        updatedAt: n.updatedAt,
      })),
  get_note: (a) => notes.get(String(a.id)) ?? [...notes.values()][0],
  create_note: () => {
    const id = `n-new-${++noteCounter}`;
    const note: MockNote = {
      id,
      sessionId: null,
      title: "Untitled note",
      bodyMarkdown: "",
      transcriptId: null,
      createdAt: ago(0),
      updatedAt: ago(0),
    };
    notes.set(id, note);
    return note;
  },
  update_note: (a) => {
    const id = String(a.id);
    const prev = notes.get(id);
    const note: MockNote = {
      ...(prev ?? { id, sessionId: null, transcriptId: null, createdAt: ago(0) }),
      title: String(a.title ?? prev?.title ?? ""),
      bodyMarkdown: String(a.bodyMarkdown ?? prev?.bodyMarkdown ?? ""),
      updatedAt: ago(0),
    };
    notes.set(id, note);
    return note;
  },
  list_speech_providers: () => [
    {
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
    },
    {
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
    },
  ],
  get_model_catalogue: () => catalogue,
  get_model_recommendations: () => ({
    policyVersion: 1,
    confidence: "high",
    recommended: recommendation("whisper-small-en", "Whisper Small (EN)", "balanced", 466, [
      "Fits in your 4 GB of graphics memory",
      "Fast enough for live dictation on your RTX 3050",
    ]),
    faster: recommendation("whisper-base-en", "Whisper Base (EN)", "fast", 142, []),
    moreAccurate: recommendation(
      "whisper-large-v3-turbo-q5_0",
      "Whisper Large v3 Turbo (compressed)",
      "quality",
      547,
      [],
    ),
    languageVariant: recommendation("whisper-small", "Whisper Small", "balanced", 466, []),
    suggestOnline: false,
    hardwareWarnings: [],
    infeasible: [],
  }),
  list_installed_models: () => [
    {
      artifactId: "whisper-base-en",
      filePath: "D:\\SayAI\\models\\whisper\\ggml-base.en.bin",
      sizeBytes: 142 * MiB,
      sha256: "x",
      installedAt: ago(60 * 24),
      status: "installed",
      isActive: true,
      benchmark: { rtf: 0.023, backend: "vulkan", loadMs: 2273, measuredAt: ago(60) },
    },
  ],
  get_model_root: () => ({
    current: "D:\\SayAI\\models",
    suggested: "D:\\SayAI\\models",
    freeBytes: 412 * GiB,
  }),
  get_diagnostics: () => ({
    appVersion: "0.1.0",
    activeProviderId: "whisper-local",
    activeModelId: "whisper-small-q5",
    computeDevice: "auto",
    language: "en",
    localOnly: false,
    dataFolder: "C:\\Users\\you\\AppData\\Roaming\\Boop",
    logFolder: "C:\\Users\\you\\AppData\\Local\\SayAI\\logs",
    modelFolder: "D:\\SayAI\\models",
    logLines: ["2026-12-05T10:00:00Z DEBUG perf: stream closed"],
  }),
  open_folder: () => null,
  ollama_status: () => ({ ...ollama }),
  suggest_ai_model: () => ({
    model: "gemma3:4b",
    sizeMb: 3300,
    reason: "Good quality for summaries and clean-up, and your graphics card can run it.",
  }),
  install_ollama: async () => {
    for (let i = 1; i <= 4; i++) {
      await emit("ollama_install_progress", {
        status: "Downloading",
        completed: i * 200 * MiB,
        total: 800 * MiB,
      });
      await new Promise((r) => setTimeout(r, 300));
    }
    ollama.installed = true;
    ollama.running = true;
    return { ...ollama };
  },
  pull_ollama_model: async (a) => {
    for (let i = 1; i <= 4; i++) {
      await emit("ollama_pull_progress", {
        status: "pulling",
        completed: i * 800 * MiB,
        total: 3200 * MiB,
      });
      await new Promise((r) => setTimeout(r, 300));
    }
    ollama.models.push(String(a.name));
    return null;
  },
  get_hardware_profile: () => ({
    scannedAt: ago(5),
    os: { family: "windows", version: known("11", "Windows"), arch: "x86_64" },
    cpu: {
      brand: known("AMD Ryzen 7 5800H", "cpuid"),
      logicalCores: known(16, "OS"),
      physicalCores: known(8, "OS"),
      features: ["avx2"],
    },
    memory: { totalBytes: known(16 * GiB, "OS"), availableBytes: known(7.2 * GiB, "OS") },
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
        dedicatedMemoryBytes: { status: "unknown", reason: "Shares system memory" },
        integrated: true,
        backends: ["vulkan"],
      },
    ],
    disk: { modelRoot: "D:\\SayAI\\models", freeBytes: known(412 * GiB, "OS") },
    runtimeCapabilities: ["cpu", "vulkan"],
    confidence: "high",
  }),
  list_gpus: () => [
    { index: 0, name: "AMD Radeon(TM) Graphics", vramMb: 512 },
    { index: 1, name: "NVIDIA GeForce RTX 3050 Laptop GPU", vramMb: 4096 },
  ],
  list_input_devices: () => [
    { id: "realtek", name: "Microphone Array (Realtek)", isDefault: true },
    { id: "usb", name: "USB Headset", isDefault: false },
  ],
  get_capture_state: () => ({ status: "idle" }),
  list_ai_providers: () => aiProviders.map((p) => ({ ...p })),
  save_ai_provider: (a) => {
    const input = a.input as Record<string, unknown>;
    const prev = aiProviders.find((p) => p.id === input.id);
    const next = { ...(prev ?? OLLAMA_PROVIDER), ...input, isActive: prev?.isActive ?? false };
    if (prev) Object.assign(prev, next);
    else aiProviders.push(next as AiProvider);
    return { ...next };
  },
  select_ai_provider: (a) => {
    for (const p of aiProviders) p.isActive = p.id === a.id;
    return null;
  },
  list_ai_results: () => [
    {
      id: "r1",
      sourceType: "note",
      sourceId: "n1",
      action: "summarize",
      promptTemplate: "summarize@1",
      instructions: null,
      providerId: "ollama",
      modelId: "gpt-oss:20b",
      processingLocation: "local",
      outputText: "- Models page shipped\n- **Next:** settings",
      inputTokens: 40,
      outputTokens: 12,
      createdAt: ago(80),
    },
  ],
  list_ai_models: () => [{ id: "gemma4:12b", displayName: "gemma4:12b" }],
};

export function installMockBackend(): void {
  mockWindows("main");
  mockIPC(
    (cmd, payload) => {
      const handler = responses[cmd];
      if (handler) return handler((payload ?? {}) as Record<string, unknown>);
      // Commands with no preview data (downloads, mic test, capture…) just succeed.
      return null;
    },
    { shouldMockEvents: true },
  );
}
