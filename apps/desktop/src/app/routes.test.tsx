import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { describe, expect, it, vi } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import { routes } from "@/app/routes";

// Pages talk to the backend; here every command stays pending and events never fire.
vi.mock("@tauri-apps/api/core", () => ({ invoke: () => new Promise(() => undefined) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => undefined) }));

function renderAt(path: string) {
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
  return router;
}

describe("routes (UI_SPEC §2)", () => {
  it.each([
    ["/history", "History"],
    ["/notes", "Notes"],
    ["/models", "Models"],
    ["/settings/general", "General"],
    ["/settings/audio", "Audio"],
    ["/settings/speech", "Speech providers"],
    ["/settings/ai", "AI"],
    ["/settings/privacy", "Privacy"],
    ["/onboarding/welcome", "Welcome to SayAI"],
    ["/onboarding/mic", "Microphone"],
    ["/onboarding/hardware", "Your computer"],
    ["/onboarding/model", "Choose a model"],
    ["/onboarding/ai", "AI features"],
    ["/onboarding/try", "Try it"],
  ])("%s shows %s", (path, title) => {
    renderAt(path);
    expect(screen.getByRole("heading", { level: 1, name: title })).toBeInTheDocument();
  });

  it("/ shows Home with a greeting", () => {
    renderAt("/");
    expect(
      screen.getByRole("heading", { level: 1, name: /^Good (morning|afternoon|evening)$/ }),
    ).toBeInTheDocument();
  });

  it.each(["/history/abc", "/notes/n1"])("%s opens its detail page (loading)", (path) => {
    renderAt(path);
    expect(document.querySelector('[aria-busy="true"]')).not.toBeNull();
  });

  it("redirects /settings to General and unknown paths home", () => {
    const r1 = renderAt("/settings");
    expect(r1.state.location.pathname).toBe("/settings/general");
  });

  it("unknown paths go home", () => {
    const r = renderAt("/nope");
    expect(r.state.location.pathname).toBe("/");
  });

  it("onboarding has no sidebar; the main app does", () => {
    renderAt("/onboarding/welcome");
    expect(screen.queryByRole("navigation", { name: "Main" })).not.toBeInTheDocument();
  });

  it("marks the active nav item, including child routes", () => {
    renderAt("/history/abc");
    const nav = screen.getByRole("navigation", { name: "Main" });
    expect(nav.querySelector('[aria-current="page"]')).toHaveTextContent("History");
  });

  it("Home is only active on /", () => {
    renderAt("/notes");
    const link = screen.getByRole("link", { name: "Home" });
    expect(link).not.toHaveAttribute("aria-current");
  });
});
