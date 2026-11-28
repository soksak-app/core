// Each of the components PluginRow, SetList and SetEditor is drawn by one function on the web host, and each carries the elements of
// the spec: PluginRow the element core.settings-tab.plugin-row with its plugin id, SetList one element core.settings-tab.set-card per set,
// and SetEditor no element of its own, so its controls core.settings-tab.set-title and core.settings-tab.layout stand once each in the
// editor of the edited set (docs/spec/settings.md#plugins, #sidebar-sets, #set-editor).
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
// jsdom has no layout; the select scrolls its highlighted option into view, which needs no result in this test.
dom.window.Element.prototype.scrollIntoView = function scrollIntoView() {};

// The core declaration of the page (exposure.json) is installed as the page installs it, so the commands of the components are declared.
const { installExposure } = await import("../exposure.js");
installExposure((await import("../exposure.json", { with: { type: "json" } })).default);
const { setList } = await import("../settings-components.js");
const { pluginRow } = await import("../settings-plugins.js");

const SET = { id: "set-1", title: "작업", layout: "list", sections: [{ id: "alpha.list", label: "목록", plugin: "alpha", missing: null }] };
const REMAINING = [{ id: "beta.tree", label: "트리", plugin: "beta" }];

test("PluginRow is one drawing that carries the element core.settings-tab.plugin-row with the plugin id", () => {
  // The row takes its commands by position: install, update, enable, disable and open (InstalledList).
  const row = pluginRow({ id: "alpha", name: "알파", latest: null, installed: { enabled: true, version: "1.0.0", sidecars: [] } }, [
    "core.plugins.install", "core.plugins.update", "core.plugins.enable", "core.plugins.disable", "core.settings-tab.plugin",
  ]);
  assert.equal(row.dataset.expose, "core.settings-tab.plugin-row", "the row carries its element");
  assert.equal(row.dataset.plugin, "alpha", "the row carries its plugin id");
});

test("SetList draws one set-card element per set and one editor under the edited row", () => {
  const list = setList({
    sets: [SET], editingId: SET.id, confirmingId: null, usedBy: () => [], remainingOf: () => REMAINING, warningsOf: () => [], scope: "common",
  });
  const cards = list.querySelectorAll('[data-expose="core.settings-tab.set-card"]');
  assert.equal(cards.length, 1, "one set card per set");
  assert.equal(cards[0].dataset.set, SET.id, "the card carries the set id as its item");
  assert.equal(list.querySelectorAll(".set-edit").length, 1, "one editor, for the edited set");
});

test("SetEditor has no element of its own, and its title and layout controls stand once each in the editor", () => {
  const list = setList({
    sets: [SET], editingId: SET.id, confirmingId: null, usedBy: () => [], remainingOf: () => REMAINING, warningsOf: () => [], scope: "common",
  });
  const editor = list.querySelector(".set-edit");
  assert.ok(editor !== null, "the edited set has its editor");
  assert.equal(editor.dataset.expose, undefined, "the editor root carries no element");
  assert.equal(editor.querySelectorAll('[data-expose="core.settings-tab.set-title"]').length, 1, "one title control in the editor");
  // The Segmented of the layout draws one element per value, each with the key of the set, inside one group.
  const layouts = [...editor.querySelectorAll('[data-expose="core.settings-tab.layout"]')];
  assert.deepEqual(layouts.map((el) => el.dataset.key), [`layout:${SET.id}`, `layout:${SET.id}`], "one segment per layout value");
  assert.equal(editor.querySelectorAll(".set-segmented").length, 1, "one layout group in the editor");
});
