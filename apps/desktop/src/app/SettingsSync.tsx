import { useEffect } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { SETTINGS_QUERY_KEY } from "@/app/queryKeys";
import { useAppStore } from "@/app/store";
import { getSettings } from "@/lib/ipc/commands";
import { onEvent } from "@/lib/ipc/events";

/**
 * Applies the saved theme at start and follows `settings_changed` (e.g. the tray's
 * Local-only toggle), so every screen sees the same settings. Renders nothing.
 */
export function SettingsSync() {
  const queryClient = useQueryClient();
  const setTheme = useAppStore((s) => s.setTheme);
  useEffect(() => {
    let alive = true;
    getSettings()
      .then((s) => {
        if (!alive) return;
        queryClient.setQueryData(SETTINGS_QUERY_KEY, s);
        setTheme(s.ui.theme);
      })
      .catch(() => undefined);
    const off = onEvent("settings_changed", (s) => {
      queryClient.setQueryData(SETTINGS_QUERY_KEY, s);
      setTheme(s.ui.theme);
    });
    return () => {
      alive = false;
      void off.then((f) => f()).catch(() => undefined);
    };
  }, [queryClient, setTheme]);
  return null;
}
