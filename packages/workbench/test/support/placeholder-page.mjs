// The page workbench of the placeholder tests, without a host, as in the browser runtime: the page modules in JSDOM with the fixture plugin
// fixture-placeholder, which declares the tab params {path: string}, the registry with the core declarations and the core entries, and a
// plane whose layouts wait for the draw that the test runs (onLayout), so a test reads the statuses of a layout before a frame draws it
// ([plugins that are not loaded](../../../../docs/spec/plugins.md#plugins-that-are-not-loaded)).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";
import { pageMemorySaver } from "./memory-saver.mjs";
import { pageMarkup } from "./page-markup.mjs";

const dom = new JSDOM(pageMarkup(), { url: "http://localhost/", pretendToBeVisual: true });
dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
for (const [name, value] of Object.entries({ window: dom.window, document: dom.window.document, location: dom.window.location,
  getComputedStyle: dom.window.getComputedStyle.bind(dom.window), CSS: dom.window.CSS, PointerEvent: dom.window.PointerEvent,
  MouseEvent: dom.window.MouseEvent, ErrorEvent: dom.window.ErrorEvent,
  addEventListener: dom.window.addEventListener.bind(dom.window), dispatchEvent: dom.window.dispatchEvent.bind(dom.window),
  // The plane aligns itself to the device pixel grid of this scale on every draw (device-grid.js).
  devicePixelRatio: dom.window.devicePixelRatio })) {
  Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
}
// JSDOM has no layout engine and does not load the application stylesheet: the plane gets a size with room to split.
const planeElement = document.getElementById("plane");
Object.defineProperty(planeElement, "clientWidth", { value: 800 });
Object.defineProperty(planeElement, "clientHeight", { value: 600 });
const style = document.createElement("style");
style.textContent = ".card { --bw: 1px; --divider: 1px; }";
document.head.appendChild(style);
Object.defineProperty(document, "adoptedStyleSheets", { value: [] });

export const PLUGIN = "fixture-placeholder";

const { installEnvironment } = await import("../../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: PLUGIN, title: "first" }, { plugin: PLUGIN, title: "second" }] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: [{ id: PLUGIN, package: "@fixture/placeholder", version: "0.0.1", folder: "/installed/plugin", manifest: {
  id: PLUGIN, name: "Fixture", description: "검사용 표면.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/index.html" }, params: { type: "object", properties: { path: { type: "string" } } } },
} }] }), [], "the fixture environment refused a plugin");
export const { registry } = await import("../../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../../exposure.json", import.meta.url), "utf8")).exposes);
export const plane = await import("../../plane.js");
const { installCoreExposure } = await import("../../core-exposure.js");
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver: await pageMemorySaver() });

// The draw of the last layout of the plane, which waits until the test runs it.
let held = null;
plane.onLayout((made, draw) => { held = draw; });

/** Whether a layout of the plane waits for its draw. */
export const drawWaits = () => held !== null;

/** Runs the draw of the layout that waits for it. */
export function drawHeld() {
  assert.notEqual(held, null, "no layout waits for its draw");
  const draw = held;
  held = null;
  draw();
}

/**
 * Adopts a new space in the plane whose card main holds the tabs first and second of the fixture plugin, first active, after change(tabs)
 * changed the stored tabs, and returns the tabs of the card. The draw of the layout waits.
 */
export function adoptTabs(change) {
  let draws = 0;
  const kept = plane.fresh((bytes) => bytes.fill(++draws));
  change(kept.state.root.data.tabs);
  plane.adopt(kept, "spc-aaaaaa");
  return plane.currentGrid().card("main").data.tabs;
}

/** The rows of core.surfaces that report a placeholder. */
export async function placeholderRows() {
  const answer = await registry.handle({ method: "status.get", params: { name: "core.surfaces" } });
  assert.equal(answer.error, undefined, `core.surfaces answered ${JSON.stringify(answer.error)}`);
  return answer.result.filter((row) => row.placeholder !== null);
}
