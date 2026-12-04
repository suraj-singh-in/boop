import { useEffect } from "react";
import { toast } from "@/components/toast/toastStore";
import { onEvent } from "@/lib/ipc/events";

/** Shows backend `notice` events (e.g. "Polish took too long…") as info toasts. */
export function NoticeToasts() {
  useEffect(() => {
    const off = onEvent("notice", (n) => toast.info(n.message));
    return () => void off.then((f) => f()).catch(() => undefined);
  }, []);
  return null;
}
