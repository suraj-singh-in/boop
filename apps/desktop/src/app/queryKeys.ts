/** react-query keys shared by more than one screen. Prefixes: invalidating a key also
 * refreshes every longer key that starts with it. */
export const SETTINGS_QUERY_KEY = ["settings"] as const;
export const HISTORY_KEY = ["history"] as const;
export const USAGE_STATS_KEY = ["usage-stats"] as const;
export const SPEECH_PROVIDERS_KEY = ["speech-providers"] as const;
export const AI_PROVIDERS_KEY = ["ai-providers"] as const;
export const GPUS_KEY = ["gpus"] as const;
export const OLLAMA_STATUS_KEY = ["ollama-status"] as const;
