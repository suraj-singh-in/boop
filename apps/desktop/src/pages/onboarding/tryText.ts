import { keyDisplayName } from "@/components/ui/hotkeyFormat";
import { translate, type Language } from "@/i18n";
import type { HotkeySettings } from "@/lib/ipc/generated/HotkeySettings";

/** "Hold Caps Lock …" / "Press Ctrl + Shift + Space …" for the S5 instruction line. */
export function hotkeyInstruction(s: HotkeySettings, lang: Language = "en"): string {
  const keys = s.dictate.split("+").map(keyDisplayName).join(" + ");
  return translate(
    lang,
    s.mode === "hold" ? "onboarding.try.holdInstruction" : "onboarding.try.toggleInstruction",
    { keys },
  );
}
