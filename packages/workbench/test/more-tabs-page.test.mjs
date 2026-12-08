// The card head of the page folds the tabs that do not fit beside its tools into the chip +N after the tabs it keeps, keeps the
// widest tabs that fit with the chip so a selection changes no stage, marks the chip while a folded tab needs the person, reports the
// kept tabs and the chip in core.grid and opens the tab list of the card on a press of the chip (docs/spec/example-model.md#card-tabs).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMemorySaver } from "./support/memory-saver.mjs";
import { CHROME } from "../chrome-metrics.js";
import { headLead } from "../head-fit.js";
import { pageMarkup } from "./support/page-markup.mjs";

const dom = new JSDOM(pageMarkup(), { url: "http://localhost/", pretendToBeVisual: true });
dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
for (const [name, value] of Object.entries({ window: dom.window, document: dom.window.document, location: dom.window.location,
  getComputedStyle: dom.window.getComputedStyle.bind(dom.window), CSS: dom.window.CSS, PointerEvent: dom.window.PointerEvent,
  MouseEvent: dom.window.MouseEvent, ErrorEvent: dom.window.ErrorEvent,
  addEventListener: dom.window.addEventListener.bind(dom.window), dispatchEvent: dom.window.dispatchEvent.bind(dom.window),
  devicePixelRatio: dom.window.devicePixelRatio })) {
  Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
}
// JSDOM has no layout engine and does not load the application stylesheet: the plane gets a size, and the head its widths below.
const planeElement = document.getElementById("plane");
Object.defineProperty(planeElement, "clientWidth", { value: 1600 });
Object.defineProperty(planeElement, "clientHeight", { value: 1200 });
const style = document.createElement("style");
style.textContent = ".card { --bw: 1px; --divider: 1px; }";
document.head.appendChild(style);
Object.defineProperty(document, "adoptedStyleSheets", { value: [] });

const PLAIN = "fixture-plain";
const WINDOW = "main";
const TABS = ["tab-aaaaa1", "tab-aaaaa2", "tab-aaaaa3", "tab-aaaaa4", "tab-aaaaa5"];
const { installEnvironment } = await import("../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: PLAIN, title: "t" }] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: [
  { id: PLAIN, package: "@fixture/plain", version: "0.0.1", folder: "/installed/plugin", manifest: { id: PLAIN, name: PLAIN,
    description: "검사용 표면.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
    surface: { composition: { kind: "view", page: "ui/index.html" } } } },
] }), [], "the fixture environment refused a plugin");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const { begin } = await import("../projects.js");
const plane = await import("../plane.js");
const { installCoreExposure } = await import("../core-exposure.js");
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver: await pageMemorySaver() });
plane.nameWindow(WINDOW);

const view = (id) => ({ id, plugin: PLAIN, title: id, origin: { directory: null }, role: null });
const layout = (active) => ({ focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: 1,
  state: { root: { card: "main", data: { tabs: TABS.map(view), activeId: active } } } });
begin({ common: {}, open: [], projects: [{ id: "prj-aaaaaa", root: "/work/project", spaces: [
  { id: "spc-aaaaaa", title: "SPACE1", layout: layout(TABS[0]) },
], activeSpaceId: "spc-aaaaaa", named: 1 }] });

// The measured widths: each tab 100, the tool row 150, a tool 24 and the chip 28 at its widest text +4.
const TAB = 100, TOOLS = 150, CHIP = 28;
const length = (name) => parseFloat(CHROME[name]);
// The width at which two tabs and the chip fit beside the tools and three do not: the paddings, the lead, the gap after it, the tools
// and the gap before them, two tabs with a tab gap after each, the chip and 10 to spare.
const someWidth = 2 * length("card-head-pad") + headLead(CHROME) + 2 * length("card-head-gap") + TOOLS + 2 * (TAB + length("card-tabs-gap"))
  + CHIP + 10;

const chrome = () => planeElement.querySelector('.card[data-card-id="main"] > .chrome');
const chip = () => chrome().querySelector('[data-expose="core.card.more-tabs"]');
/** The ids of the tabs that the head draws, in their order. */
const drawnTabs = () => [...chrome().querySelectorAll(".tab")].filter((tab) => tab.dataset.folded !== "true").map((tab) => tab.dataset.tabId);

/** Shows the card main with the five tabs and tab active at width, the head measured at the widths above. */
function draw(active, width) {
  plane.closePicker("fixture reset");
  plane.adopt(layout(active), "spc-aaaaaa");
  plane.settle();
  measure(width);
}

