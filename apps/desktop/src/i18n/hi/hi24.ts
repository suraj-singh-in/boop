import type { DeepPartial, Messages } from "../en";

/** Hindi text for: UI review fixes (badges, Models title, hotkey hints, Ollama state). */
export const hi24 = {
  badge: { local: "इस कंप्यूटर पर", cloud: "क्लाउड · {provider}" },
  models: {
    title: "मॉडल्स",
    rtfFaster: "रियल टाइम से {factor}× तेज़",
    rtfSlower: "रियल टाइम से {factor}× धीमा",
  },
  notes: { searchPlaceholder: "नोट्स खोजें" },
  settings: {
    general: {
      useNotesDefault: "Ctrl+Alt+N पर सेट करें",
      notSet: "सेट नहीं है",
      commandHotkeyHint:
        'इस कुंजी को दबाए रखें और बोलें। टेक्स्ट चुना हो तो यह आपके AI से उसे बदलता है ("make this shorter")। कुछ न चुना हो तो यह कंप्यूटर चलाता है ("open Chrome", "scroll down")।',
      howItWorksHint:
        "दबाकर बोलें: कुंजी दबी रहने तक रिकॉर्ड होता है। दबाकर शुरू करें: दोबारा दबाने तक रिकॉर्ड होता है।",
    },
    ai: { notInstalled: "इंस्टॉल नहीं है", notRunning: "चल नहीं रहा" },
  },
  aiSetup: { nowUsing: "क्लीन-अप और दूसरे AI कामों के लिए {model} इस्तेमाल हो रहा है।" },
  onboarding: {
    model: {
      confidence: "भरोसा: {value}",
      confidenceHigh: "ज़्यादा",
      confidenceMedium: "मध्यम",
      confidenceLow: "कम",
    },
    ai: { skipBody: "आप AI कभी भी सेटिंग्स > AI में सेट कर सकते हैं।" },
  },
} satisfies DeepPartial<Messages>;
