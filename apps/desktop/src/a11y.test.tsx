/**
 * Accessibility pass (T-092): renders every screen with sample data and checks rules
 * axe would flag most often, using only Testing Library (no extra dependency):
 * named controls, labelled fields, image text, unique ids, one h1, heading order.
 * Run with `pnpm -C apps/desktop test --run a11y`.
 */
import { QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { createQueryClient } from "@/app/queryClient";
import { routes } from "@/app/routes";
import { installMockBackend } from "@/dev/mockBackend";

const PAGES = [
  "/",
  "/history",
  "/history/t1",
  "/notes",
  "/notes/n1",
  "/models",
  "/settings/general",
  "/settings/audio",
  "/settings/speech",
  "/settings/ai",
  "/settings/privacy",
  "/onboarding/welcome",
  "/onboarding/mic",
  "/onboarding/hardware",
  "/onboarding/model",
  "/onboarding/ai",
  "/onboarding/try",
];

/** Roles whose elements must have an accessible name (WCAG 4.1.2). */
const NAMED_ROLES = [
  "button",
  "link",
  "textbox",
  "searchbox",
  "combobox",
  "checkbox",
  "switch",
  "radio",
  "meter",
  "progressbar",
  "img",
  "dialog",
  "table",
  "navigation",
] as const;

function describeEl(el: Element): string {
  return el.outerHTML.slice(0, 160);
}

/** Every problem found on the current page. */
function violations(container: HTMLElement): string[] {
  const out: string[] = [];
  for (const role of NAMED_ROLES) {
    for (const el of screen.queryAllByRole(role, { name: (n) => n.trim() === "" })) {
      out.push(`${role} without a name: ${describeEl(el)}`);
    }
  }
  for (const img of container.querySelectorAll("img")) {
    if (!img.hasAttribute("alt") && img.getAttribute("aria-hidden") !== "true") {
      out.push(`img without alt: ${describeEl(img)}`);
    }
  }
  const ids = [...container.querySelectorAll("[id]")].map((e) => e.id);
  for (const id of new Set(ids.filter((id, i) => ids.indexOf(id) !== i))) {
    out.push(`duplicate id: ${id}`);
  }
  // Repeated rows: a button's name must say which row it acts on ("Delete" ×5 is useless
  // to a screen reader).
  const seen = new Map<string, Element>();
  for (const b of container.querySelectorAll("tr button, li button")) {
    const row = b.closest("tr, li");
    const name = (b.getAttribute("aria-label") ?? b.textContent ?? "").trim();
    const first = seen.get(name);
    if (first && first !== row) out.push(`same button name in several rows: "${name}"`);
    else seen.set(name, row as Element);
  }
  const h1 = container.querySelectorAll("h1");
  if (h1.length !== 1) out.push(`expected one h1, found ${h1.length}`);
  let prev = 0;
  for (const h of container.querySelectorAll("h1,h2,h3,h4,h5,h6")) {
    const level = Number(h.tagName[1]);
    if (prev && level > prev + 1)
      out.push(`heading jumps from h${prev} to h${level}: "${h.textContent}"`);
    prev = level;
  }
  for (const f of container.querySelectorAll("input:not([type=hidden]),select,textarea")) {
    const labelled =
      f.getAttribute("aria-label") ||
      f.getAttribute("aria-labelledby") ||
      (f.id && container.querySelector(`label[for="${f.id}"]`)) ||
      f.closest("label");
    if (!labelled) out.push(`field without a label: ${describeEl(f)}`);
  }
  return out;
}

async function renderPage(path: string) {
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  const view = render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
  // Wait until loading placeholders are gone.
  await waitFor(() => expect(view.container.querySelector('[aria-busy="true"]')).toBeNull(), {
    timeout: 3000,
  });
  return view;
}

describe("a11y: every screen", () => {
  beforeAll(() => {
    installMockBackend();
    Object.defineProperty(window, "matchMedia", {
      configurable: true,
      value: () => ({
        matches: false,
        addEventListener: () => undefined,
        removeEventListener: () => undefined,
      }),
    });
  });
  afterEach(() => cleanup());

  it.each(PAGES)("%s has no a11y violations", async (path) => {
    const { container } = await renderPage(path);
    expect(violations(container)).toEqual([]);
  });
});
