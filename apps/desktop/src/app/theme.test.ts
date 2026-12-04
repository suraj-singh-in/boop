import { describe, expect, it } from "vitest";
import { applyTheme, effectiveTheme } from "./theme";

describe("theme", () => {
  it("sets and clears data-theme", () => {
    const el = document.createElement("html");
    applyTheme("dark", el);
    expect(el.getAttribute("data-theme")).toBe("dark");
    applyTheme("light", el);
    expect(el.getAttribute("data-theme")).toBe("light");
    applyTheme("system", el);
    expect(el.hasAttribute("data-theme")).toBe(false);
  });

  it("resolves system from the OS preference", () => {
    expect(effectiveTheme("system", true)).toBe("dark");
    expect(effectiveTheme("system", false)).toBe("light");
    expect(effectiveTheme("light", true)).toBe("light");
  });
});
