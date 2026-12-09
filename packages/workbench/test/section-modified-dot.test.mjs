// A modified section surface shows the dot of a modified tab before the name of its section, in its caption in a list set and in its tab
// in a tabs set, and loses it when the surface reports that it holds no changes (docs/spec/plugins.md#tab-reports).
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM('<body><div id="plane"></div></body>', { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
globalThis.ErrorEvent = dom.window.ErrorEvent;
globalThis.dispatchEvent = (event) => dom.window.dispatchEvent(event);

const { registry } = await import("../exposure.js");
const { readFileSync } = await import("node:fs");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const { registerPlugin, registerSection } = await import("../registry.js");
const { drawSet } = await import("../sidebar-sections.js");
const { reportModified } = await import("../tab-reports.js");

registerPlugin({ id: "probe", name: "Probe", mark: "p", svg: "<path/>", ink: null, background: null, drop: null, surface: () => null });
const composition = { kind: "view", page: "ui/tree.html" };
const surface = (surfaceId, start) => ({ composition, surfaceId, pluginId: "probe", declarations: {}, sidecars: [], diagnostics: null,
  unload: false, params: null, section: start });
registerSection({ actions: [], id: "probe.bare", name: "Bare", composition, height: "fill", plugin: "probe", surface });
registerSection({ actions: [], id: "probe.named", name: "Named", composition, height: 100, plugin: "probe", caption: true, surface });

const context = { space: "spc-cccccc", orientation: "vertical", window: true, statusText: "왼쪽 창 사이드바" };

test("the caption of a modified list section shows the dot before its name until the section reports no changes", () => {
  const container = document.createElement("div");
  document.body.append(container);
  drawSet(container, "left", { id: "both", title: "Both", layout: "list", sections: ["probe.bare", "probe.named"] }, context);
  const caption = () => container.querySelector('[data-expose="core.sidebar.section.name"]').textContent;
  assert.equal(caption(), "Named");
  reportModified("spc-cccccc/left/probe.named", true);
  assert.equal(caption(), "● Named", "the caption of the modified section shows no dot");
  reportModified("spc-cccccc/left/probe.named", false);
  assert.equal(caption(), "Named");
  container.remove();
});

test("the tab of a modified section of a tabs set shows the dot before its name", () => {
  const container = document.createElement("div");
  document.body.append(container);
  drawSet(container, "right", { id: "tabbed", title: "Tabbed", layout: "tabs", sections: ["probe.bare", "probe.named"] },
    { ...context, statusText: "오른쪽 창 사이드바" });
  const tabs = () => [...container.querySelectorAll('[data-expose="core.sidebar.section.tab"]')].map((tab) => tab.textContent);
  reportModified("spc-cccccc/right/probe.bare", true);
  assert.deepEqual(tabs(), ["● Bare", "Named"], "the tab of the modified section shows no dot");
  reportModified("spc-cccccc/right/probe.bare", false);
  assert.deepEqual(tabs(), ["Bare", "Named"]);
  container.remove();
});
