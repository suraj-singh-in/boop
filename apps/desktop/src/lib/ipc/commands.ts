import { invoke } from "@tauri-apps/api/core";
import type { CatalogueEntry } from "@/lib/ipc/generated/CatalogueEntry";
import type { CaptureMode } from "@/lib/ipc/generated/CaptureMode";
import type { CaptureState } from "@/lib/ipc/generated/CaptureState";
import type { HardwareProfile } from "@/lib/ipc/generated/HardwareProfile";
import type { Diagnostics } from "@/lib/ipc/generated/Diagnostics";
import type { GpuDevice } from "@/lib/ipc/generated/GpuDevice";
import type { InputDeviceInfo } from "@/lib/ipc/generated/InputDeviceInfo";
import type { InstalledBenchmark } from "@/lib/ipc/generated/InstalledBenchmark";
import type { InstalledModel } from "@/lib/ipc/generated/InstalledModel";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";
import type { SecretStatus } from "@/lib/ipc/generated/SecretStatus";
import type { UsageStats } from "@/lib/ipc/generated/UsageStats";
import type { TranscriptDocument } from "@/lib/ipc/generated/TranscriptDocument";
import type { ModelRootInfo } from "@/lib/ipc/generated/ModelRootInfo";
import type { Recommendation } from "@/lib/ipc/generated/Recommendation";
import type { RecommendationRequest } from "@/lib/ipc/generated/RecommendationRequest";
import type { HistoryEntry } from "@/lib/ipc/generated/HistoryEntry";
import type { Note } from "@/lib/ipc/generated/Note";
import type { NoteListItem } from "@/lib/ipc/generated/NoteListItem";
import type { NotesPage } from "@/lib/ipc/generated/NotesPage";
import type { PageArg } from "@/lib/ipc/generated/PageArg";
import type { SpeechProviderInfo } from "@/lib/ipc/generated/SpeechProviderInfo";
import type { SpeechProviderInput } from "@/lib/ipc/generated/SpeechProviderInput";
import type { AiModelInfo } from "@/lib/ipc/generated/AiModelInfo";
import type { AiProviderInfo } from "@/lib/ipc/generated/AiProviderInfo";
import type { AiProviderInput } from "@/lib/ipc/generated/AiProviderInput";
import type { AiResult } from "@/lib/ipc/generated/AiResult";
import type { AiModelSuggestion } from "@/lib/ipc/generated/AiModelSuggestion";
import type { OllamaStatus } from "@/lib/ipc/generated/OllamaStatus";
import type { RunTextActionArgs } from "@/lib/ipc/generated/RunTextActionArgs";
import { SayAIErrorException, toSayAIError } from "@/lib/ipc/errors";

// Generated from sayai-core (ts-rs); re-exported so pages import command types from one place.
export type {
  AiModelInfo,
  AiModelSuggestion,
  OllamaStatus,
  AiProviderInfo,
  AiProviderInput,
  AiResult,
  RunTextActionArgs,
  HistoryEntry,
  Note,
  NoteListItem,
  NotesPage,
  PageArg,
  SpeechProviderInfo,
  SpeechProviderInput,
};

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new SayAIErrorException(toSayAIError(e));
  }
}

/** Starts recording. A note recording with `noteId` is saved into that note. */
export function startCapture(mode: CaptureMode, noteId?: string): Promise<{ sessionId: string }> {
  return call("start_capture", { args: noteId ? { mode, noteId } : { mode } });
}

export function stopCapture(): Promise<void> {
  return call("stop_capture");
}

export function cancelCapture(): Promise<void> {
  return call("cancel_capture");
}

export function getCaptureState(): Promise<CaptureState> {
  return call("get_capture_state");
}

export function listInputDevices(): Promise<InputDeviceInfo[]> {
  return call("list_input_devices");
}

/** `null` follows the OS default microphone. */
export function setInputDevice(deviceId: string | null): Promise<void> {
  return call("set_input_device", { deviceId });
}

/** Streams `audio_level` events from the selected microphone; nothing is recorded. */
export function startMicTest(): Promise<void> {
  return call("start_mic_test");
}

export function stopMicTest(): Promise<void> {
  return call("stop_mic_test");
}

/** Cached hardware profile ("Your computer"); scans on first call. */
export function getHardwareProfile(): Promise<HardwareProfile> {
  return call("get_hardware_profile");
}

/** "Scan again": re-probes and refreshes the cache. */
export function rescanHardware(): Promise<HardwareProfile> {
  return call("rescan_hardware");
}

/** Recommended models for this computer (hardware profile + catalogue + benchmarks). */
export function getModelRecommendations(request: RecommendationRequest): Promise<Recommendation> {
  return call("get_model_recommendations", { request });
}

/** The shipped model catalogue as the UI shows it. */
export function getModelCatalogue(): Promise<CatalogueEntry[]> {
  return call("get_model_catalogue");
}

