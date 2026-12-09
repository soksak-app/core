// The recorded status values (docs/spec/cases/status-values.json) are the values that core answers in its fixtures: the page builds
// each scenario, one-card and session-open-unshown, and core.grid and core.sessions answer the value of each case
// (docs/spec/host-contract.md#workbench-cases). A value is compared as JSON: the members of an object carry no order on the wire, and
// the page writes them in the order of its own objects.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
import { pageMarkup } from "./support/page-markup.mjs";

const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/status-values.json", import.meta.url), "utf8")).cases;
// The host opens the session s-1 with the creation of the page; the listener of the sidecar is subscribed.
const wire = selectPageWire("status-value-cases");
wire.declareReply("sidecarListen", { result: null });
wire.declareReply("sidecarSend", [{ result: { session: "s-1", creation: "$generated-2" } }]);

const markup = pageMarkup();
const dom = new JSDOM(markup, { url: "http://localhost/", pretendToBeVisual: true });
dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
for (const [name, value] of Object.entries({ window: dom.window, document: dom.window.document, location: dom.window.location,
  getComputedStyle: dom.window.getComputedStyle.bind(dom.window), CSS: dom.window.CSS, PointerEvent: dom.window.PointerEvent,
  MouseEvent: dom.window.MouseEvent, ErrorEvent: dom.window.ErrorEvent,
  addEventListener: dom.window.addEventListener.bind(dom.window), dispatchEvent: dom.window.dispatchEvent.bind(dom.window),
  devicePixelRatio: dom.window.devicePixelRatio })) {
  Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
}
// The plane of a window of the default size, 1200 by 800 points, as mygo lays it out: its origin under the title bar and the space
// tabs, and its size; JSDOM computes no layout.
const planeEl = document.getElementById("plane");
Object.defineProperty(planeEl, "clientWidth", { value: 1176 });
Object.defineProperty(planeEl, "clientHeight", { value: 683 });
planeEl.getBoundingClientRect = () => ({ left: 12, top: 81, x: 12, y: 81, width: 1176, height: 683, right: 1188, bottom: 764 });
// The head of a card is as wide as its card, 772 points less its two borders, whose tools and tabs then fit in one row.
Object.defineProperty(dom.window.HTMLElement.prototype, "clientWidth", { configurable: true,
  get() { return this.classList.contains("chrome") ? 770 : 0; } });
// JSDOM loads no application stylesheet: the cards get the border and divider widths that the plane reads.
const style = document.createElement("style");
style.textContent = ".card { --bw: 1px; --divider: 1px; }";
document.head.appendChild(style);
Object.defineProperty(document, "adoptedStyleSheets", { value: [] });

const manifest = {
  id: "term", name: "term", description: "검사용 표면.", maker: "soksak fixtures", mark: "t", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/index.html" } },
  dependencies: { "@scope/term-sidecar": "1.0.0" },
  sessions: true,
};
const { installEnvironment } = await import("../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "term", title: "t" }] } } },
  // The window sidebars left and right of the default settings, each a set without sections, as the mygo fixtures show them.
  sidebars: { sets: [{ id: "list", title: "List", sections: [], layout: "list" }],
    links: [{ place: "left", plugin: null, set: "list" }, { place: "right", plugin: null, set: "list" }] },
}, { plugins: [{ id: "term", package: "@fixture/term", version: "0.0.1", folder: "/installed/plugin", manifest }] }), [],
"the fixture environment refused a plugin");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const { begin } = await import("../projects.js");
const plane = await import("../plane.js");
const { installCoreExposure } = await import("../core-exposure.js");
const { openOwnedSession } = await import("../owned-sessions.js");
const { pageMemorySaver } = await import("./support/memory-saver.mjs");
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver: await pageMemorySaver() });
plane.nameWindow("main");
// The plane draws each layout that it makes, and the window shows the work screen of the shown project.
plane.onLayout((made, draw) => draw());
document.body.dataset.screen = "work";

/** The stored layout of the space spc-aaaaaa: the card main with the one tab id of term. */
const oneCard = (id) => ({ focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: 1, state: {
  root: { card: "main", data: { tabs: [{ id, plugin: "term", title: id, origin: { directory: null }, role: null }], activeId: id } } } });
begin({ common: {}, open: [], projects: [{ id: "prj-a", root: "/a", spaces: [{ id: "spc-aaaaaa", title: "SPACE1", layout: oneCard("tab-a") }],
  activeSpaceId: "spc-aaaaaa", named: 1 }] });

/** status answers the status name as the page answers status.get. */
async function status(name) {
  const answer = await registry.handle({ id: 1, method: "status.get", params: { name } });
  assert.equal(answer.error, undefined, `status.get ${name}: ${JSON.stringify(answer.error)}`);
  return answer.result;
}

// contract: status.values-by-the-shared-cases
test("the page answers each recorded status value in its scenario", { timeout: 5000 }, async () => {
  assert.ok(cases.length > 0, "the status value cases hold no case");
  const scenarios = { "one-card": [], "session-open-unshown": [] };
  for (const kase of cases) {
    assert.ok(kase.scenario in scenarios, `the case ${kase.name} names the scenario ${kase.scenario}, which this test does not build`);
    scenarios[kase.scenario].push(kase);
  }
  plane.adopt(oneCard("tab-a"), "spc-aaaaaa");
  for (const kase of scenarios["one-card"]) {
    assert.deepEqual(await status(kase.status), JSON.parse(kase.value), kase.name);
  }
  plane.adopt(oneCard("tab-owner"), "spc-aaaaaa");
  await openOwnedSession({ plugin: "term", params: {}, size: { width: 640, height: 384, scale: 2 } }, "tab-owner");
  for (const kase of scenarios["session-open-unshown"]) {
    assert.deepEqual(await status(kase.status), JSON.parse(kase.value), kase.name);
  }
});
