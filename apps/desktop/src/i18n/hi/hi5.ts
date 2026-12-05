import type { DeepPartial, Messages } from "../en";

/** Hindi text for: onboarding. */
export const hi5: DeepPartial<Pick<Messages, "onboarding">> = {
  onboarding: {
    step: "{total} में से स्टेप {step}",
    back: "पीछे",
    continue: "जारी रखें",
    welcome: {
      title: "SayAI में आपका स्वागत है",
      description: "एक की (key) दबाकर रखें, बोलें, और आपके शब्द वहां दिखाई देंगे जहां आप टाइप कर रहे हैं।",
      intro: "जब तक आप ऑनलाइन प्रोवाइडर नहीं चुनते, आपकी आवाज़ इसी कंप्यूटर पर रहती है।",
      localTitle: "इस कंप्यूटर पर (डिफ़ॉल्ट)",
      localBody:
        "आवाज़ को इस PC पर एक मॉडल द्वारा टेक्स्ट में बदला जाता है। यह ऑफलाइन काम करता है। किसी अकाउंट की ज़रूरत नहीं है।",
      onlineTitle: "ऑनलाइन प्रोवाइडर (वैकल्पिक)",
      onlineBody:
        "आप बाद में Groq या OpenAI जैसी सर्विस के लिए अपनी खुद की की (key) जोड़ सकते हैं। तब आवाज़ उस सर्विस को भेजी जाएगी, और SayAI हमेशा दिखाएगा कि ऐसा हो रहा है।",
      getStarted: "शुरू करें",
    },
    mic: {
      title: "माइक्रोफ़ोन",
      description: "वह माइक्रोफ़ोन चुनें जिसे SayAI को सुनना चाहिए।",
    },
    hardware: {
      title: "आपका कंप्यूटर",
      description: "SayAI ने मॉडल सुझाने के लिए इस PC की जाँच की। कुछ भी अपलोड नहीं किया गया।",
      scanAgain: "फिर से स्कैन करें",
      loadErrorTitle: "इस कंप्यूटर को स्कैन नहीं किया जा सका",
      loadErrorBody: "{error} आप जारी रख सकते हैं; SayAI एक छोटा मॉडल सुझाएगा।",
    },
    model: {
      title: "मॉडल चुनें",
      description: "इस कंप्यूटर के लिए हमारा सुझाव। आप इसे बाद में Models में बदल सकते हैं।",
      skip: "अभी के लिए छोड़ें",
    },
    try: {
      title: "इसे आज़माएं",
      description: "आपके शब्द वहां जाएंगे जहां आप टाइप कर रहे हैं। यहाँ, वे नीचे दिखाई देंगे।",
      finish: "पूरा करें",
      finishWithout: "बिना आज़माए पूरा करें",
    },
  },
};
