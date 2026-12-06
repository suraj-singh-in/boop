import type { Messages } from "./en";
import { mergeDeep } from "./mergeDeep";
import { hi1 } from "./hi/hi1";
import { hi2 } from "./hi/hi2";
import { hi3 } from "./hi/hi3";
import { hi4 } from "./hi/hi4";
import { hi5 } from "./hi/hi5";
import { hi6 } from "./hi/hi6";
import { hi7 } from "./hi/hi7";
import { hi8 } from "./hi/hi8";
import { hi9 } from "./hi/hi9";
import { hi10 } from "./hi/hi10";
import { hi11 } from "./hi/hi11";
import { hi12 } from "./hi/hi12";
import { hi13 } from "./hi/hi13";
import { hi14 } from "./hi/hi14";
import { hi15 } from "./hi/hi15";
import { hi16 } from "./hi/hi16";
import { hi17 } from "./hi/hi17";
import { hi18 } from "./hi/hi18";
import { hi19 } from "./hi/hi19";
import { hi20 } from "./hi/hi20";
import { hi21 } from "./hi/hi21";
import { hi22 } from "./hi/hi22";
import { hi23 } from "./hi/hi23";
import { hi24 } from "./hi/hi24";
import { hi25 } from "./hi/hi25";

/**
 * Hindi interface text, split by screen so each part can be translated on its own (T-116).
 * Same keys as `en.ts`; parts may share a top-level group, so they are merged deeply.
 * Keep "Boop", "Whisper" and key names in English.
 */
export const hi = mergeDeep(
  hi1,
  hi2,
  hi3,
  hi4,
  hi5,
  hi6,
  hi7,
  hi8,
  hi9,
  hi10,
  hi11,
  hi12,
  hi13,
  hi14,
  hi15,
  hi16,
  hi17,
  hi18,
  hi19,
  hi20,
  hi21,
  hi22,
  hi23,
  hi24,
  hi25,
) as Messages;
