import type { Theme } from "@/lib/ipc/generated/Theme";

/**
 * Applies a theme by setting `data-theme` on <html>. "system" removes the attribute so
 * tokens.css follows `prefers-color-scheme`; "light"/"dark" force one palette.
 */
export function applyTheme(theme: Theme, root: HTMLElement = document.documentElement): void {
  if (theme === "system") {
    root.removeAttribute("data-theme");
  } else {
    root.setAttribute("data-theme", theme);
  }
}

/** The palette actually shown (resolves "system" with the OS setting). */
export function effectiveTheme(theme: Theme, prefersDark: boolean): "light" | "dark" {
  if (theme === "system") return prefersDark ? "dark" : "light";
  return theme;
}
