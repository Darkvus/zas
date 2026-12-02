/** The part of a keyboard event that names a shortcut. */
export interface Pressed {
  code: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}

const NAMED = new Set([
  "Space", "Enter", "Tab", "Backspace", "Delete", "Insert", "Home", "End",
  "PageUp", "PageDown", "PrintScreen",
]);

/** The name the shortcut parser knows for a key, or null for one it cannot take. */
function keyName(code: string): string | null {
  const letter = /^Key([A-Z])$/.exec(code);
  if (letter) return letter[1] ?? null;
  const digit = /^Digit([0-9])$/.exec(code);
  if (digit) return digit[1] ?? null;
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code) || NAMED.has(code)) return code;
  const arrow = /^Arrow(Up|Down|Left|Right)$/.exec(code);
  return arrow ? (arrow[1] ?? null) : null;
}

const isModifier = (code: string) => /^(Control|Alt|Shift|Meta|OS)(Left|Right)$/.test(code);

/**
 * The shortcut for the keys held down, such as "Ctrl+Shift+S". Null while only
 * modifiers are held, or for a combination that cannot be a global shortcut.
 */
export function shortcutFromEvent(event: Pressed): string | null {
  if (isModifier(event.code)) return null;
  const key = keyName(event.code);
  if (!key) return null;
  if (event.metaKey && key === "Space" && !event.ctrlKey && !event.altKey && !event.shiftKey) {
    return "Win+Space";
  }
  const modifiers = [
    event.ctrlKey && "Ctrl",
    event.altKey && "Alt",
    event.shiftKey && "Shift",
    event.metaKey && "Super",
  ].filter((name): name is string => name !== false);
  // A bare letter would take over typing everywhere.
  const standsAlone = /^F\d+$/.test(key) || key === "PrintScreen";
  if (modifiers.length === 0 && !standsAlone) return null;
  return [...modifiers, key].join("+");
}
