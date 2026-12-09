// core.surfaces is a status of the layout that the window holds, not of what a frame drew: the placeholder row of the active tab of a card
// is listed as soon as the plane holds the layout, before the draw of that layout, and the draw lists the same row once
// (docs/spec/exposure.md#plugin-processes).
import assert from "node:assert/strict";
import test from "node:test";
import { adoptTabs, drawHeld, drawWaits, placeholderRows } from "./support/placeholder-page.mjs";

// contract: surfaces.placeholder-rows-before-the-first-frame
test("core.surfaces lists the placeholder of a tab as soon as the plane holds its layout, before the draw of that layout", { timeout: 5000 }, async () => {
  // The active tab names a plugin that the window did not load; without a host its reason is host (docs/spec/plugins.md#plugins-that-are-not-loaded).
  const tabs = adoptTabs((stored) => { stored[0].plugin = "fixture-absent"; });
  const shown = tabs.find((tab) => tab.plugin === "fixture-absent");
  assert.ok(drawWaits(), "the layout of the adopted space does not wait for its draw");
  const row = { surface: shown.id, plugin: "fixture-absent", visible: true, placeholder: "host", composition: null, kind: "tab", sidebar: null };
  assert.deepEqual(await placeholderRows(), [row], "before the draw core.surfaces does not list the placeholder of the layout");
  drawHeld();
  assert.deepEqual(await placeholderRows(), [row], "after the draw core.surfaces does not list the placeholder once");
});
