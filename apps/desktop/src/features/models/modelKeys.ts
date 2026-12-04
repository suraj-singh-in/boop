/** react-query keys for model data shared by onboarding (S4) and the Models page (S11). */
export const MODEL_KEYS = {
  recommendations: ["model-recommendations", "balanced"],
  catalogue: ["model-catalogue"],
  root: ["model-root"],
  installed: ["installed-models"],
} as const;
