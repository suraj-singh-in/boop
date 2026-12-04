import { getAllWebviewWindows } from "@tauri-apps/api/webviewWindow";

/** Show and focus the main window. Silent on failure (the overlay has no place to report it). */
export async function openMainWindow(): Promise<void> {
  try {
    const main = (await getAllWebviewWindows()).find((w) => w.label === "main");
    if (!main) return;
    await main.show();
    await main.setFocus();
  } catch {
    // Window may be unavailable; nothing useful to do.
  }
}
