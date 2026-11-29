// The warning of a missing plugin of a sidebar is a sidebar notice of the notification path, and no sidebar draws a line for it
// (docs/spec/plugins.md#missing-plugins, docs/spec/notifications.md#sidebar-notice): the notice shows on the status line of a card sidebar,
// as a toast while that card does not have the focus, and in the notice center, which keeps its entry. The sidebar draws its sections
// from its top, and the notice is withdrawn when the sidebar stops drawing the sections.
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
const { notificationStore } = await import("../tab-reports.js");

registerPlugin({ id: "probe", name: "Probe", mark: "p", svg: "<path/>", ink: null, background: null, drop: null, surface: () => null });
const composition = { kind: "view", page: "ui/tree.html" };
registerSection({ actions: [], id: "probe.tree", name: "Tree", composition, height: "fill", plugin: "probe",
  surface: (surfaceId, start) => ({ composition, surfaceId, pluginId: "probe", declarations: {}, sidecars: [], diagnostics: null,
    unload: false, params: null, section: start }) });

function sidebar() {
  const container = document.createElement("div");
  container.className = "set";
  document.getElementById("plane").append(container);
  return container;
}
const windowContext = { space: "spc-mmmmmm", orientation: "horizontal", window: true, statusText: "왼쪽 창 사이드바" };
const cardContext = (card) => ({ space: "spc-mmmmmm", orientation: "vertical", card, surface: null, statusText: "왼쪽 사이드바 · List" });
const titles = () => notificationStore().toasts().map((t) => t.title);
/** The children of the sidebar that are no section and no tab strip: a warning line would be one. */
const others = (container) => [...container.children].filter((child) => !child.matches("[data-section], .set-tabs"));

test("a window sidebar draws no line for its missing plugin and draws its sections from its top", () => {
  const container = sidebar();
  const footer = document.createElement("footer");
  drawSet(container, "win-status", { id: "list", title: "List", layout: "list", sections: ["gone.a", "gone.b", "probe.tree"] }, windowContext, footer);
  assert.deepEqual(others(container).map((child) => child.outerHTML), [], "the sidebar draws an element other than its sections");
  assert.equal(container.querySelector(".missing-line, [data-expose='core.sidebar.missing']"), null, "the sidebar draws a warning line");
  assert.equal(container.firstElementChild?.dataset.section, "probe.tree", "the first child is not the section");
});

test("a window sidebar's missing plugin is an entry of the center whose source is the sidebar, and no toast", () => {
  const container = sidebar();
  const footer = document.createElement("footer");
  drawSet(container, "win-toast", { id: "list", title: "List", layout: "list", sections: ["toasted.a", "probe.tree"] }, windowContext, footer);
  assert.equal(titles().includes("toasted(toasted)"), false, "the warning of a window sidebar is a toast");
  const entry = notificationStore().entries().find((e) => e.title === "toasted(toasted)");
  assert.deepEqual(entry.source, { kind: "sidebar", sidebar: "win-toast", card: null, plugin: "toasted" });
  assert.equal(entry.kind, "warning");
});

test("a card sidebar's missing plugin shows on its status line and as a toast while its card does not have the focus", () => {
  notificationStore().focusCard("card-other");
  const container = sidebar();
  const footer = document.createElement("footer");
  drawSet(container, "card-b:right", { id: "list", title: "List", layout: "list", sections: ["carded.a", "probe.tree"] }, cardContext("card-b"), footer);
  assert.equal(titles().includes("carded(carded)"), true, "the warning of a card sidebar whose card does not have the focus is no toast");
  assert.notEqual(footer.querySelector(".notice-line"), null, "the status line of the card sidebar does not show the warning");
  assert.equal(others(container).length, 0, "the card sidebar draws a warning line");
});

test("a card sidebar's missing plugin shows on its status line and is no toast while its card has the focus", () => {
  notificationStore().focusCard("card-f");
  const container = sidebar();
  const footer = document.createElement("footer");
  drawSet(container, "card-f:left", { id: "list", title: "List", layout: "list", sections: ["focused.a", "probe.tree"] }, cardContext("card-f"), footer);
  assert.equal(titles().includes("focused(focused)"), false, "the warning of a card sidebar whose card has the focus is a toast");
  assert.notEqual(footer.querySelector(".notice-line"), null, "the status line of the card sidebar does not show the warning");
});

test("a redraw of the same missing plugin keeps one notice, and a set that stops drawing its sections withdraws it from the status line", () => {
  const container = sidebar();
  const footer = document.createElement("footer");
  const set = { id: "list", title: "List", layout: "list", sections: ["merged.a", "probe.tree"] };
  drawSet(container, "card-m:left", set, cardContext("card-m"), footer);
  drawSet(container, "card-m:left", set, cardContext("card-m"), footer);
  const entries = notificationStore().entries().filter((e) => e.title === "merged(merged)");
  assert.equal(entries.length, 1, "the same plugin in the same sidebar merges into one notice");
  assert.equal(entries[0].count, 1);
  assert.notEqual(footer.querySelector(".notice-line"), null, "the status line does not show the warning");
  drawSet(container, "card-m:left", { id: "list", title: "List", layout: "list", sections: ["probe.tree"] }, cardContext("card-m"), footer);
  assert.equal(footer.querySelector(".notice-line"), null, "the status line keeps the warning once the sections are not drawn");
  assert.equal(notificationStore().entries().filter((e) => e.title === "merged(merged)").length, 1, "the notice center keeps its entry");
});

test("two missing plugins of one sidebar give two notices in set order and no line", () => {
  const container = sidebar();
  const footer = document.createElement("footer");
  drawSet(container, "win-two", { id: "two", title: "Two", layout: "list", sections: ["older.a", "newer.x", "probe.tree"] }, windowContext, footer);
  const plugins = notificationStore().entries().filter((e) => e.source.sidebar === "win-two").map((e) => e.source.plugin);
  assert.deepEqual(plugins.sort(), ["newer", "older"]);
  assert.equal(others(container).length, 0);
});