/** Current and suggested model folder, with free space where models go now. */
export function getModelRoot(): Promise<ModelRootInfo> {
  return call("get_model_root");
}

/** Use another folder for future downloads (checked: absolute, a folder, writable). */
export function setModelRoot(path: string): Promise<ModelRootInfo> {
  return call("set_model_root", { path });
}

/** Opens the current model folder in File Explorer. */
/** A session's kept recording as WAV bytes; empty when none was kept (T-105). */
export function getSessionAudio(sessionId: string): Promise<ArrayBuffer> {
  return call<ArrayBuffer>("get_session_audio", { sessionId });
}

/** Transcribes an audio file into a new note; resolves to the note id (T-106). */
export function importAudio(path: string): Promise<string> {
  return call<string>("import_audio", { path });
}

/** Stops the running import. */
export function cancelImport(): Promise<void> {
  return call("cancel_import");
}

/** A newer signed release (T-117). */
export interface UpdateInfo {
  version: string;
  currentVersion: string;
  notes?: string | null;
}

/** null when SayAI is up to date; rejects when updates aren't set up in this build. */
export function checkForUpdate(): Promise<UpdateInfo | null> {
  return call<UpdateInfo | null>("check_for_update");
}

/** Downloads, verifies, installs and restarts. */
export function installUpdate(): Promise<void> {
  return call("install_update");
}

/** Plays a cue sound with the saved volume (Settings › Audio, T-104). */
export function previewCue(cue: "start" | "stop" | "error"): Promise<void> {
  return call("preview_cue", { cue });
}

/** Debug panel data: versions, speech setup, folders, filtered log lines (no user text). */
export function getDiagnostics(): Promise<Diagnostics> {
  return call("get_diagnostics");
}

export type DiagnosticsFolder = "data" | "logs" | "models";

/** Opens one of SayAI's own folders in File Explorer. */
export function openFolder(kind: DiagnosticsFolder): Promise<void> {
  return call("open_folder", { kind });
}

export function openModelFolder(): Promise<void> {
  return call("open_model_folder");
}

/** Starts a model download into the model folder; returns the job id. Watch events. */
export function downloadModel(artifactId: string): Promise<string> {
  return call("download_model", { artifactId });
}

/** Cancels the running download (or the given job). */
export function cancelModelDownload(jobId?: string): Promise<void> {
  return call("cancel_model_download", { jobId: jobId ?? null });
}

export function listInstalledModels(): Promise<InstalledModel[]> {
  return call("list_installed_models");
}

/** Times an installed model on the bundled 10 s clip and stores the result. */
export function runBenchmark(artifactId: string): Promise<InstalledBenchmark> {
  return call("run_benchmark", { artifactId });
}

/** Makes an installed model the one used for transcription. */
export function activateModel(artifactId: string): Promise<void> {
  return call("activate_model", { artifactId });
}

/** Deletes an installed model; refused for the model in use. */
export function deleteModel(artifactId: string): Promise<void> {
  return call("delete_model", { artifactId });
}

/** Notes, newest-updated first; a non-empty query searches and returns matches by rank. */
export function listNotes(query?: string, page?: NotesPage): Promise<NoteListItem[]> {
  return call("list_notes", { query: query ?? null, page: page ?? null });
}

export function getNote(id: string): Promise<Note> {
  return call("get_note", { id });
}

/** An empty title becomes "Untitled note"; titles over 200 characters are refused. */
export function createNote(
  title: string,
  bodyMarkdown: string,
  sessionId?: string,
  transcriptId?: string,
): Promise<Note> {
  return call("create_note", {
    title,
    bodyMarkdown,
    sessionId: sessionId ?? null,
    transcriptId: transcriptId ?? null,
  });
}

export function updateNote(id: string, title: string, bodyMarkdown: string): Promise<Note> {
  return call("update_note", { id, title, bodyMarkdown });
}

export function deleteNote(id: string): Promise<void> {
  return call("delete_note", { id });
}

/** Writes the note to an absolute `.md` or `.txt` path; resolves to the path written. */
/** Writes the note (transcript, typed notes, AI results) to `path`. `aiResultIds` limits
 * which AI results are included; omit for all. */
export function exportNote(
  id: string,
  format: "md" | "txt",
  path: string,
  aiResultIds?: string[],
): Promise<string> {
  return call("export_note", { id, format, path, aiResultIds: aiResultIds ?? null });
}

export type TranscriptExportFormat = "txt" | "md" | "json" | "srt" | "vtt";

/** Empty query lists newest first; otherwise searches transcripts by word prefix. */
export function searchHistory(query: string, page?: PageArg): Promise<HistoryEntry[]> {
  return call("search_history", { query, page: page ?? null });
}

/** Home totals: dictations started at or after `since` (ISO 8601 UTC) and all notes. */
export function getUsageStats(since: string): Promise<UsageStats> {
  return call("get_usage_stats", { since });
}

export function getTranscript(transcriptId: string): Promise<TranscriptDocument> {
  return call("get_transcript", { transcriptId });
}

