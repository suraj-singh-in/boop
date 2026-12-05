import type { DeepPartial, Messages } from "../en";

/** Hindi text for: command mode (hotkey setting, overlay labels, home tip). */
export const hi20 = {
  settings: {
    general: {
      commandHotkey: "कमांड हॉटकी",
      commandHotkeyHint:
        'इसे दबाए रखें और बोलें। टेक्स्ट चुना हो तो बताएँ उसके साथ क्या करना है ("make this shorter"; आपका AI मॉडल इस्तेमाल होता है)। कुछ न चुना हो तो कंप्यूटर चलाएँ ("open Chrome", "press Enter", "scroll down")। दबाए रखते हुए कोई और कुंजी दबाने से यह रद्द हो जाता है, इसलिए Ctrl शॉर्टकट चलते रहते हैं।',
      turnOffCommandHotkey: "कमांड हॉटकी बंद करें",
      commandHotkeyOff: "कमांड हॉटकी बंद कर दी गई।",
      turnOnCommand: "चालू करें (Ctrl दबाए रखें)",
      commandDefaultSet: "कमांड हॉटकी चालू कर दी गई।",
      turnOff: "बंद करें",
    },
    options: {},
  },
  overlay: {
    commandListening: "कमांड · {time}",
    commandProcessing: "काम चल रहा है…",
    commandDone: "हो गया",
  },
  ai: { command: "कमांड" },
  home: {
    commandTip:
      'कमांड मोड: {hotkey} दबाए रखें और बोलें। टेक्स्ट चुनकर उसे बदलवाएँ, या "open Chrome", "scroll down" जैसा कमांड बोलें।',
  },
} satisfies DeepPartial<Messages>;
