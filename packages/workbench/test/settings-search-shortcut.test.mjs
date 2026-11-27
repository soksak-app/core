// The shortcut hint of a declared Search: the name of the item is the command of a shortcuts.json entry, and the field draws that entry's
// key as macOS key text, as the design draws ⌘F (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab } from "./support/settings-tab-window.mjs";

await startSettingsTab(null, { start: "settings-search-shortcut-run" });
const { declaredPage } = await import("../settings-declared.js");
const page = (item) => ({ id: "probe", label: "시험", description: "", sections: [{ id: "s", label: "S", items: [item] }] });
const field = (item) => declaredPage(page(item))[0].querySelector(".set-search-c");

test("a Search with a shortcut draws the key of the shortcuts.json entry whose command is the name", () => {
  const hint = field({ component: "Search", label: "찾기", command: "core.settings-tab.find", shortcut: "core.home.search.focus" }).querySelector(".set-kbd");
  assert.equal(hint?.textContent, "⌘O");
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
