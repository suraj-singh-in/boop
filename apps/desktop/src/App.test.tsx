import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { App } from "@/App";

vi.mock("@tauri-apps/api/core", async () => {
  const { MOCK_SETTINGS } = await import("@/dev/mockBackend");
  return {
    invoke: (cmd: string) =>
      cmd === "get_settings" ? Promise.resolve(MOCK_SETTINGS) : new Promise(() => undefined),
  };
});
vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => undefined) }));

describe("App", () => {
  it("opens on Home inside the shell with the Boop logo", async () => {
    render(<App />);
    expect(
      await screen.findByRole("heading", { level: 1, name: /^Good (morning|afternoon|evening)$/ }),
    ).toBeInTheDocument();
    expect(screen.getByRole("navigation", { name: "Main" })).toHaveTextContent("Boop");
  });
});
