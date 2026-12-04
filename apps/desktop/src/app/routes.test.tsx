import { render, screen } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { describe, expect, it } from "vitest";
import { routes } from "@/app/routes";

function renderAt(path: string) {
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  render(<RouterProvider router={router} />);
  return router;
}

describe("routes (UI_SPEC §2)", () => {
  it.each([
    ["/", "Home"],
    ["/history", "History"],
    ["/history/abc", "Transcript"],
    ["/notes", "Notes"],
    ["/notes/n1", "Note"],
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
    ["/onboarding/try", "Try it"],
  ])("%s shows %s", (path, title) => {
    renderAt(path);
    expect(screen.getByRole("heading", { level: 1, name: title })).toBeInTheDocument();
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
