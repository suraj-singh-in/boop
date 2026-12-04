import { useEffect, useState } from "react";
import { QueryClientProvider } from "@tanstack/react-query";
import { createHashRouter, RouterProvider } from "react-router";
import { createQueryClient } from "@/app/queryClient";
import { routes } from "@/app/routes";
import { NoticeToasts } from "@/app/NoticeToasts";
import { SettingsSync } from "@/app/SettingsSync";
import { useAppStore } from "@/app/store";
import { applyTheme } from "@/app/theme";

/**
 * Hash routing: the Tauri webview serves one index.html, so URLs like /history must
 * not hit the asset server on reload.
 */
const router = createHashRouter(routes);

export function App() {
  const [queryClient] = useState(createQueryClient);
  const theme = useAppStore((s) => s.theme);
  useEffect(() => applyTheme(theme), [theme]);
  return (
    <QueryClientProvider client={queryClient}>
      <SettingsSync />
      <NoticeToasts />
      <RouterProvider router={router} />
    </QueryClientProvider>
  );
}
