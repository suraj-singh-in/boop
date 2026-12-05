import type { DeepPartial, Messages } from "../en";

/** Hindi text for: AI set-up (Ollama install, suggested model, API key step). */
export const hi18 = {
  aiSetup: {
    title: "लोकल AI (Ollama)",
    checking: "Ollama की जाँच हो रही है",
    statusError: "Ollama की जाँच नहीं हो सकी",
    notInstalled: "Ollama इंस्टॉल नहीं है। यह AI मॉडल को निजी तौर पर इसी PC पर चलाता है।",
    install: "Ollama इंस्टॉल करें",
    installing: "Ollama इंस्टॉल हो रहा है",
    downloadingInstaller: "Ollama इंस्टॉलर डाउनलोड हो रहा है",
    startingOllama: "Ollama शुरू हो रहा है",
    notRunning: "Ollama इंस्टॉल है पर चल नहीं रहा। उसे शुरू करें, फिर दोबारा जाँचें।",
    checkAgain: "दोबारा जाँचें",
    running: "Ollama चल रहा है।",
    suggestTitle: "इस PC के लिए सुझाव",
    suggestSize: "लगभग {size} डाउनलोड",
    download: "{model} डाउनलोड करें",
    downloading: "{model} डाउनलोड हो रहा है",
    chooseAnother: "कोई दूसरा मॉडल चुनें",
    otherLabel: "मॉडल का नाम",
    otherHint: "उदाहरण: gemma3:4b। नाम ollama.com/library पर देखें।",
    otherInvalid: "सिर्फ़ अक्षर, अंक और . : - _ / का उपयोग करें (अधिकतम 64 वर्ण)।",
    haveIt: "{model} पहले से इस PC पर है।",
    useModel: "{model} इस्तेमाल करें",
    ready: "{model} तैयार है और आपके AI मॉडल के रूप में चुना गया है।",
  },
  onboarding: {
    ai: {
      title: "AI सुविधाएँ",
      description: "सारांश और सफ़ाई के लिए AI मॉडल चाहिए। अभी सेट करें, या छोड़कर बाद में सेटिंग्स में करें।",
      keyTitle: "API कुंजी इस्तेमाल करें",
      keyBody:
        "अपनी कुंजी से Claude जोड़ें। आपका टेक्स्ट उसी सेवा को भेजा जाएगा। कुंजी Windows Credential Manager में रखी जाती है।",
      addKey: "Claude कुंजी जोड़ें",
      keyAdded: "{name} जोड़ा गया।",
      keyAddedHint: "तैयार होने पर सेटिंग्स, AI में इसे डिफ़ॉल्ट बनाएँ।",
      skipTitle: "अभी छोड़ें",
      skipBody: "AI कभी भी सेटिंग्स, AI में सेट किया जा सकता है।",
      skip: "अभी छोड़ें",
    },
  },
} satisfies DeepPartial<Messages>;
