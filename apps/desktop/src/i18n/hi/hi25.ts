import type { DeepPartial, Messages } from "../en";

/** Hindi text for: the Hinglish model offer and the Custom words note. */
export const hi25 = {
  hinglish: {
    offerTitle: "हिंग्लिश मॉडल डाउनलोड करें?",
    offerBody:
      "हिंग्लिश के लिए Swift मॉडल ({size}) इस्तेमाल होता है, जो हिंदी-अंग्रेज़ी बोली के लिए बना है। यह रोमन लिपि में लिखता है, जैसे आप चैट में टाइप करते हैं।",
    download: "डाउनलोड करें",
    notNow: "अभी नहीं",
    close: "बंद करें",
    ready: "हिंग्लिश मॉडल तैयार है। Boop हिंग्लिश के लिए इसी का इस्तेमाल करेगा।",
    hint: "Swift मॉडल के साथ हिंग्लिश बेहतर चलती है।",
    hintAction: "डाउनलोड करें",
    customWordsNote: "हिंग्लिश में कस्टम शब्द इस्तेमाल नहीं होते: हिंग्लिश मॉडल बिना संकेतों के सबसे अच्छा चलता है।",
  },
} satisfies DeepPartial<Messages>;
