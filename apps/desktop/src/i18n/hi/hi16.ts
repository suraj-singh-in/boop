import type { DeepPartial, Messages } from "../en";

/** Hindi text for: stop button, open-note setting. */
export const hi16 = {
  overlay: { stopAndInsert: "रोकें और डालें" },
  settings: {
    general: {
      openNoteWhenDone: "तैयार होने पर नोट खोलें",
      openNoteWhenDoneHint:
        "नोट का ट्रांसक्रिप्शन पूरा होने पर SayAI उसे खोल देगा। बंद करने पर नोट सिर्फ़ सहेजा जाएगा।",
    },
  },
} satisfies DeepPartial<Messages>;
