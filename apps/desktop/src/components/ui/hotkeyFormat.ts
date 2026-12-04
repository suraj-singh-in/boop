/** Hotkey string helpers. Rules mirror `crates/sayai-core/src/hotkey.rs` (ADR-015). */

export interface HotkeyKeyEvent {
  key: string;
  code: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
  location: number;
}

export type HotkeyCapture = { value: string } | { holdKey: string } | { error: string } | null;

const HOLD_KEYS = [
  "ctrl",
  "lctrl",
  "rctrl",
  "alt",
  "lalt",
  "ralt",
  "shift",
  "lshift",
  "rshift",
  "win",
  "capslock",
  "caps",
];

const NAMED_KEYS: Record<string, string> = {
  space: "Space",
  enter: "Enter",
  return: "Enter",
  tab: "Tab",
  escape: "Escape",
  esc: "Escape",
  backspace: "Backspace",
  delete: "Delete",
  del: "Delete",
  insert: "Insert",
  ins: "Insert",
  home: "Home",
  end: "End",
  pageup: "PageUp",
  pgup: "PageUp",
  pagedown: "PageDown",
  pgdn: "PageDown",
  up: "ArrowUp",
  arrowup: "ArrowUp",
  down: "ArrowDown",
  arrowdown: "ArrowDown",
  left: "ArrowLeft",
  arrowleft: "ArrowLeft",
  right: "ArrowRight",
  arrowright: "ArrowRight",
};

const MODIFIER_ALIASES: Record<string, string> = {
  ctrl: "Ctrl",
  control: "Ctrl",
  commandorcontrol: "Ctrl",
  cmdorctrl: "Ctrl",
  alt: "Alt",
  option: "Alt",
  shift: "Shift",
  win: "Win",
  super: "Win",
  meta: "Win",
};

/** Canonical name of a main key token (case-insensitive), or null when unsupported. */
function parseMainKey(token: string): string | null {
  const t = token.toLowerCase();
  if (/^[a-z]$/.test(t)) return t.toUpperCase();
  if (/^[0-9]$/.test(t)) return t;
  const f = /^f([1-9][0-9]?)$/.exec(t);
  if (f?.[1] !== undefined) {
    const n = Number(f[1]);
    if (n >= 1 && n <= 24) return `F${n}`;
  }
  return NAMED_KEYS[t] ?? null;
}

const UNSUPPORTED = "That shortcut is not supported.";

/** Returns an error message, or null when `s` is a valid hotkey setting. */
export function validateHotkey(s: string): string | null {
  const tokens = s.split("+").map((t) => t.trim());
  if (tokens.some((t) => t === "")) return "Enter a shortcut.";
  const last = tokens[tokens.length - 1] ?? "";
  const mods = tokens.slice(0, -1);
  const lastLower = last.toLowerCase();

  if (mods.length === 0) {
    if (HOLD_KEYS.includes(lastLower) || lastLower in MODIFIER_ALIASES) return null;
    const main = parseMainKey(last);
    if (main && /^F\d+$/.test(main)) return null;
    if (main) return "A single key would block typing. Add Ctrl, Alt, Shift or Win.";
    return UNSUPPORTED;
  }

  const seen = new Set<string>();
  for (const m of mods) {
    const lower = m.toLowerCase();
    if (lower === "capslock" || lower === "caps") {
      return "Caps Lock cannot be part of a combination.";
    }
    const name = MODIFIER_ALIASES[lower];
    if (!name || seen.has(name)) return UNSUPPORTED;
    seen.add(name);
  }
  if (parseMainKey(last)) return null;
  if (lastLower in MODIFIER_ALIASES || lastLower === "capslock" || lastLower === "caps") {
    return "Combine modifiers with a regular key, such as Ctrl+Shift+Space.";
  }
  return UNSUPPORTED;
}

function mainKeyFromEvent(e: HotkeyKeyEvent): string | null {
  const { code, key } = e;
  const letter = /^Key([A-Z])$/.exec(code);
  if (letter?.[1]) return letter[1];
  const digit = /^Digit([0-9])$/.exec(code);
  if (digit?.[1]) return digit[1];
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
  const named = NAMED_KEYS[code.toLowerCase()];
  if (named) return named;
  if (key === " ") return "Space";
  return null;
}

function modifierFromEvent(e: HotkeyKeyEvent): string | null {
  const right = e.code.endsWith("Right") || e.location === 2;
  const left = e.code.endsWith("Left") || e.location === 1;
  const side = right ? "R" : left ? "L" : "";
  switch (e.key) {
    case "CapsLock":
      return "CapsLock";
    case "Control":
      return `${side}Ctrl`;
    case "Alt":
      return `${side}Alt`;
    case "Shift":
      return `${side}Shift`;
    case "Meta":
      return "Win";
    default:
      return null;
  }
}

/**
 * Interprets a keydown. A modifier (or CapsLock) pressed on its own yields `holdKey`
 * (the caller commits it when the key is released without another key). A main key yields
 * `value` (chord or lone F-key) or `error`. Returns null while several modifiers are down
 * or for keys that cannot be mapped when no modifier is held.
 */
export function hotkeyFromKeyboardEvent(e: HotkeyKeyEvent): HotkeyCapture {
  const modKey = modifierFromEvent(e);
  if (modKey) {
    if (modKey === "CapsLock") return { holdKey: "CapsLock" };
    const down = [e.ctrlKey, e.altKey, e.shiftKey, e.metaKey].filter(Boolean).length;
    return down <= 1 ? { holdKey: modKey } : null;
  }

  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Win");
  const main = mainKeyFromEvent(e);
  if (!main) return mods.length > 0 ? { error: UNSUPPORTED } : null;
  const value = [...mods, main].join("+");
  const error = validateHotkey(value);
  return error ? { error } : { value };
}

const DISPLAY: Record<string, string> = {
  capslock: "Caps Lock",
  lctrl: "Left Ctrl",
  rctrl: "Right Ctrl",
  lalt: "Left Alt",
  ralt: "Right Alt",
  lshift: "Left Shift",
  rshift: "Right Shift",
  arrowup: "↑",
  arrowdown: "↓",
  arrowleft: "←",
  arrowright: "→",
  pageup: "Page Up",
  pagedown: "Page Down",
};

/** Human label for one token of a hotkey string. */
export function keyDisplayName(token: string): string {
  return DISPLAY[token.toLowerCase()] ?? token;
}
