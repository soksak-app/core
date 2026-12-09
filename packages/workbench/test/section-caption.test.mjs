// A section in a list set has a caption row only when its manifest declares `caption` (docs/spec/plugins.md#sections): without it the
// section has no core.sidebar.section.header and its body is the first child of its section; a tabs set draws its tabs either way.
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

registerPlugin({ id: "probe", name: "Probe", mark: "p", svg: "<path/>", ink: null, background: null, drop: null, surface: () => null });
const composition = { kind: "view", page: "ui/tree.html" };
const surface = (surfaceId, start) => ({ composition, surfaceId, pluginId: "probe", declarations: {}, sidecars: [], diagnostics: null,
  unload: false, params: null, section: start });
registerSection({ actions: [], id: "probe.bare", name: "Bare", composition, height: "fill", plugin: "probe", surface });
registerSection({ actions: [], id: "probe.named", name: "Named", composition, height: 100, plugin: "probe", caption: true, surface });

const context = { space: "spc-cccccc", orientation: "vertical", window: true, statusText: "왼쪽 창 사이드바" };

test("a list section draws its caption row only when it declares caption", () => {
  const container = document.createElement("div");
  document.body.append(container);
  drawSet(container, "left", { id: "both", title: "Both", layout: "list", sections: ["probe.bare", "probe.named"] }, context);
  const sections = [...container.querySelectorAll(".set__section")];
  assert.equal(sections.length, 2);
  const [bare, named] = sections;
  assert.equal(bare.querySelector('[data-expose="core.sidebar.section.header"]'), null, "a section without caption has a caption row");
  assert.equal(bare.hasAttribute("data-caption"), false);
  assert.ok(bare.firstElementChild.classList.contains("set__body"), "the body of a section without caption is not its first child");
  const header = named.querySelector('[data-expose="core.sidebar.section.header"]');
  assert.ok(header, "a section with caption has no caption row");
  assert.equal(header.textContent, "Named");
  // The caption is a list item named by its section, as mygo and gpuikit expose it, and its name is the element core.sidebar.section.name.
  assert.equal(header.getAttribute("role"), "listitem");
  assert.equal(header.querySelector('[data-expose="core.sidebar.section.name"]')?.textContent, "Named");
  assert.equal(named.hasAttribute("data-caption"), true);
  container.remove();
});

test("a tabs set names every section in its tabs with or without caption", () => {
  const container = document.createElement("div");
  document.body.append(container);
  drawSet(container, "left", { id: "tabbed", title: "Tabbed", layout: "tabs", sections: ["probe.bare", "probe.named"] }, context);
  const tabs = [...container.querySelectorAll('[data-expose="core.sidebar.section.tab"]')].map((tab) => tab.textContent);
  assert.deepEqual(tabs, ["Bare", "Named"]);
  assert.equal(container.querySelector('[data-expose="core.sidebar.section.header"]'), null);
  container.remove();
});
