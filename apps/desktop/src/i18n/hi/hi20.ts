import type { DeepPartial, Messages } from "../en";

/** Hindi text for: command mode (hotkey setting, overlay labels, home tip). */
export const hi20 = {
  settings: {
    general: {
      commandHotkey: "कमांड हॉटकी",
      commandHotkeyHint:
        'टेक्स्ट चुनें, इसे दबाए रखें और बोलें कि उसका क्या करना है — जैसे "इसे छोटा करो"। आपके AI मॉडल का उपयोग होता है।',
      turnOffCommandHotkey: "कमांड हॉटकी बंद करें",
      commandHotkeyOff: "कमांड हॉटकी बंद कर दी गई।",
      turnOnCommand: "चालू करें (Ctrl+Alt+Space)",
      commandDefaultSet: "कमांड हॉटकी चालू कर दी गई।",
      turnOff: "बंद करें",
    },
    options: {
      commandHotkeyCombo: "कमांड हॉटकी एक की संयोजन होनी चाहिए, जैसे Ctrl+Alt+Space.",
    },
  },
  overlay: {
    commandListening: "कमांड · {time}",
    commandProcessing: "काम चल रहा है…",
    commandDone: "हो गया",
  },
  ai: { command: "कमांड" },
  home: { commandTip: "कमांड मोड: टेक्स्ट चुनें, {hotkey} दबाए रखें और बताएँ कि क्या करना है।" },
} satisfies DeepPartial<Messages>;
