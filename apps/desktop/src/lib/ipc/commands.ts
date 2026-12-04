import { invoke } from "@tauri-apps/api/core";
import type { CatalogueEntry } from "@/lib/ipc/generated/CatalogueEntry";
import type { CaptureMode } from "@/lib/ipc/generated/CaptureMode";
import type { CaptureState } from "@/lib/ipc/generated/CaptureState";
import type { HardwareProfile } from "@/lib/ipc/generated/HardwareProfile";
import type { InputDeviceInfo } from "@/lib/ipc/generated/InputDeviceInfo";
import type { InstalledModel } from "@/lib/ipc/generated/InstalledModel";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";
import type { SecretStatus } from "@/lib/ipc/generated/SecretStatus";
import type { ProcessingLocation } from "@/lib/ipc/generated/ProcessingLocation";
import type { UsageStats } from "@/lib/ipc/generated/UsageStats";
import type { TranscriptDocument } from "@/lib/ipc/generated/TranscriptDocument";
import type { ModelRootInfo } from "@/lib/ipc/generated/ModelRootInfo";
import type { Recommendation } from "@/lib/ipc/generated/Recommendation";
import type { RecommendationRequest } from "@/lib/ipc/generated/RecommendationRequest";
import { SayAIErrorException, toSayAIError } from "@/lib/ipc/errors";

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new SayAIErrorException(toSayAIError(e));
  }
}

export function startCapture(mode: CaptureMode): Promise<{ sessionId: string }> {
  return call("start_capture", { args: { mode } });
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

/** Makes an installed model the one used for transcription. */
export function activateModel(artifactId: string): Promise<void> {
  return call("activate_model", { artifactId });
}

/** Deletes an installed model; refused for the model in use. */
export function deleteModel(artifactId: string): Promise<void> {
  return call("delete_model", { artifactId });
}

// Notes types are defined by hand: the desktop crate has no ts-rs export for them.
/** A saved note (mirrors `NoteRow`). */
export interface Note {
  id: string;
  sessionId: string | null;
  title: string;
  bodyMarkdown: string;
  transcriptId: string | null;
  createdAt: string;
  updatedAt: string;
}

/** One row of the notes list. */
export interface NoteListItem {
  id: string;
  title: string;
  preview: string;
  updatedAt: string;
}

/** Notes, newest-updated first; a non-empty query searches and returns matches by rank. */
export function listNotes(
  query?: string,
  page?: { limit?: number; offset?: number },
): Promise<NoteListItem[]> {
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
export function exportNote(id: string, format: "md" | "txt", path: string): Promise<string> {
  return call("export_note", { id, format, path });
}

/**
 * One history row or search hit. Hand-typed (the desktop crate has no ts-rs): mirrors
 * `HistoryEntry` in `history_commands.rs`. Search hits carry only `transcriptId` and `snippet`.
 */
export interface HistoryEntry {
  transcriptId: string;
  sessionId?: string;
  mode?: CaptureMode;
  startedAt?: string;
  durationMs?: number;
  processingLocation?: ProcessingLocation;
  snippet: string;
}

export type TranscriptExportFormat = "txt" | "md" | "json" | "srt" | "vtt";

/** Empty query lists newest first; otherwise searches transcripts by word prefix. */
export function searchHistory(
  query: string,
  page?: { limit: number; offset: number },
): Promise<HistoryEntry[]> {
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

// Hand-typed mirrors of speech_providers.rs (these types are not ts-rs generated).
export interface SpeechProviderInput {
  /** Omit to create; the backend generates the id. */
  id?: string;
  preset: "openai" | "groq" | "custom";
  displayName: string;
  baseUrl?: string;
  model: string;
  responseFormat?: "verbose_json" | "json";
  timeoutMs?: number;
  /** Write-only. Omit or leave empty to keep the stored key. */
  apiKey?: string;
}

export interface SpeechProviderInfo {
  id: string;
  kind: "whisper_local" | "openai_compatible";
  displayName: string;
  preset: string | null;
  baseUrl: string | null;
  model: string | null;
  location: "local" | "cloud";
  hasKey: boolean;
  /** Masked key such as "sk-…a1b2"; never the key. */
  keyMask: string | null;
  isActive: boolean;
  /** False for an online provider whose cloud disclosure (D1) is still unconfirmed. */
  disclosureAccepted: boolean;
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
