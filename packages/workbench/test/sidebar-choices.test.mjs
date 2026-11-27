// Checks that the tab chosen in each sidebar is stored in the space and applied again, and that a stored entry with another member is refused
// (docs/spec/projects.md#persistence).
import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<body></body>", { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
globalThis.ErrorEvent = dom.window.ErrorEvent;
globalThis.dispatchEvent = () => true;

// The section surfaces mount through the real compositor and surface modules. Without a host (no page-wire case is selected), a
// section surface draws its placeholder, which names its plugin, so the plugin of the sections is registered.
const { registry } = await import("../exposure.js");
const { registerPlugin, registerSection } = await import("../registry.js");
const sections = await import("../sidebar-sections.js");

registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
registerPlugin({ id: "probe", name: "Probe", mark: "p", svg: "<path/>", ink: null, drop: null, background: null, surface: () => null });
const surface = (surfaceId, section) => ({ composition: { kind: "view", page: "ui/section.html" }, surfaceId, pluginId: "probe",
  declarations: {}, sidecars: [], diagnostics: null, unload: false, params: null, section });
registerSection({ id: "probe.one", name: "하나", height: "fill", plugin: "probe", surface });
registerSection({ id: "probe.two", name: "둘", height: 80, plugin: "probe", surface });

test("the selected tab is reported for saving and restored from a saved space", () => {
  const tabs = document.createElement("div");
  const list = document.createElement("div");
  tabs.className = "set";
  list.className = "set";
  document.body.append(tabs, list);
  const context = { orientation: "vertical", card: null, surface: null, space: "spc-aaaaaa" };
  sections.drawSet(tabs, "rail-probe", { id: "set-t", title: "T", sections: ["probe.one", "probe.two"], layout: "tabs" }, context);
  sections.drawSet(list, "left", { id: "set-l", title: "L", sections: ["probe.one", "probe.two"], layout: "list" }, context);
  let saved = 0;
  sections.onChoicesChange(() => { saved++; });

  sections.selectSection("rail-probe", "probe.two");
  assert.equal(saved, 1, "a user choice did not ask the space to be saved");
  const choices = sections.sidebarChoices();
  assert.deepEqual(choices, { "rail-probe": { tab: "probe.two" }, left: { tab: null } });

  sections.restoreSidebarChoices({});
  const tabOf = () => Object.fromEntries(sections.sidebarsState().map((bar) => [bar.sidebar, bar.tab]));
  assert.deepEqual(tabOf(), { "rail-probe": null, left: null });
  sections.restoreSidebarChoices(choices);
  assert.deepEqual(tabOf(), { "rail-probe": "probe.two", left: null });
  assert.equal(saved, 1, "restoring a saved space asked for another save");
});

test("a stored sidebar entry with a member other than tab is refused", () => {
  assert.throws(() => sections.restoreSidebarChoices({ right: { tab: null, folded: [] } }),
    { message: "sidebar right stores an unknown member: folded" });
  assert.throws(() => sections.restoreSidebarChoices({ right: { tab: null, sizes: { "probe.one": 240 } } }),
    { message: "sidebar right stores an unknown member: sizes" });
});
