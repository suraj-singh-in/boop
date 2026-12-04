import { keyDisplayName } from "@/components/ui/hotkeyFormat";
import type { HotkeySettings } from "@/lib/ipc/generated/HotkeySettings";

/** "Hold Caps Lock …" / "Press Ctrl + Shift + Space …" for the S5 instruction line. */
export function hotkeyInstruction(s: HotkeySettings): string {
  const keys = s.dictate.split("+").map(keyDisplayName).join(" + ");
  return s.mode === "hold"
    ? `Hold ${keys} and say: "SayAI is ready". Let go when you're done.`
    : `Press ${keys}, say: "SayAI is ready", then press ${keys} again.`;
}
