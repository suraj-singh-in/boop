import type { Language } from "@/i18n";

/**
 * Hindi for the English sentences the Rust side builds itself: model recommendation
 * reasons and warnings (crates/sayai-core/src/recommend.rs) and Ollama model
 * suggestions (crates/sayai-core/src/ollama.rs). Each rule matches one Rust template and
 * keeps its values (sizes, GPU names, languages). Text no rule knows stays as it is, so a
 * new Rust sentence shows in English until a rule is added here.
 */
type Rule = [RegExp, (m: RegExpMatchArray) => string];

const HI: Rule[] = [
  [/^Supports English and (\d+) other languages$/, (m) => `अंग्रेज़ी और ${m[1]} अन्य भाषाएँ समझता है`],
  [/^Optimised for English$/, () => "अंग्रेज़ी के लिए अनुकूलित"],
  [/^Fits comfortably in your (.+) of RAM$/, (m) => `आपकी ${m[1]} RAM में आराम से चलता है`],
  [
    /^Your (.+) \((.+)\) can run it with (.+)$/,
    (m) => `आपका ${m[1]} (${m[2]}) इसे ${m[3]} से चला सकता है`,
  ],
  [
    /^Measured about ([\d.]+)x real time on this computer$/,
    (m) => `इस कंप्यूटर पर मापी गई गति: लगभग ${m[1]}x रियल टाइम`,
  ],
  [
    /^Runs on your processor, faster and more accurate than Whisper base or small$/,
    () => "आपके प्रोसेसर पर चलता है, Whisper base या small से तेज़ और ज़्यादा सटीक",
  ],
  [
    /^Needs about (.+) of free disk space; only (.+) is free\.$/,
    (m) => `लगभग ${m[1]} खाली डिस्क जगह चाहिए; सिर्फ़ ${m[2]} खाली है।`,
  ],
  [/^Free disk space could not be detected\.$/, () => "खाली डिस्क जगह का पता नहीं चल सका।"],
  [
    /^Needs about (.+) of working memory; this computer has (.+) of RAM\.$/,
    (m) => `लगभग ${m[1]} मेमोरी चाहिए; इस कंप्यूटर में ${m[2]} RAM है।`,
  ],
  [
    /^Needs about (.+) of memory, more than the roughly (.+) that can be used comfortably\.$/,
    (m) => `लगभग ${m[1]} मेमोरी चाहिए, जो आराम से इस्तेमाल हो सकने वाली लगभग ${m[2]} से ज़्यादा है।`,
  ],
  [
    /^(?:Total memory \(RAM\)|RAM) could not be detected — memory fit is not verified\.$/,
    () => "RAM का पता नहीं चल सका — मेमोरी की जाँच नहीं हो पाई।",
  ],
  [
    /^Available memory could not be detected — estimate uses total RAM only\.$/,
    () => "उपलब्ध मेमोरी का पता नहीं चल सका — अनुमान सिर्फ़ कुल RAM पर आधारित है।",
  ],
  [
    /^Needs about (.+) of GPU memory but (.+) has (.+) — it will run on CPU\.$/,
    (m) => `लगभग ${m[1]} GPU मेमोरी चाहिए, लेकिन ${m[2]} में ${m[3]} है — यह CPU पर चलेगा।`,
  ],
  [
    /^GPU memory could not be detected — estimate assumes CPU\.$/,
    () => "GPU मेमोरी का पता नहीं चल सका — अनुमान CPU मानकर है।",
  ],
  [
    /^GPU memory for (.+) could not be detected — estimate assumes CPU\.$/,
    (m) => `${m[1]} की GPU मेमोरी का पता नहीं चल सका — अनुमान CPU मानकर है।`,
  ],
  [/^Will run on CPU and may be slow\.$/, () => "CPU पर चलेगा और धीमा हो सकता है।"],
  [/^Not available for (.+)\.$/, (m) => `${m[1]} के लिए उपलब्ध नहीं।`],
  [/^Does not support English\.$/, () => "अंग्रेज़ी नहीं समझता।"],
  [/^It does not support '(.+)'\.$/, (m) => `'${m[1]}' भाषा नहीं समझता।`],
  [
    /^English-only model; it cannot transcribe '(.+)'\.$/,
    (m) => `सिर्फ़ अंग्रेज़ी का मॉडल; यह '${m[1]}' नहीं लिख सकता।`,
  ],
  [
    /^Your computer may be slow with local models\. You can use an online provider instead\.$/,
    () => "आपके कंप्यूटर पर लोकल मॉडल धीमे हो सकते हैं। आप इसकी जगह ऑनलाइन प्रोवाइडर इस्तेमाल कर सकते हैं।",
  ],
  // Ollama model suggestions.
  [
    /^Your PC has plenty of memory and a strong graphics card, so a larger model will run quickly\.$/,
    () => "आपके PC में भरपूर मेमोरी और मज़बूत ग्राफ़िक्स कार्ड है, इसलिए बड़ा मॉडल भी तेज़ी से चलेगा।",
  ],
  [
    /^Good quality for summaries and clean-up, and your graphics card can run it\.$/,
    () => "सारांश और सफ़ाई के लिए अच्छी गुणवत्ता, और आपका ग्राफ़िक्स कार्ड इसे चला सकता है।",
  ],
  [
    /^A compact model that runs well on the processor alone\.$/,
    () => "एक छोटा मॉडल जो सिर्फ़ प्रोसेसर पर भी अच्छा चलता है।",
  ],
  [
    /^A very small model that fits comfortably in this PC's memory\.$/,
    () => "एक बहुत छोटा मॉडल जो इस PC की मेमोरी में आराम से आ जाता है।",
  ],
];

/** The backend's English sentence in the app language (unchanged when unknown). */
export function backendText(text: string, lang: Language): string {
  if (lang !== "hi") return text;
  for (const [re, render] of HI) {
    const m = text.match(re);
    if (m) return render(m);
  }
  return text;
}
