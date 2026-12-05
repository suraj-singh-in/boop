import type { Messages } from "./en";
import { hi1 } from "./hi/hi1";
import { hi2 } from "./hi/hi2";
import { hi3 } from "./hi/hi3";
import { hi4 } from "./hi/hi4";
import { hi5 } from "./hi/hi5";

/**
 * Hindi interface text, split by screen so each part can be translated on its own (T-116).
 * Same keys as `en.ts`. Keep "SayAI", "Whisper" and key names in English.
 */
export const hi: Messages = { ...hi1, ...hi2, ...hi3, ...hi4, ...hi5 };
