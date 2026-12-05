import { beforeEach, describe, expect, it } from "vitest";
import { useAppStore } from "@/app/store";
import { en } from "./en";
import { hi } from "./hi";
import { toLanguage, translate, type DottedKey } from "./index";

/** All leaf paths of a message tree, e.g. "nav.home". */
function leafPaths(node: unknown, prefix = ""): string[] {
  if (typeof node === "string") return [prefix];
  if (typeof node !== "object" || node === null) return [];
  return Object.entries(node).flatMap(([k, v]) => leafPaths(v, prefix ? `${prefix}.${k}` : k));
}

describe("translate", () => {
  it("returns the English text", () => {
    expect(translate("en", "nav.home")).toBe("Home");
  });

  it("returns the Hindi text when one exists", () => {
    expect(translate("hi", "nav.home")).toBe("होम");
  });

  it("fills {name} placeholders with strings and numbers", () => {
    expect(translate("en", "onboarding.step", { step: 2, total: 5 })).toBe("Step 2 of 5");
    expect(translate("en", "nav.holdToDictate", { hotkey: "Caps Lock" })).toBe(
      "Hold Caps Lock to dictate",
    );
  });

  it("leaves unknown placeholders as written", () => {
    expect(translate("en", "nav.holdToDictate")).toBe("Hold {hotkey} to dictate");
    expect(translate("en", "nav.holdToDictate", { other: "x" })).toBe("Hold {hotkey} to dictate");
  });

  it("falls back to English for a key missing in Hindi", () => {
    const original = hi.nav.settings;
    // Simulate a half-translated file: an empty or absent entry.
    (hi.nav as { settings: string }).settings = "";
    try {
      expect(translate("hi", "nav.settings")).toBe("Settings");
    } finally {
      (hi.nav as { settings: string }).settings = original;
    }
  });

  it("falls back to English for a key that is absent from the Hindi tree", () => {
    const nav = hi.nav as Record<string, string>;
    const original = nav["settings"];
    delete nav["settings"];
    try {
      expect(translate("hi", "nav.settings" as DottedKey)).toBe("Settings");
    } finally {
      nav["settings"] = original ?? "";
    }
  });
});

describe("toLanguage", () => {
  it("accepts hi and treats anything else as English", () => {
    expect(toLanguage("hi")).toBe("hi");
    expect(toLanguage("en")).toBe("en");
    expect(toLanguage("fr")).toBe("en");
    expect(toLanguage(undefined)).toBe("en");
  });
});

describe("dictionaries", () => {
  it("hi has exactly the keys of en", () => {
    const enKeys = leafPaths(en).sort();
    const hiKeys = leafPaths(hi).sort();
    expect(hiKeys).toEqual(enKeys);
  });

  it("hi keeps the same {placeholders} as en for every key", () => {
    const names = (s: string) => (s.match(/\{\w+\}/g) ?? []).sort();
    for (const key of leafPaths(en)) {
      const get = (root: unknown) =>
        key.split(".").reduce<unknown>((n, p) => (n as Record<string, unknown>)[p], root) as string;
      expect(names(get(hi)), key).toEqual(names(get(en)));
    }
  });
});

describe("store language", () => {
  beforeEach(() => useAppStore.getState().setLanguage("en"));

  it("sets <html lang>", () => {
    useAppStore.getState().setLanguage("hi");
    expect(document.documentElement.lang).toBe("hi");
    useAppStore.getState().setLanguage("en");
    expect(document.documentElement.lang).toBe("en");
  });
});
