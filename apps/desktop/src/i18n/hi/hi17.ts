import type { DeepPartial, Messages } from "../en";

/** Hindi text for: CPU-only speech engine (Parakeet) labels. */
export const hi17 = {
  models: { runsOnCpu: "CPU पर चलता है" },
  downloadConfirm: {
    runsOn: "चलता है",
    runsOnCpu: "सिर्फ़ CPU पर (ग्राफ़िक्स कार्ड की ज़रूरत नहीं)",
  },
} satisfies DeepPartial<Messages>;
