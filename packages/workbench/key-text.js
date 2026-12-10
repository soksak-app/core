// The key text of the shortcuts of shortcuts.json on each platform (docs/spec/exposure.md#keyboard-shortcuts). A leaf module: the shell, the
// card components and the settings components read it without loading the page modules behind the settings components.
import shortcutTable from "./shortcuts.json" with { type: "json" };

// The key text of each platform (docs/spec/exposure.md#keyboard-shortcuts): the modifiers in their display order with their text, the
// text after each modifier, and the text of the named keys of shortcuts.json. The key text is a fixed table of the keys that shortcuts.json
// uses; a key outside it is an error. On Linux and Windows cmd and ctrl are both the Control key.
const MAC_KEY_TEXT = {
  modifiers: [["ctrl", "⌃"], ["opt", "⌥"], ["shift", "⇧"], ["cmd", "⌘"]],
  after: "",
  keys: { Backspace: "⌫", Enter: "↩", Escape: "⎋", Tab: "⇥", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→" },
};
const NAMED_KEY_TEXT = {
  modifiers: [["cmd", "Ctrl"], ["ctrl", "Ctrl"], ["opt", "Alt"], ["shift", "Shift"]],
  after: "+",
  keys: { Backspace: "Backspace", Enter: "Enter", Escape: "Escape", Tab: "Tab", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→" },
};

/**
 * Whether the page shows the macOS key text. navigator.platform names the platform of the web view or the browser that delivers the keys of
 * the page, and a value that begins with Mac is macOS; the page receives no other fact of its platform (docs/spec/exposure.md#keyboard-shortcuts).
 */
export const MAC_KEYS = navigator.platform.startsWith("Mac");

/**
 * The key text of the shortcuts.json entry whose command is name, such as ⌘F on macOS and Ctrl+F elsewhere, or null while its key is empty
 * (docs/spec/settings.md#controls). table is the shortcut declaration, shortcuts.json by default, and mac selects the macOS key text.
 */
export function shortcutText(name, table = shortcutTable, mac = MAC_KEYS) {
  const entries = table.shortcuts.filter((entry) => entry.command === name);
  if (entries.length === 0) throw new Error(`the shortcut ${name} has no entry in shortcuts.json`);
  const keys = [...new Set(entries.map((entry) => entry.key))];
  if (keys.length > 1) throw new Error(`the shortcut ${name} has ${keys.length} keys in shortcuts.json: ${keys.join(", ")}`);
  return keyText(name, keys[0], mac);
}

/**
 * The key text of the shortcuts.json entry whose command is name and whose params hold param with value, such as ⌘B for core.sidebar.toggle
 * with side left on macOS, or null while its key is empty. table is the shortcut declaration, shortcuts.json by default, and mac selects
 * the macOS key text.
 */
export function shortcutTextOf(name, param, value, table = shortcutTable, mac = MAC_KEYS) {
  const entries = table.shortcuts.filter((entry) => entry.command === name && entry.params?.[param] === value);
  if (entries.length !== 1) throw new Error(`the shortcut ${name} with ${param} ${value} has ${entries.length} entries in shortcuts.json, not one`);
  return keyText(name, entries[0].key, mac);
}

/**
 * The key text of shortcut, a key in the form of shortcuts.json that name names in errors, or null when shortcut is empty. mac selects the
 * macOS key text, and the Linux and Windows key text otherwise.
 */
export function keyText(name, shortcut, mac = MAC_KEYS) {
  if (shortcut === "") return null;
  const table = mac ? MAC_KEY_TEXT : NAMED_KEY_TEXT;
  const parts = shortcut.split("+");
  const key = parts.pop();
  for (const part of parts) {
    if (!table.modifiers.some(([modifier]) => modifier === part)) throw new Error(`the shortcut ${name} has the modifier ${part}, which has no key text`);
  }
  if (!mac && parts.includes("cmd") && parts.includes("ctrl")) {
    throw new Error(`the shortcut ${name} has cmd and ctrl, which are both the Control key on Linux and Windows`);
  }
  const modifiers = table.modifiers.filter(([modifier]) => parts.includes(modifier)).map(([, text]) => `${text}${table.after}`).join("");
  if (key.length === 1) return `${modifiers}${key.toUpperCase()}`;
  if (!Object.hasOwn(table.keys, key)) throw new Error(`the shortcut ${name} has the key ${key}, which has no key text`);
  return `${modifiers}${table.keys[key]}`;
}
