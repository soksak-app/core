// The recorded status values of docs/spec/cases/status-values.json run against the page: each case of the file is answered by the page in
// the fixture of its scenario, one-card (a window of one card that shows tab-a of the plugin term) or session-open-unshown (tab-owner has
// opened the session s-1 of term and no tab shows it), and the answer is compared as JSON with the recorded value (docs/spec/host-contract.md#workbench-cases).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
import { pageMarkup } from "./support/page-markup.mjs";

const TERM = "term";
const SIDECAR = "@scope/term-sidecar";
const OWNER = "tab-owner";
// The page-wire case answers the calls of the page in order; it is selected before the modules that read the host are imported.
const wire = selectPageWire("owned-sessions-open");
// The sidecar of term opens the session s-1 for the owner surface; the case answers the creation with the identifier of the page.
wire.declareReply("sidecarSessions", { result: { sessions: [] } });
wire.declareReply("sidecarListen", { result: null });
wire.declareReply("sidecarSend", [
  { result: { session: "s-1", creation: "$creation-1" } },
]);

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
Object.defineProperty(document.getElementById("plane"), "clientWidth", { value: 1200 });
Object.defineProperty(document.getElementById("plane"), "clientHeight", { value: 800 });
const style = document.createElement("style");
style.textContent = ".card { --bw: 1px; --divider: 1px; }";
document.head.appendChild(style);
Object.defineProperty(document, "adoptedStyleSheets", { value: [] });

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
const { openOwnedSession } = await import("../owned-sessions.js");
const { logGate, logPolicyOf } = await import("../log-gate.js");
logGate.set(logPolicyOf({ lifecycle: "info" }));
const { pageMemorySaver } = await import("./support/memory-saver.mjs");
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver: await pageMemorySaver() });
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

// contract: status.values.sessions-recorded-in-the-fixtures, status.values.grid-recorded-in-the-fixtures
test("the page answers the recorded status values of the fixtures in the same JSON as the case file", { timeout: 10000 }, async () => {
  // The one-card scenario answers core.grid and core.sessions before any session is opened.
  for (const kase of cases.filter((kase) => kase.scenario === "one-card")) {
    assert.deepEqual(await answer(kase.status), JSON.parse(kase.value), `${kase.name}: the page answers another value than the case records`);
  }
  // The session-open-unshown scenario: tab-owner opens s-1 of term, and no tab shows it.
  await openOwnedSession({ plugin: TERM, params: {}, size: { width: 640, height: 384, scale: 2 } }, OWNER);
  for (const kase of cases.filter((kase) => kase.scenario === "session-open-unshown")) {
    assert.deepEqual(await answer(kase.status), JSON.parse(kase.value), `${kase.name}: the page answers another value than the case records`);
  }
});
