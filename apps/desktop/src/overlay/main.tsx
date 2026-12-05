import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { Overlay } from "./Overlay";
import "@/styles/index.css";
import "./overlay.css";

async function start() {
  // Browser preview with sample data (pnpm dev); the desktop app always talks to Rust.
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
    const { installMockBackend } = await import("@/dev/mockBackend");
    installMockBackend();
  }
  const root = document.getElementById("root");
  if (root) {
    createRoot(root).render(
      <StrictMode>
        <Overlay />
      </StrictMode>,
    );
  }
}

void start();
