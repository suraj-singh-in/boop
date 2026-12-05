import { useEffect } from "react";
import { toast } from "@/components/toast/toastStore";
import { onEvent } from "@/lib/ipc/events";

/** Shows backend `notice` events (e.g. "Polish took too long…") as info toasts. */
export function NoticeToasts() {
  useEffect(() => {
    const off = onEvent("notice", (n) => toast.info(n.message));
    // T-117: a newer signed release was found at start-up.
    const offUpdate = onEvent("update_available", (u) =>
      toast.info(`SayAI ${u.version} is available. Install it in Settings › General.`),
    );
    return () => {
      void off.then((f) => f()).catch(() => undefined);
      void offUpdate.then((f) => f()).catch(() => undefined);
    };
  }, []);
  return null;
}
