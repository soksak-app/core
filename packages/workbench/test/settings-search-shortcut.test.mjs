// The shortcut hint of a declared Search: the name of the item is the command of a shortcuts.json entry, and the field draws that entry's
// key in the key text of the platform, as the design draws ⌘F on macOS (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab } from "./support/settings-tab-window.mjs";
import { platformKey } from "./support/platform-keys.mjs";

await startSettingsTab(null);
const { declaredPage } = await import("../settings-declared.js");
const page = (item) => ({ id: "probe", label: "시험", description: "", sections: [{ id: "s", label: "S", items: [item] }] });
const field = (item) => declaredPage(page(item))[0].querySelector(".set-search-c");

test("a Search with a shortcut draws the key of the shortcuts.json entry whose command is the name", () => {
  const hint = field({ component: "Search", label: "찾기", command: "core.settings-tab.find", shortcut: "core.home.search.focus" }).querySelector(".set-kbd");
  assert.equal(hint?.textContent, platformKey("⌘O", "Ctrl+O"));
});

// The key text names the keys of the platform (docs/spec/exposure.md#keyboard-shortcuts): on macOS the symbols ⌃⌥⇧⌘ and then the key,
// and on Linux and Windows Ctrl, Alt and Shift, each followed by +, and then the key, where cmd and ctrl are both the Control key.
test("the key text of a key is the macOS text on macOS and the named text on Linux and Windows", async () => {
  const { keyText } = await import("../settings-components.js");
  const cases = [
    ["cmd+f", "⌘F", "Ctrl+F"],
    ["cmd+,", "⌘,", "Ctrl+,"],
    ["cmd+Backspace", "⌘⌫", "Ctrl+Backspace"],
    ["opt+cmd+b", "⌥⌘B", "Ctrl+Alt+B"],
    ["shift+cmd+j", "⇧⌘J", "Ctrl+Shift+J"],
    ["shift+opt+cmd+k", "⌥⇧⌘K", "Ctrl+Alt+Shift+K"],
    ["ctrl+opt+shift+x", "⌃⌥⇧X", "Ctrl+Alt+Shift+X"],
    ["Enter", "↩", "Enter"],
    ["Escape", "⎋", "Escape"],
    ["ArrowUp", "↑", "↑"],
  ];
  for (const [shortcut, mac, other] of cases) {
    assert.equal(keyText("probe", shortcut, true), mac, `the macOS key text of ${shortcut}`);
    assert.equal(keyText("probe", shortcut, false), other, `the Linux and Windows key text of ${shortcut}`);
  }
  assert.equal(keyText("probe", "", false), null);
  assert.equal(keyText("probe", "ctrl+cmd+f", true), "⌃⌘F");
  assert.throws(() => keyText("probe", "ctrl+cmd+f", false), /the shortcut probe has cmd and ctrl, which are both the Control key on Linux and Windows/);
  assert.throws(() => keyText("probe", "fn+f", false), /the shortcut probe has the modifier fn, which has no key text/);
  assert.throws(() => keyText("probe", "cmd+F13", false), /the shortcut probe has the key F13, which has no key text/);
});

test("a Search without a shortcut draws no hint", () => {
  assert.equal(field({ component: "Search", label: "찾기", command: "core.settings-tab.find" }).querySelector(".set-kbd"), null);
});

test("a shortcut whose entry has an empty key draws no hint", async () => {
  const { shortcutText } = await import("../settings-components.js");
  const table = { shortcuts: [{ key: "", owner: "workbench", command: "core.settings-tab.find.focus", menu: null, when: "The settings tab is shown" }] };
  assert.equal(shortcutText("core.settings-tab.find.focus", table), null);
});

test("a shortcut name that no entry or more than one key has is an error naming it", () => {
  assert.throws(() => field({ component: "Search", label: "찾기", command: "core.settings-tab.find", shortcut: "core.probe.none" }),
    /the shortcut core\.probe\.none has no entry in shortcuts\.json/);
  assert.throws(() => field({ component: "Search", label: "찾기", command: "core.settings-tab.find", shortcut: "core.sidebar.toggle" }),
    /the shortcut core\.sidebar\.toggle has 4 keys in shortcuts\.json/);
});
