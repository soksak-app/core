// The sidebar missing-plugin note states the plugin state in the design words: an absent or available plugin is missing (없어), a disabled
// plugin is turned off (꺼져 있어). A refused or a requires plugin is an error, which the one error path shows with its error text, and the
// sidebar draws no note for it (docs/spec/plugins.md#missing-plugins, docs/spec/exposure.md#error-presentation).
import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { missingLineNode, setPluginRows } from "../missing-plugins.js";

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
const { notificationStore } = await import("../tab-reports.js");

registerPlugin({ id: "probe", name: "Probe", mark: "p", svg: "<path/>", ink: null, background: null, drop: null, surface: () => null });
const composition = { kind: "view", page: "ui/tree.html" };
registerSection({ actions: [], id: "probe.tree", name: "Tree", composition, height: "fill", plugin: "probe",
  surface: (surfaceId, start) => ({ composition, surfaceId, pluginId: "probe", declarations: {}, sidecars: [], diagnostics: null,
    unload: false, params: null, section: start }) });

const group = (state) => ({ id: "agents", name: "Agents", sections: ["agents.a", "agents.b"], state, latest: null });

test("a disabled plugin's sidebar note says the plugin is turned off, in the design words", () => {
  const line = missingLineNode(document, group("disabled"), { sidebar: true });
  assert.equal(line.querySelector(".missing-line__text").textContent, "Agents 플러그인이 꺼져 있어 섹션 2개를 못 보여 준다");
});

test("an absent plugin's sidebar note keeps the design word 없어", () => {
  const line = missingLineNode(document, group("absent"), { sidebar: true });
  assert.equal(line.querySelector(".missing-line__text").textContent, "Agents 플러그인이 없어 섹션 2개를 못 보여 준다");
});

test("a refused or requires plugin draws no sidebar note", () => {
  assert.equal(missingLineNode(document, group("refused"), { sidebar: true }), null);
  assert.equal(missingLineNode(document, group("requires"), { sidebar: true }), null);
});

test("a refused plugin of a sidebar is an error notice with its error text, and no warning entry", () => {
  const container = document.createElement("div");
  container.className = "set";
  document.getElementById("plane").append(container);
  const footer = document.createElement("footer");
  const context = { space: "spc-mmmmmm", orientation: "horizontal", window: true, statusText: "왼쪽 창 사이드바" };
  const set = { id: "list", title: "List", layout: "list", sections: ["refused.a", "probe.tree"] };
  // The state of a plugin comes from the plugin rows of the window, which the test declares as refused.
  setPluginRows(() => [{ id: "refused", name: "refused", state: "refused", latest: null }]);
  drawSet(container, "win-refused", set, context, footer);
  const entries = notificationStore().entries().filter((e) => e.title === "refused(refused)");
  assert.equal(entries.length, 0, "a refused plugin is no warning entry");
  assert.equal(container.querySelectorAll('[data-expose="core.sidebar.missing"]').length, 0, "the sidebar draws no note for it");
  // The error notice shows its text as its title (shown-errors.js); the section count of the set is the one refused section.
  const errors = notificationStore().entries().filter((e) => e.kind === "error" && e.title === "플러그인을 불러오지 못해 섹션 1개를 못 보여 준다.");
  assert.equal(errors.length, 1, "the refused plugin shows one error notice with its error text");
});