/** Gives the head of main its widths and fits it again. */
function measure(width) {
  const head = chrome();
  Object.defineProperty(head, "clientWidth", { value: width, configurable: true });
  const rect = (w) => () => ({ x: 0, y: 0, width: w, height: 24, top: 0, left: 0, right: w, bottom: 24 });
  head.querySelector(".chrome__acts").getBoundingClientRect = rect(TOOLS);
  for (const act of head.querySelectorAll(".chrome__act")) act.getBoundingClientRect = rect(24);
  for (const tab of head.querySelectorAll(".tab")) tab.getBoundingClientRect = rect(TAB);
  const more = chip();
  assert.ok(more, "the head holds the chip of the folded tabs");
  more.getBoundingClientRect = rect(CHIP);
  plane.redrawActivities();
  plane.settle();
}

test("a head too narrow for every tab keeps the first tabs and folds the others into the chip +N", { timeout: 5000 }, () => {
  draw(TABS[0], someWidth);
  assert.equal(chrome().dataset.fit, "some");
  assert.deepEqual(drawnTabs(), TABS.slice(0, 2), "the head draws the first two tabs in their order");
  assert.equal(chip().hidden, false, "the chip stands after the kept tabs");
  assert.equal(chip().textContent, "+3", "the chip counts the three folded tabs");
  assert.equal(chip().dataset.alert, "false", "no folded tab needs the person");
  const acts = plane.cardActs("main");
  assert.equal(acts.fit, "some");
  assert.deepEqual(acts.kept, TABS.slice(0, 2), "core.grid reports the kept tabs");
  assert.deepEqual(acts.more, { count: 3, alert: false }, "core.grid reports the chip");
});

test("an active tab past the kept tabs takes the place of the last one, and the stage stays", { timeout: 5000 }, () => {
  draw(TABS[4], someWidth);
  assert.equal(chrome().dataset.fit, "some", "a selection changes no stage");
  assert.deepEqual(drawnTabs(), [TABS[0], TABS[4]], "the first tab and the active tab stand in their order");
  assert.equal(chip().textContent, "+3");
  assert.deepEqual(plane.cardActs("main").kept, [TABS[0], TABS[4]]);
  // A folded tab has no place on the strip: a point before the middle of the first tab names index 0, and one after it the place of
  // the active tab among all the tabs, as the drawn tabs stand (docs/spec/groups.md#target-search).
  const card = plane.currentTree().rect("main");
  const rect = (left, width) => () => ({ x: left, y: card.y, left, top: card.y, width, height: 24, right: left + width, bottom: card.y + 24 });
  for (const tab of chrome().querySelectorAll(".tab")) tab.getBoundingClientRect = rect(0, 0);
  chrome().querySelector(`.tab[data-tab-id="${TABS[0]}"]`).getBoundingClientRect = rect(card.x + 10, TAB);
  chrome().querySelector(`.tab[data-tab-id="${TABS[4]}"]`).getBoundingClientRect = rect(card.x + 120, TAB);
  const band = plane.dropBands();
  const y = card.y + band.headerPx - 2;
  assert.deepEqual(plane.dropHit(card.x + 50, y, band), { card: "main", zone: "strip", index: 0 });
  assert.deepEqual(plane.dropHit(card.x + 150, y, band), { card: "main", zone: "strip", index: 4 });
});

test("a folded tab that needs the person marks the chip, and a shown one does not", { timeout: 5000 }, () => {
  draw(TABS[0], someWidth);
  plane.setActivityReader(() => ({ tabs: { [TABS[3]]: "attention" }, groups: {} }));
  try {
    measure(someWidth);
    assert.equal(chip().dataset.alert, "true", "the chip draws the warn outline");
    assert.deepEqual(plane.cardActs("main").more, { count: 3, alert: true });
    plane.setActivityReader(() => ({ tabs: { [TABS[0]]: "attention" }, groups: {} }));
    measure(someWidth);
    assert.equal(chip().dataset.alert, "false", "a shown tab that needs the person does not mark the chip");
    assert.deepEqual(plane.cardActs("main").more, { count: 3, alert: false });
  } finally {
    plane.setActivityReader(() => ({ tabs: {}, groups: {} }));
  }
});

test("a press of the chip opens the tab list of the card", { timeout: 5000 }, async () => {
  draw(TABS[0], someWidth);
  chip().dispatchEvent(new MouseEvent("click", { bubbles: true }));
  await new Promise((resolve) => setImmediate(resolve));
  const picker = plane.pickerState();
  assert.equal(picker.open, true, "the press opens a list");
  assert.deepEqual(picker.items.map((item) => item.key), TABS, "the list holds every tab of the card, as core.card.tab-list does");
  plane.closePicker("test end");
});

test("a head that holds every tab draws no chip and does not scroll", { timeout: 5000 }, () => {
  draw(TABS[0], 1200);
  assert.equal(chrome().dataset.fit, "strip");
  assert.deepEqual(drawnTabs(), TABS);
  assert.equal(chip().hidden, true, "the strip draws no chip");
  assert.deepEqual(plane.cardActs("main").more, null);
  assert.deepEqual(plane.cardActs("main").kept, TABS);
});