/** `null` or blank text clears the edit. */
export function updateTranscriptText(
  transcriptId: string,
  editedText: string | null,
): Promise<void> {
  return call("update_transcript_text", { transcriptId, editedText });
}

/** Deletes the transcript's whole session. */
export function deleteTranscript(transcriptId: string): Promise<void> {
  return call("delete_transcript", { transcriptId });
}

/** Deletes all capture history (every mode); notes are kept. Returns sessions removed. */
export function deleteAllHistory(): Promise<number> {
  return call("delete_all_history");
}

/** Writes the export to an absolute path from a save dialog; returns the written path. */
export function exportTranscript(
  transcriptId: string,
  format: TranscriptExportFormat,
  path: string,
): Promise<string> {
  return call("export_transcript", { transcriptId, format, path });
}

export function getSettings(): Promise<AppSettings> {
  return call("get_settings");
}

/** Validates and saves; re-registers the hotkey if it changed (old one kept on failure). */
export function updateSettings(next: AppSettings): Promise<AppSettings> {
  return call("update_settings", { next });
}

/**
 * Stores an API key in Windows Credential Manager and returns only its mask
 * (e.g. "sk-ant-…a1b2"). Never keep the key in UI state after calling this.
 */
export function setSecret(secretRef: string, value: string): Promise<string> {
  return call("set_secret", { secretRef, value });
}

export function hasSecret(secretRef: string): Promise<SecretStatus> {
  return call("has_secret", { secretRef });
}

export function deleteSecret(secretRef: string): Promise<void> {
  return call("delete_secret", { secretRef });
}

export function listSpeechProviders(): Promise<SpeechProviderInfo[]> {
  return call("list_speech_providers");
}

/** The key is sent once to the backend vault; do not keep it in UI state afterwards. */
export function saveSpeechProvider(input: SpeechProviderInput): Promise<SpeechProviderInfo> {
  return call("save_speech_provider", { input });
}

export function deleteSpeechProvider(id: string): Promise<void> {
  return call("delete_speech_provider", { id });
}

/** "Test connection": resolves when the provider answers; rejects with a SayAIError. */
export function testSpeechProvider(id: string): Promise<void> {
  return call("test_speech_provider", { id });
}

export function selectSpeechProvider(id: string): Promise<void> {
  return call("select_speech_provider", { id });
}

/** Records the user's confirmation of the cloud disclosure dialog for this provider. */
export function acceptProviderDisclosure(id: string): Promise<void> {
  return call("accept_provider_disclosure", { id });
}

/** Notes: stop capturing until resumed; nothing is recorded while paused. */
export function pauseCapture(): Promise<void> {
  return call("pause_capture");
}

export function resumeCapture(): Promise<void> {
  return call("resume_capture");
}

// AI providers and actions (T-084). Keys go to the vault and never come back.
export function listAiProviders(): Promise<AiProviderInfo[]> {
  return call("list_ai_providers");
}

/** The key is sent once to the backend vault; do not keep it in UI state afterwards. */
export function saveAiProvider(input: AiProviderInput): Promise<AiProviderInfo> {
  return call("save_ai_provider", { input });
}

export function deleteAiProvider(id: string): Promise<void> {
  return call("delete_ai_provider", { id });
}

/** Records the user's OK on the online-provider disclosure (D1). */
export function acceptAiDisclosure(id: string): Promise<void> {
  return call("accept_ai_disclosure", { id });
}

export function selectAiProvider(id: string): Promise<void> {
  return call("select_ai_provider", { id });
}

/** Lists the provider's models; sends no user text. */
export function testAiProvider(id: string): Promise<void> {
  return call("test_ai_provider", { id });
}

export function listAiModels(id: string): Promise<AiModelInfo[]> {
  return call("list_ai_models", { id });
}

// Ollama set-up (installer download and model pull report ollama_*_progress events).
export function ollamaStatus(): Promise<OllamaStatus> {
  return call("ollama_status");
}

export function installOllama(): Promise<OllamaStatus> {
  return call("install_ollama");
}

export function pullOllamaModel(name: string): Promise<void> {
  return call("pull_ollama_model", { name });
}

/** A small model that fits this computer's memory and graphics card. */
export function suggestAiModel(): Promise<AiModelSuggestion> {
  return call("suggest_ai_model");
}

/** Starts an action; output arrives as ai_delta, then ai_completed or ai_failed. */
export function runTextAction(args: RunTextActionArgs): Promise<string> {
  return call("run_text_action", { args });
}

export function cancelTextAction(requestId: string): Promise<boolean> {
  return call("cancel_text_action", { requestId });
}

export function listAiResults(
  sourceType: "transcript" | "note",
  sourceId: string,
): Promise<AiResult[]> {
  return call("list_ai_results", { sourceType, sourceId });
}

/** GPUs the speech engine can use, in the engine's own index order ("Processor" picker). */
export function listGpus(): Promise<GpuDevice[]> {
  return call("list_gpus");
}
