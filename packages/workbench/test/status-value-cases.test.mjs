// The recorded core.grid value of the one-card fixture (docs/spec/cases/status-values.json) run against the page: the page answers the recorded
// value in the same JSON, with the window, the plane, the header of the main card and the CSS metrics of workbench.json.
// The session rows of the case file are not run here: the page has no wire case for their scenario (F1987-19).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { installChromeMetrics } from "../chrome-metrics.js";
import { defaultTokens } from "../theme-tokens.js";
import { pageMarkup } from "./support/page-markup.mjs";

const TERM = "term";
const SIDECAR = "@scope/term-sidecar";
const OWNER = "tab-owner";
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
// The shared window of 1200 by 800 points, and the border and divider widths that the plane reads (JSDOM loads no stylesheet).
// The window of the fixture: the plane lies 12 points from the left and 81 from the top, and is 1176 by 683 points (the page reads its rectangle
// with getBoundingClientRect, which JSDOM does not lay out).
const planeEl = document.getElementById("plane");
Object.defineProperty(planeEl, "clientWidth", { value: 1176 });
Object.defineProperty(planeEl, "clientHeight", { value: 683 });
planeEl.getBoundingClientRect = () => ({ x: 12, y: 81, left: 12, top: 81, width: 1176, height: 683, right: 1188, bottom: 764 });
// The header of the main card is as wide as the card, 772 points, which the fold of the header measures from its chrome element.
const chromeWidth = Object.getOwnPropertyDescriptor(dom.window.Element.prototype, "clientWidth");
Object.defineProperty(dom.window.Element.prototype, "clientWidth", { configurable: true,
  get() { return this.classList?.contains("chrome") && this.closest(".card")?.dataset.cardId === "main" ? 772 : chromeWidth.get.call(this); } });
// The chrome metrics and the scale of workbench.json are set on the root as the page sets them at its start.
installChromeMetrics(document.documentElement);
// The default theme sets the tokens of the page, the border width among them, as the page does when it selects a theme.
for (const [name, value] of Object.entries(defaultTokens())) document.documentElement.style.setProperty(name, value);
Object.defineProperty(document, "adoptedStyleSheets", { value: [] });
// The window of the scenarios shows its work screen, not the project home that the markup starts with.
document.body.dataset.screen = "workspace";

const manifest = {
  id: TERM, name: TERM, description: "검사용 표면.", maker: "soksak fixtures", mark: "t", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/index.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] },
    params: { type: "object", properties: {} } },
  dependencies: { [SIDECAR]: "1.0.0" },
  sessions: true,
};
const { installEnvironment } = await import("../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: TERM, title: "tab-a" }] } } },
  sidebars: { sets: [{ id: "list", title: "List", sections: [], layout: "list" }],
    links: [{ place: "left", plugin: null, set: "list" }, { place: "right", plugin: null, set: "list" }] },
}, { plugins: [{ id: TERM, package: "@fixture/term", version: "0.0.1", folder: "/installed/term", manifest }] }), [],
"the fixture environment refused a plugin");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const { begin } = await import("../projects.js");
const plane = await import("../plane.js");
const { installCoreExposure } = await import("../core-exposure.js");
const { logGate, logPolicyOf } = await import("../log-gate.js");
logGate.set(logPolicyOf({ lifecycle: "info" }));
const { pageMemorySaver } = await import("./support/memory-saver.mjs");
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null },
  chrome: () => ({ controlsWidth: 59, projectTabs: "top" }), drawn: async () => {}, memorySaver: await pageMemorySaver() });
plane.onLayout((made, draw) => draw());
plane.nameWindow("main");
begin({ common: { "diagnostics.log": { lifecycle: "info" } }, open: [], projects: [{ id: "prj-aaaaaa", root: "/work/project", spaces: [
  { id: "spc-aaaaaa", title: "SPACE1", layout: { focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: 1, state: {
    root: { card: "main", data: { tabs: [{ id: "tab-a", plugin: TERM, title: "tab-a", origin: { directory: null }, role: null }], activeId: "tab-a" } } } } },
], activeSpaceId: "spc-aaaaaa", named: 2 }] });
plane.adopt({ focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: 1, state: {
  root: { card: "main", data: { tabs: [{ id: "tab-a", plugin: TERM, title: "tab-a", origin: { directory: null }, role: null }], activeId: "tab-a" } } } }, "spc-aaaaaa");

const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/status-values.json", import.meta.url), "utf8")).cases;

// Each status answers through the registry, which the status.get request of the host reads; a status that the page does not declare fails there.
async function answer(name) {
  const reply = await registry.handle({ id: 1, method: "status.get", params: { name } });
  assert.equal(reply.error, undefined, `status.get ${name} failed: ${JSON.stringify(reply.error)}`);
  return reply.result;
}

// contract: status.values.grid-recorded-in-the-fixtures, status.values.chrome-controls-width-is-the-window-button-end
test("the page answers the recorded core.grid and core.chrome values of the one-card fixture", { timeout: 10000 }, async () => {
  for (const kase of cases.filter((kase) => kase.scenario === "one-card" && ["core.grid", "core.chrome"].includes(kase.status))) {
    assert.deepEqual(await answer(kase.status), JSON.parse(kase.value), `${kase.name}: the page answers another value than the case records`);
  }
});
