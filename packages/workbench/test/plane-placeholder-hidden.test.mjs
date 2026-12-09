// A tab whose stored params do not match the declaration of its loaded plugin shows a placeholder and has no view, shown or hidden: the
// plane names the placeholder of each tab (placeholderOf), which the card draws in place of a view and which the hidden-tab mounts of the
// page (dormant of index.html) take to leave the tab out (docs/spec/plugins.md#plugins-that-are-not-loaded, docs/spec/plugins.md#memory-saver).
import assert from "node:assert/strict";
import test from "node:test";
import { PLUGIN, adoptTabs, plane } from "./support/placeholder-page.mjs";

// contract: placeholder.params-hidden-tab-mounts-no-view
test("a hidden tab whose params do not match its plugin has the placeholder params, and a hidden tab whose params match has none", { timeout: 5000 }, () => {
  const tabs = adoptTabs((stored) => {
    stored[0].params = { path: "shown.txt" };
    stored[1].params = { path: 5 };
  });
  const [shown, hidden] = tabs;
  assert.equal(plane.currentGrid().card("main").data.activeId, shown.id, "the tab whose params match is not the active tab");
  assert.equal(typeof plane.placeholderOf, "function", "the plane names no placeholder of a tab, so the hidden-tab mounts cannot leave one out");
  assert.equal(plane.placeholderOf(hidden), "params", "the hidden tab whose params do not match has no placeholder params");
  assert.equal(plane.placeholderOf(shown), null, "the tab whose params match has a placeholder");
  assert.equal(plane.placeholderOf({ ...shown, params: undefined }), null, "a tab without params has a placeholder");
  assert.equal(plane.placeholderOf({ ...shown, plugin: "fixture-absent" }), "host", "a tab of a plugin that is not loaded has no placeholder");
  assert.equal(PLUGIN, hidden.plugin);
});
