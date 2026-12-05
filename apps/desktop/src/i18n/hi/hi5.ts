import type { DeepPartial, Messages } from "../en";

/** Hindi text for: onboarding. */
export const hi5: DeepPartial<Pick<Messages, "onboarding">> = {
  onboarding: {
    step: "Step {step} of {total}",
    back: "Back",
    continue: "Continue",
    welcome: {
      title: "Welcome to SayAI",
      description: "Hold a key, speak, and your words appear wherever you are typing.",
      intro: "Your voice stays on this computer unless you choose an online provider.",
      localTitle: "On this computer (default)",
      localBody:
        "Speech is turned into text by a model on this PC. Works offline. No account needed.",
      onlineTitle: "Online provider (optional)",
      onlineBody:
        "You can add your own key for a service such as Groq or OpenAI later. Audio is then sent to that service, and SayAI always shows when that happens.",
      getStarted: "Get started",
    },
    mic: {
      title: "Microphone",
      description: "Pick the microphone SayAI should listen to.",
    },
    hardware: {
      title: "Your computer",
      description: "SayAI checked this PC to suggest a model. Nothing was uploaded.",
      scanAgain: "Scan again",
      loadErrorTitle: "Couldn't scan this computer",
      loadErrorBody: "{error} You can continue; SayAI will suggest a small model.",
    },
    model: {
      title: "Choose a model",
      description: "Our suggestion for this computer. You can change it later in Models.",
      skip: "Skip for now",
    },
    try: {
      title: "Try it",
      description: "Your words go wherever you are typing. Here, they appear below.",
      finish: "Finish",
      finishWithout: "Finish without trying",
    },
  },
};
