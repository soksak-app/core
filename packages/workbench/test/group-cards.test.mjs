// The drawing of the group cards of the page workbench (docs/spec/groups.md#drawing): each group card is one container, its frame on the
// drawn rectangle of the group tree filled with the color of its level, its header the band of head-h at the top of the frame with the name and the
// head buttons of the group, and the cards inside it one gap inside the frame below the header. A fullscreen group card is laid out as
// the whole area (docs/spec/groups.md#card-commands-on-a-group-card). The plane of each test holds the group card card-4 of card-1 and
// card-2 beside card-3 of the root level.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMemorySaver } from "./support/memory-saver.mjs";
import { CHROME, THEME_BORDER_WIDTHS } from "../chrome-metrics.js";
import { minimumCardWidth } from "../head-fit.js";
import { pageMarkup } from "./support/page-markup.mjs";

const markup = pageMarkup();
const dom = new JSDOM(markup, { url: "http://localhost/", pretendToBeVisual: true });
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
Object.defineProperty(planeElement, "clientWidth", { value: 1600 });
Object.defineProperty(planeElement, "clientHeight", { value: 1200 });
const style = document.createElement("style");
style.textContent = ".card { --bw: 1px; --divider: 1px; }";
document.head.appendChild(style);
Object.defineProperty(document, "adoptedStyleSheets", { value: [] });

const SESSION = "fixture-session";
const EDITOR = "fixture-editor";
const PLAIN = "fixture-plain";
const SERVICE = "fixture-service";
const WINDOW = "main";
const manifest = (id, surface) => ({ id, name: id, description: "검사용 표면.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/index.html" }, ...surface } });

const { installEnvironment } = await import("../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: PLAIN, title: "t" }] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: [
  { id: SESSION, package: "@fixture/session", version: "0.0.1", folder: "/installed/plugin", manifest: manifest(SESSION, {
    params: { type: "object", properties: { name: { type: "string" }, size: { type: "number" }, flags: { type: "object" } } } }) },
  { id: EDITOR, package: "@fixture/editor", version: "0.0.1", folder: "/installed/plugin", manifest: manifest(EDITOR, {
    params: { type: "object", properties: { path: { type: "string" } } }, opens: { extensions: ["html"] } }) },
  { id: PLAIN, package: "@fixture/plain", version: "0.0.1", folder: "/installed/plugin", manifest: manifest(PLAIN, {}) },
  // A plugin without a surface, which has no tab.
  { id: SERVICE, package: "@fixture/service", version: "0.0.1", folder: "/installed/plugin",
    manifest: { id: SERVICE, name: SERVICE, description: "검사용 서비스.", maker: "soksak fixtures", service: { page: "ui/service.html" } } },
] }), [], "the fixture environment refused a plugin");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const { begin } = await import("../projects.js");
const reports = await import("../tab-reports.js");
const plane = await import("../plane.js");
const { coreChanged, installCoreExposure } = await import("../core-exposure.js");
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver: await pageMemorySaver() });
// The window of the page has the name that its start document carries (docs/spec/native-host.md#page-start).
plane.nameWindow(WINDOW);

const view = (id, plugin) => ({ id, plugin, title: id, origin: { directory: null }, role: null });
const content = (id, tabs) => ({ card: id, data: { tabs, activeId: tabs[0].id } });
/** A box of the group card id with its name and leader around the cut along x of the kids, each [share, node]. */
const box = (id, name, leader, kids) => ({ box: id, data: { name, leader }, inner: row(kids) });
/** A cut along x of the kids, each [share, node]. */
const row = (kids) => ({ cut: "x", kids: kids.map(([share, node]) => ({ share, node })) });
begin({ common: {}, open: [], projects: [{ id: "prj-aaaaaa", root: "/work/project", spaces: [
  { id: "spc-aaaaaa", title: "SPACE1", layout: { focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main",
    lastCard: 1, state: { root: content("main", [view("tab-aaaaa1", PLAIN)]) } } },
  { id: "spc-bbbbbb", title: "SPACE2", layout: { focusedId: "card-8", named: 0, windowSidebars: {}, sidebars: {}, lastCard: 10, leader: "card-10",
    state: { root: box("card-10", "그룹 1", "card-8", [[0.5, content("card-8", [view("tab-ooooo1", PLAIN)])], [0.5, content("card-9", [view("tab-ooooo2", PLAIN)])]]) } } },
], activeSpaceId: "spc-aaaaaa", named: 2 }] });

/** Shows three cards in a row, card-1, card-2 and card-3, whose first two are the group card-4 with the default group name of number 1, with card-1 focused. */
function arrange() {
  plane.closePicker("fixture reset");
  if (plane.currentGrid()) for (const card of plane.currentGrid().cards) for (const tab of plane.tabsOf(card)) reports.forgetTab(tab.id);
  plane.adopt({ focusedId: "card-1", named: 0, windowSidebars: {}, sidebars: {}, lastCard: 4, leader: "card-4",
    state: { root: row([
      [0.75, box("card-4", "그룹 1", "card-1", [[0.5, content("card-1", [view("tab-aaaaa1", PLAIN)])], [0.5, content("card-2", [view("tab-aaaaa2", PLAIN)])]])],
      [0.25, content("card-3", [view("tab-aaaaa3", PLAIN)])],
    ]) } }, "spc-aaaaaa");
  plane.settle();
}
const run = (name, params) => registry.run(name, params);
const { currentGroupLook } = await import("../settings.js");

/** The rectangle at which the element of a card or a group card stands, as {x, y, w, h}. */
const placed = (element) => ({ x: parseFloat(element.style.left), y: parseFloat(element.style.top), w: parseFloat(element.style.width),
  h: parseFloat(element.style.height) });
const near = (actual, expected, what) => {
  for (const key of ["x", "y", "w", "h"]) {
    assert.ok(Math.abs(actual[key] - expected[key]) < 1, `${what} ${key} is ${actual[key]}, not ${expected[key]}`);
  }
};
const cardElement = (id) => planeElement.querySelector(`.card[data-card-id="${id}"]`);
const groupElement = (id) => planeElement.querySelector(`.group[data-group-card="${id}"]`);

// contract: group.cards.draw-the-header
test("a group card is one container at its drawn rectangle with the fill of its level and its header inside the frame", { timeout: 5000 }, () => {
  arrange();
  const tree = plane.currentTree();
  const group = groupElement("card-4");
  assert.ok(group, "the group card card-4 is drawn");
  assert.equal(group.dataset.expose, "core.group");
  assert.equal(group.hidden, false);
  near(placed(group), tree.rect("card-4"), "the frame of card-4");
  // The fill is the color parameter body of groupCard, which the page gives as the custom property of the frame.
  assert.equal(group.style.getPropertyValue("--group-body"), currentGroupLook(1).body, "the frame is filled with the body of level 1");
  const header = group.querySelector('[data-expose="core.group.header"]');
  assert.ok(header, "the group card has its header");
  // The colors of groupHead are its color parameters, which the page gives as the custom properties of the header (F1987-40.02).
  assert.equal(header.style.getPropertyValue("--group__head-head"), currentGroupLook(1).head, "the header is drawn in the color of the head of a card");
  assert.equal(header.style.getPropertyValue("--group__head-line"), currentGroupLook(1).line, "the header draws the line below it in the color of groupLook");
  assert.equal(header.querySelector('[data-expose="core.group.name"]').textContent, "그룹 1");
  assert.deepEqual([...header.querySelectorAll(".chrome__acts .chrome__act")].map((button) => button.dataset.expose),
    ["core.group.split-x", "core.group.split-y", "core.group.group-x", "core.group.group-y", "core.card.leader", "core.group.fullscreen",
      "core.group.close"]);
  assert.deepEqual([...header.querySelectorAll(".chrome__acts .chrome__act")].map((button) => button.dataset.command),
    ["core.card.menu", "core.card.menu", "core.card.menu", "core.card.menu", "core.group.leader", "core.card.fullscreen", "core.group.menu"]);
  assert.deepEqual([...header.querySelectorAll(".chrome__acts .chrome__act")].slice(0, 4).map((button) => JSON.parse(button.dataset.params).menu),
    ["split-x", "split-y", "group-x", "group-y"], "a group header holds the four split buttons and no add button");
  // The frames stand below the cards.
  const order = [...planeElement.children];
  assert.ok(order.indexOf(group) < order.indexOf(cardElement("card-1")), "the frame comes before the cards in paint order");
  for (const id of ["card-1", "card-2", "card-3"]) near(placed(cardElement(id)), tree.rect(id), `card ${id}`);
  const head = tree.headRect("card-4");
  assert.ok(placed(cardElement("card-1")).y >= head.y + head.h, "card-1 stands below the header of card-4");
});

test("a group card that the tree no longer holds is removed from the plane", { timeout: 5000 }, async () => {
  arrange();
  assert.ok(groupElement("card-4"), "the group card card-4 is drawn before it is dissolved");
  await run("core.group.dissolve", { group: "card-4" });
  assert.equal(groupElement("card-4"), null);
});

// contract: group.menu.closes-or-dissolves-the-group
test("the close menu of a group closes the group with its cards or dissolves it", { timeout: 5000 }, async () => {
  // The group card card-7 of card-1 and card-2 beside card-3; the window dissolves card-7 once, since no identifier is issued twice.
  plane.closePicker("fixture reset");
  plane.adopt({ focusedId: "card-1", named: 0, windowSidebars: {}, sidebars: {}, lastCard: 7, leader: "card-7",
    state: { root: row([
      [0.75, box("card-7", "그룹 1", "card-1", [[0.5, content("card-1", [view("tab-aaaaa1", PLAIN)])], [0.5, content("card-2", [view("tab-aaaaa2", PLAIN)])]])],
      [0.25, content("card-3", [view("tab-aaaaa3", PLAIN)])],
    ]) } }, "spc-aaaaaa");
  plane.settle();
  const before = JSON.stringify(plane.currentGrid().toJSON());
  await run("core.group.menu", { group: "card-7" });
  const menu = plane.pickerState();
  assert.deepEqual([menu.open, menu.title], [true, "그룹 메뉴"]);
  assert.deepEqual(menu.items.map((item) => [item.key, item.name, item.icon]), [["close", "그룹 닫기", false], ["dissolve", "그룹 풀기", false]],
    "neither item draws an icon");
  assert.equal(JSON.stringify(plane.currentGrid().toJSON()), before, "the menu changes no layout");
  await run("core.group.menu", { group: "card-7" });
  assert.equal(plane.pickerState().open, false, "the same command closes the menu");
  await run("core.group.menu", { group: "card-7" });
  await run("core.picker.pick", { index: 1 });
  const dissolved = await registry.handle({ id: 1, method: "status.get", params: { name: "core.grid" } });
  assert.deepEqual([dissolved.result.groups, dissolved.result.cards.map((card) => card.id)], [[], ["card-1", "card-2", "card-3"]],
    "the members of card-7 take its place");
  assert.deepEqual(await run("core.group.dissolve", { group: "card-7" }), { dissolved: true }, "a dissolved group answers again");
  await assert.rejects(run("core.group.menu", { group: "card-3" }), { message: "card card-3 is not a group" });
  arrange();
  await run("core.group.menu", { group: "card-4" });
  await run("core.picker.pick", { index: 0 });
  const closed = await registry.handle({ id: 1, method: "status.get", params: { name: "core.grid" } });
  assert.deepEqual([closed.result.groups, closed.result.cards.map((card) => card.id)], [[], ["card-3"]],
    "card-4 closes with the cards inside it");
  assert.equal(plane.capture().focusedId, null, "the close of the focused card-1 leaves no card focused");
  // A fullscreen card refuses the menu, whose every item changes the layout, and no menu opens.
  arrange();
  await run("core.card.fullscreen", { card: "card-4" });
  await assert.rejects(run("core.group.menu", { group: "card-4" }),
    { message: "card card-4: the layout does not change while card card-4 is fullscreen; restore the arrangement first" });
  assert.equal(plane.pickerState().open, false, "the refused command opens no menu");
  await run("core.card.fullscreen", { card: "card-4" });
});

/** The group card card-6 holds the group card card-5 of card-1 and card-2 and the card card-3, beside card-4 of the root level. */
function arrangeNested(focusedId) {
  plane.closePicker("fixture reset");
  if (plane.currentGrid()) for (const card of plane.currentGrid().cards) for (const tab of plane.tabsOf(card)) reports.forgetTab(tab.id);
  plane.adopt({ focusedId, named: 0, windowSidebars: {}, sidebars: {}, lastCard: 6, leader: "card-6",
    state: { root: row([
      [0.75, box("card-6", "그룹 2", "card-5", [
        [2 / 3, box("card-5", "그룹 1", "card-1", [[0.5, content("card-1", [view("tab-aaaaa1", PLAIN)])], [0.5, content("card-2", [view("tab-aaaaa2", PLAIN)])]])],
        [1 / 3, content("card-3", [view("tab-aaaaa3", PLAIN)])],
      ])],
      [0.25, content("card-4", [view("tab-aaaaa4", PLAIN)])],
    ]) } }, "spc-aaaaaa");
  plane.settle();
}

test("each group card that holds the focused card marks its frame with the focus faded by group-focus-fade for each level", { timeout: 5000 }, async () => {
  const fade = Number(JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome["group-focus-fade"]);
  assert.ok(fade > 0 && fade < 1 && fade ** 2 >= 0.3, `group-focus-fade ${fade} keeps two levels visible`);
  const marks = () => Object.fromEntries(["card-5", "card-6"].map((id) => [id,
    { focus: groupElement(id).dataset.focus ?? null, share: groupElement(id).style.getPropertyValue("--group-focus") }]));
  const focusOf = async (id) => (await run("core.card.get", { card: id })).focus;
  arrangeNested("card-1");
  assert.deepEqual(marks(), { "card-5": { focus: "1", share: `${100 * fade}%` }, "card-6": { focus: "2", share: `${100 * fade ** 2}%` } },
    "card-1 inside card-5 inside card-6");
  assert.deepEqual([await focusOf("card-5"), await focusOf("card-6")], [1, 2]);
  await run("core.card.focus", { card: "card-3" });
  assert.deepEqual(marks(), { "card-5": { focus: null, share: "" }, "card-6": { focus: "1", share: `${100 * fade}%` } },
    "the marks follow the focus to card-3 in the draw that moves it");
  assert.deepEqual([await focusOf("card-5"), await focusOf("card-6")], [null, 1]);
  await run("core.card.focus", { card: "card-4" });
  assert.deepEqual(marks(), { "card-5": { focus: null, share: "" }, "card-6": { focus: null, share: "" } }, "card-4 stands outside every group");
  assert.deepEqual([await focusOf("card-5"), await focusOf("card-6")], [null, null]);
});

// contract: group.fullscreen.presents-the-group-card
test("a fullscreen group card is laid out as the whole area and a focus inside it keeps it fullscreen", { timeout: 5000 }, async () => {
  arrange();
  await run("core.card.fullscreen", { card: "card-4" });
  const tree = plane.currentTree();
  const grid = plane.currentGrid();
  const shown = tree.fullscreen("card-4", { x: 0, y: 0, w: grid.width, h: grid.height });
  near(placed(groupElement("card-4")), shown.get("card-4"), "the fullscreen frame of card-4");
  for (const id of ["card-1", "card-2"]) near(placed(cardElement(id)), shown.get(id), `card ${id} inside the fullscreen group card`);
  assert.equal(placed(cardElement("card-3")).w, 0, "card-3 outside the fullscreen group card is hidden");
  assert.equal(groupElement("card-4").querySelector('[data-expose="core.group.fullscreen"]').getAttribute("aria-pressed"), "true");
  await run("core.card.focus", { card: "card-2" });
  assert.equal(plane.fullscreenCard(), "card-4", "a focus of a card inside the fullscreen group card keeps it fullscreen");
  await run("core.card.fullscreen", { card: "card-4" });
  assert.equal(plane.fullscreenCard(), null, "a second press restores the arrangement");
});

const headTools = (id) => [...cardElement(id).querySelectorAll(".chrome__acts .chrome__act:not(.chrome__side)")];
const pick = async (plugin) => {
  const { items } = plane.pickerState();
  const index = items.findIndex((item) => item.key === plugin);
  assert.ok(index >= 0, `the open menu lists ${plugin}`);
  await run("core.picker.pick", { index });
};

// A head holds four split buttons, each named by its result and its direction: the splits beside the card and the group splits toward
// right and bottom, which are enabled while their group succeeds and are never hidden (docs/spec/groups.md#headers).
test("a content card head shows the split and group split buttons toward each direction and the leader button pressed on its leader", { timeout: 5000 }, () => {
  arrange();
  assert.deepEqual(headTools("card-1").map((button) => button.dataset.expose),
    ["core.card.add", "core.card.split-x", "core.card.split-y", "core.card.group-x", "core.card.group-y", "core.card.leader",
      "core.card.fullscreen", "core.card.close"]);
  const button = (id, name) => cardElement(id).querySelector(`[data-expose="${name}"]`);
  for (const [name, menu, title] of [["core.card.group-x", "group-x", "그룹으로 좌우 분할"], ["core.card.group-y", "group-y", "그룹으로 상하 분할"]]) {
    assert.equal(button("card-1", name).hidden, false, `${name} is shown`);
    assert.equal(button("card-1", name).disabled, false, `${name} is enabled while its group succeeds`);
    assert.equal(button("card-1", name).title, title);
    assert.equal(button("card-1", name).dataset.command, "core.card.menu");
    assert.deepEqual(JSON.parse(button("card-1", name).dataset.params), { card: "card-1", menu });
  }
  assert.equal(button("card-1", "core.card.leader").dataset.command, "core.group.leader");
  assert.deepEqual(["card-1", "card-2", "card-3"].map((id) => [button(id, "core.card.leader").hidden, button(id, "core.card.leader").getAttribute("aria-pressed")]),
    [[false, "true"], [false, "false"], [false, "false"]], "card-1 leads its level, card-2 does not, and card-4 leads the root level of card-3");
});

// The group split buttons draw the split icons of their sides at the size of the split buttons, and one rounded frame encloses the pair,
// with the padding card-group-frame-pad between the frame and the buttons and the radius card-group-frame-radius, in the header band
// (docs/spec/groups.md#headers). JSDOM has no layout, so the frame is judged by the rule of the stylesheet that draws it.
test("the group split buttons draw the split icons and one frame encloses the pair with the declared padding", { timeout: 5000 }, () => {
  arrange();
  const sheet = document.createElement("style");
  sheet.textContent = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  document.head.appendChild(sheet);
  try {
    const rule = [...sheet.sheet.cssRules].find((r) => r.selectorText === ".chrome__pair");
    const heads = [["card-1", cardElement("card-1"), "core.card"], ["card-4", groupElement("card-4"), "core.group"]];
    for (const [id, head, prefix] of heads) {
      const named = (name) => head.querySelector(`[data-expose="${prefix}.${name}"]`);
      const [gx, gy] = [named("group-x"), named("group-y")];
      for (const [button, split] of [[gx, named("split-x")], [gy, named("split-y")]]) {
        const where = `${id} ${button.dataset.expose}`;
        // (a) the icon is the split icon of the same side, in the svg of the same box.
        assert.equal(button.querySelector("svg").outerHTML, split.querySelector("svg").outerHTML, `${where} draws another icon than ${split.dataset.expose}`);
        // (c) the button is a head button of the size of the split button.
        assert.equal(button.className, split.className, `${where} class`);
      }
      // (b) one frame holds the two group split buttons, and nothing else.
      const frame = gx.parentElement;
      assert.equal(frame.className, "chrome__pair", `${id}: the group split buttons stand in ${frame.className}, not in one frame`);
      assert.deepEqual([...frame.children], [gx, gy], `${id}: the frame holds other elements than the two group split buttons`);
      assert.equal(head.querySelector(".chrome__acts").contains(frame), true, `${id}: the frame stands outside the tool row`);
    }
    assert.ok(rule, "the stylesheet draws no .chrome__pair");
    assert.deepEqual(["padding", "border-radius", "border"].map((name) => rule.style.getPropertyValue(name)),
      ["var(--card-group-frame-pad)", "var(--card-group-frame-radius)", "var(--bw) solid var(--edge)"], "the frame of the pair");
    // (c) the header keeps the head height.
    assert.equal(groupElement("card-4").querySelector(".group__head").style.height, `${plane.currentTree().options.head}px`);
  } finally {
    sheet.remove();
  }
});

// The tool row and the frame of the group split buttons centre their items on one line, so the buttons inside the frame stand on the
// centre line of the other buttons of the row (docs/spec/groups.md#headers). JSDOM computes no layout, so the declared rules of the
// stylesheet stand in for the measured positions: a row without centring stretches its items, and the buttons of a fixed height then
// stand at the top of the row while the taller frame puts its buttons lower.
test("the tool row and the frame of the group split buttons centre their buttons on one line", { timeout: 5000 }, () => {
  const sheet = document.createElement("style");
  sheet.textContent = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  document.head.appendChild(sheet);
  try {
    const rule = (selector) => [...sheet.sheet.cssRules].find((r) => r.selectorText === selector);
    for (const selector of [".chrome__acts", ".chrome__pair"]) {
      const style = rule(selector)?.style;
      assert.deepEqual([style?.getPropertyValue("display"), style?.getPropertyValue("align-items")], ["flex", "center"],
        `${selector} does not centre its items as a flex row`);
    }
  } finally {
    sheet.remove();
  }
});

// Each group split menu groups the card toward its own side, whatever the shape of the card, and each press sends a new request, so a
// second press groups the card again (docs/spec/groups.md#headers, docs/spec/groups.md#idempotency).
test("core.card.menu group-x and group-y group the card with a new card toward right and toward bottom", { timeout: 5000 }, async () => {
  for (const [menu, side] of [["group-x", "right"], ["group-y", "bottom"]]) {
    arrange();
    await run("core.card.menu", { card: "card-3", menu });
    assert.equal(plane.pickerState().open, true);
    await pick(PLAIN);
    const tree = plane.currentTree();
    const made = tree.parentOf("card-3");
    assert.ok(made, `${menu}: card-3 is a member of a new group card`);
    assert.equal(made.members.length, 2);
    const born = made.members.find((member) => member !== "card-3");
    assert.equal(tree.neighbour("card-3", side), born, `${menu}: the new card stands toward ${side}`);
  }
  // card-3 is drawn higher than wide, so it has the room for a second group toward bottom.
  const first = plane.currentTree().parentOf("card-3").card;
  await run("core.card.menu", { card: "card-3", menu: "group-y" });
  await pick(PLAIN);
  assert.notEqual(plane.currentTree().parentOf("card-3").card, first, "a second press groups card-3 again");
});

// A group header holds no add button, so its add menu is refused (docs/spec/groups.md#headers).
test("core.card.menu on a group card opens the menu of its header, whose items act on the group card", { timeout: 5000 }, async () => {
  arrange();
  await assert.rejects(run("core.card.menu", { card: "card-4", menu: "add" }),
    (error) => error.message === "card card-4 is a group; a group header has no add menu");
  assert.equal(plane.pickerState().open, false, "no menu opens for the add of a group card");
  await run("core.card.menu", { card: "card-4", menu: "group-y" });
  await pick(PLAIN);
  const wrapped = plane.currentTree().parentOf("card-4");
  assert.ok(wrapped && wrapped.members.length === 2, "the group split of the group card wraps it with a new card in a new group");
  assert.equal(plane.currentTree().neighbour("card-4", "bottom"), wrapped.members.find((member) => typeof member === "string"),
    "the new content card stands below the group card");
  arrange();
  await run("core.card.menu", { card: "card-4", menu: "split-y" });
  await pick(PLAIN);
  assert.equal(plane.currentTree().node("card-4").members.length, 2, "a split of the group card puts the new card beside it");
  assert.equal(plane.currentTree().levelMembers(null).length, 3);
});

const status = async (name) => (await registry.handle({ id: 1, method: "status.get", params: { name } })).result;

test("core.grid reports the drawn rectangle of each card and group card, and the fullscreen layout of a group card", { timeout: 5000 }, async () => {
  arrange();
  const tree = plane.currentTree();
  const reported = async () => {
    const { cards, groups, fullscreen } = await status("core.grid");
    return new Map([...cards, ...groups].map(({ id, x, y, w, h }) => [id, { x, y, w, h, fullscreen: id === fullscreen }]));
  };
  let cards = await reported();
  for (const id of ["card-1", "card-2", "card-3", "card-4"]) near(cards.get(id), tree.rect(id), `the reported rectangle of ${id}`);
  await run("core.card.fullscreen", { card: "card-4" });
  const grid = plane.currentGrid();
  const shown = tree.fullscreen("card-4", { x: 0, y: 0, w: grid.width, h: grid.height });
  cards = await reported();
  for (const id of ["card-1", "card-2", "card-4"]) near(cards.get(id), shown.get(id), `the reported fullscreen rectangle of ${id}`);
  near(cards.get("card-3"), { x: 0, y: 0, w: 0, h: 0 }, "the reported rectangle of card-3 outside the fullscreen group card");
  assert.equal(cards.get("card-4").fullscreen, true);
  await run("core.card.fullscreen", { card: "card-4" });
});

test("the layout of the window snapshot gives each card and group card the frame that the plane draws", { timeout: 5000 }, async () => {
  arrange();
  await run("core.card.fullscreen", { card: "card-4" });
  const grid = plane.currentGrid();
  const shown = plane.currentTree().fullscreen("card-4", { x: 0, y: 0, w: grid.width, h: grid.height });
  const { root, groups } = plane.layoutDescription();
  const frame = ({ x, y, width, height }) => ({ x, y, w: width, h: height });
  // A group card is a node of the tree that holds the tree of its members (docs/spec/groups.md#status-and-queries).
  const leaves = (node) => ("children" in node ? node.children.flatMap(leaves) : node.group ? leaves(node.group.root) : [node]);
  const frames = new Map(leaves(root).map((leaf) => [leaf.card, frame(leaf.frame)]));
  for (const id of ["card-1", "card-2"]) near(frames.get(id), shown.get(id), `the snapshot frame of ${id}`);
  near(frames.get("card-3"), { x: 0, y: 0, w: 0, h: 0 }, "the snapshot frame of card-3 outside the fullscreen group card");
  near(frame(groups[0].frame), shown.get("card-4"), "the snapshot frame of card-4");
  await run("core.card.fullscreen", { card: "card-4" });
});

// JSDOM has no stylesheet, so a test of the header fit gives a head the padding and the gap of card-head-pad and card-head-gap and gives ≡
// and ⋯ the width of card-button, as app.css does.

test("the leader keeps its leader mark in a head too narrow for its tools, and its tool menu does not hold it", { timeout: 5000 }, async () => {
  arrange();
  // JSDOM has no layout engine: each head is narrower than its tool row, so its tools fold into the menu.
  for (const id of ["card-1", "card-2"]) {
    const chrome = cardElement(id).querySelector(".chrome");
    Object.defineProperty(chrome, "clientWidth", { value: 120, configurable: true });
    const acts = chrome.querySelector(".chrome__acts");
    acts.getBoundingClientRect = () => ({ x: 0, y: 0, width: 200, height: 24, top: 0, left: 0, right: 200, bottom: 24 });
  }
  await run("core.card.focus", { card: "card-2" });
  plane.settle();
  const chrome = (id) => cardElement(id).querySelector(".chrome");
  assert.equal(chrome("card-1").dataset.tools, "menu", "the head of card-1 is not folded");
  assert.equal(chrome("card-1").dataset.mark, "leader", "the head of the leader card-1 does not keep its leader mark");
  assert.equal(chrome("card-2").dataset.mark, undefined, "the head of card-2, which does not lead, keeps a leader mark");
  assert.equal(plane.cardActs("card-1").leader.hidden, false, "core.grid reports the leader mark of card-1 hidden");
  assert.equal(plane.cardActs("card-2").leader.hidden, true, "core.grid reports the leader button of card-2 shown in its folded head");
  await run("core.card.tools", { card: "card-1" });
  assert.equal(plane.pickerState().items.some((item) => item.key === "leader"), false, "the tool menu of the leader holds its mark");
  plane.closePicker("test end");
  // The leader item of a member that does not lead makes it the leader, as its button does.
  await run("core.card.tools", { card: "card-2" });
  await run("core.picker.pick", { index: plane.pickerState().items.findIndex((item) => item.key === "leader") });
  assert.equal(plane.currentTree().leaderOf(plane.currentTree().parentOf("card-2")), "card-2", "the leader item does not make card-2 the leader");
});

// A group header folds its buttons by the header fit of a card head, with its name in the place of the tabs: too narrow for its buttons,
// it keeps the fullscreen toggle, the leader mark on the leader and ⋯, whose tool menu holds the other buttons and runs each as its
// button does (docs/spec/groups.md#headers, docs/spec/cases/layout/head.json).
test("a group header too narrow for its buttons folds them into its tool menu, which runs them", { timeout: 5000 }, async () => {
  arrange();
  const head = groupElement("card-4").querySelector(".group__head");
  // JSDOM has no layout engine: the name grows over the room of the header, 1000 wide, unless the fit holds its growth to measure its
  // text, 40 wide.
  const name = head.querySelector(".group__name");
  Object.defineProperty(name, "scrollWidth", { value: 1000, configurable: true });
  name.getBoundingClientRect = () => ({ x: 0, y: 0, width: name.style.flex === "" ? 1000 : 40, height: 20 });
  Object.defineProperty(head, "clientWidth", { value: 400, configurable: true });
  head.querySelector(".chrome__acts").getBoundingClientRect = () => ({ x: 0, y: 0, width: 200, height: 24, top: 0, left: 0, right: 200, bottom: 24 });
  plane.settle();
  assert.equal(head.dataset.tools, "bar", "a group header with room for its name and its buttons shows its buttons in one row");
  assert.equal(name.style.flex, "", "the fit leaves the name free to grow");
  Object.defineProperty(head, "clientWidth", { value: 120, configurable: true });
  head.querySelector(".chrome__acts").getBoundingClientRect = () => ({ x: 0, y: 0, width: 200, height: 24, top: 0, left: 0, right: 200, bottom: 24 });
  plane.settle();
  assert.equal(head.dataset.tools, "menu", "the narrow header of card-4 is not folded");
  assert.equal(head.dataset.mark, "leader", "the header of the leader card-4 does not keep its leader mark");
  const more = head.querySelector(".chrome__more");
  assert.ok(more, "the group header has no tool menu button");
  assert.equal(more.dataset.expose, "core.card.tools");
  assert.equal(more.dataset.command, "core.card.tools");
  assert.deepEqual(JSON.parse(more.dataset.params), { card: "card-4" });
  await run("core.card.tools", { card: "card-4" });
  assert.deepEqual(plane.pickerState().items.map((item) => item.key), ["x", "y", "gx", "gy", "group-menu"],
    "the tool menu holds the folded buttons without the fullscreen toggle and the leader mark");
  await run("core.picker.pick", { index: 4 });
  assert.deepEqual(plane.pickerState().items.map((item) => item.key), ["close", "dissolve"], "the close item opens the close menu of the group");
  plane.closePicker("test end");
  await run("core.card.tools", { card: "card-4" });
  await run("core.picker.pick", { index: 3 });
  await pick(PLAIN);
  assert.equal(plane.currentTree().neighbour("card-4", "bottom")?.startsWith("card-"), true, "the group split item groups card-4 toward bottom");
});

// A head too narrow for its tools keeps the fullscreen toggle beside ⋯, and the tool menu does not hold it
// (docs/spec/example-model.md#card-tools).
test("a narrow head keeps the fullscreen toggle beside its tool menu, and the menu does not hold it", { timeout: 5000 }, async () => {
  arrange();
  const chrome = cardElement("card-3").querySelector(".chrome");
  Object.defineProperty(chrome, "clientWidth", { value: 120, configurable: true });
  chrome.querySelector(".chrome__acts").getBoundingClientRect = () => ({ x: 0, y: 0, width: 200, height: 24, top: 0, left: 0, right: 200, bottom: 24 });
  plane.settle();
  assert.equal(chrome.dataset.tools, "menu", "the head of card-3 is not folded");
  assert.equal(plane.cardActs("card-3").fullscreen.hidden, false, "the narrow head of card-3 hides its fullscreen toggle");
  await run("core.card.tools", { card: "card-3" });
  assert.equal(plane.pickerState().items.some((item) => item.key === "fullscreen"), false, "the tool menu of card-3 holds the fullscreen toggle");
  plane.closePicker("test end");
});

// A head at the minimum width of a card keeps a part of its active tab at least tab-grab-w wide and folds the fullscreen toggle into
// the tool menu before the tab, so only ⋯ stands after the tab (docs/spec/example-model.md#card-tabs).
test("a head at the minimum width of a card keeps a part of its tab and folds the fullscreen toggle into its tool menu", { timeout: 5000 }, async () => {
  arrange();
  const chrome = cardElement("card-3").querySelector(".chrome");
  // The layout draws a card at least the derived minimum (docs/spec/groups.md#minimum-size), so the layout minimum is checked first. JSDOM
  // has no layout engine: the head of the narrowest card is the minimum less both borders at the widest theme border, and its tab is 120 wide.
  const minimum = minimumCardWidth(CHROME, THEME_BORDER_WIDTHS);
  assert.equal(plane.currentGrid().minWidth, minimum, "the layout draws a card at least the width that keeps the grab width of the active tab");
  assert.equal(plane.currentGrid().minHeight, 96, "the layout draws a card at least the height of the declared default");
  Object.defineProperty(chrome, "clientWidth", { value: minimum - 2 * Math.max(...THEME_BORDER_WIDTHS), configurable: true });
  const rect = (width) => () => ({ x: 0, y: 0, width, height: 24, top: 0, left: 0, right: width, bottom: 24 });
  chrome.querySelector(".chrome__acts").getBoundingClientRect = rect(200);
  for (const tab of chrome.querySelectorAll(".tab")) tab.getBoundingClientRect = rect(120);
  for (const act of chrome.querySelectorAll(".chrome__act")) act.getBoundingClientRect = rect(20);
  plane.settle();
  assert.equal(chrome.dataset.fit, "one", "the head of card-3 at the minimum width shows no tab");
  assert.equal(chrome.dataset.tools, "all", "the head of card-3 at the minimum width keeps tools beside its tool menu");
  assert.equal(plane.cardActs("card-3").fullscreen.hidden, true, "the head of card-3 at the minimum width shows its fullscreen toggle");
  await run("core.card.tools", { card: "card-3" });
  assert.equal(plane.pickerState().items.some((item) => item.key === "fullscreen"), true, "the tool menu of card-3 does not hold the fullscreen toggle");
  plane.closePicker("test end");
});

// The head buttons of a content card ask the group tree, which checks the drawn minimum below the headers (docs/spec/groups.md#minimum-size).
test("the split and close buttons of a content card are enabled exactly when the group tree accepts their operation", { timeout: 5000 }, () => {
  let refused = 0;
  for (const share of [0.5, 0.3, 0.2, 0.15, 0.12, 0.1]) {
    plane.closePicker("fixture reset");
    if (plane.currentGrid()) for (const card of plane.currentGrid().cards) for (const tab of plane.tabsOf(card)) reports.forgetTab(tab.id);
    // card-3 is the first card of the two group cards card-5 and card-6, so both headers stand above its first line.
    plane.adopt({ focusedId: "card-3", named: 0, windowSidebars: {}, sidebars: {}, lastCard: 6, leader: "card-6",
      state: { root: row([
        [share, box("card-6", "그룹 2", "card-5", [
          [0.5, box("card-5", "그룹 1", "card-3", [[0.5, content("card-3", [view("tab-aaaaa3", PLAIN)])], [0.5, content("card-1", [view("tab-aaaaa1", PLAIN)])]])],
          [0.5, content("card-2", [view("tab-aaaaa2", PLAIN)])],
        ])],
        [1 - share, content("card-4", [view("tab-aaaaa4", PLAIN)])],
      ]) } }, "spc-aaaaaa");
    plane.settle();
    const tree = plane.currentTree();
    for (const id of ["card-1", "card-2", "card-3", "card-4"]) {
      const acts = plane.cardActs(id);
      for (const [menu, side] of [["split-x", "right"], ["split-y", "bottom"]]) {
        const accepted = tree.canSplit(id, side);
        if (!accepted) refused++;
        assert.equal(acts[menu].enabled, accepted, `${menu} of ${id} at the share ${share}`);
      }
      assert.equal(acts.close.enabled, tree.canClose(id), `close of ${id} at the share ${share}`);
    }
  }
  assert.ok(refused > 0, "no arrangement reaches a split that the group tree refuses");
});

// core.grid lists a tool only where the head shows it, as the mygo workbench does: a level of one member shows no leader button.
test("the acts of a card leave out the leader button of a level of one member", { timeout: 5000 }, () => {
  plane.closePicker("fixture reset");
  if (plane.currentGrid()) for (const card of plane.currentGrid().cards) for (const tab of plane.tabsOf(card)) reports.forgetTab(tab.id);
  plane.adopt({ focusedId: "card-1", named: 0, windowSidebars: {}, sidebars: {}, lastCard: 1, leader: "card-1",
    state: { root: content("card-1", [view("tab-aaaaa1", PLAIN)]) } }, "spc-aaaaaa");
  plane.settle();
  const acts = plane.cardActs("card-1");
  assert.equal("leader" in acts, false, `the acts are ${JSON.stringify(acts)}`);
  arrange();
  assert.equal("leader" in plane.cardActs("card-3"), true, "a level of two members shows the leader button");
});

// The fold of a group header counts the padding of the header, card-head-pad and the theme border width on each side, from the declared
// metrics (docs/spec/groups.md#headers). At 266 points the header holds its name, the buttons and that padding, so it folds its tabs away
// and keeps the buttons in one row only with the declared padding; the test runtime reports the padding of computed style as 0.
test("a group header 266 points wide counts the declared padding of its header in the fold", { timeout: 5000 }, () => {
  arrange();
  const head = groupElement("card-4").querySelector(".group__head");
  const name = head.querySelector(".group__name");
  name.getBoundingClientRect = () => ({ x: 0, y: 0, width: 40, height: 20 });
  Object.defineProperty(head, "clientWidth", { value: 266, configurable: true });
  head.querySelector(".chrome__acts").getBoundingClientRect = () => ({ x: 0, y: 0, width: 200, height: 24, top: 0, left: 0, right: 200, bottom: 24 });
  plane.settle();
  assert.equal(head.dataset.fit, "one", "the group header 266 points wide keeps its name where the declared padding leaves no room for it");
  assert.equal(head.dataset.tools, "menu", "the group header 266 points wide keeps its buttons in one row");
});

// The commands of the card head run as the workbench of the mygo host and the gpuikit workbench run them
// (docs/spec/example-model.md#card-tools, docs/spec/host-contract.md#workbench-cases). The plane of each of these tests holds a column of
// card-1, with two tabs, over card-3 beside card-2, so card-1 and card-3 stand under two cuts and card-2 under one.
function arrangeColumn(share = 0.5) {
  plane.closePicker("fixture reset");
  if (plane.currentGrid()) for (const card of plane.currentGrid().cards) for (const t of plane.tabsOf(card)) reports.forgetTab(t.id);
  plane.adopt({ focusedId: "card-1", named: 0, windowSidebars: {}, sidebars: {}, lastCard: 3, leader: "card-1",
    state: { root: row([
      [share, { cut: "y", kids: [
        { share: 0.5, node: content("card-1", [view("tab-ccccc1", PLAIN), view("tab-ccccc2", PLAIN)]) },
        { share: 0.5, node: content("card-3", [view("tab-ccccc3", PLAIN)]) },
      ] }],
      [1 - share, content("card-2", [view("tab-ccccc4", PLAIN)])],
    ]) } }, "spc-aaaaaa");
  plane.settle();
}
const refused = (promise, text) => assert.rejects(promise, (error) => error.message === text, `does not fail with ${text}`);
const held = (id, shown) => `card ${id}: the layout does not change while card ${shown} is fullscreen; restore the arrangement first`;
const keysOf = () => plane.pickerState().items.map((item) => item.key);
const pickKey = (key) => {
  const index = keysOf().indexOf(key);
  assert.ok(index >= 0, `the open menu lists ${key}`);
  return run("core.picker.pick", { index });
};
const stored = () => JSON.stringify(plane.currentGrid().toJSON());
// The plane draws a change of the presentation in a later task, after which core.grid reports the heads that it drew.
const drawn = () => new Promise((resolve) => setTimeout(resolve, 50));

// contract: card.menu.asks-the-plugin-of-the-new-card
test("the menu of a tool asks the plugin of the new tab, closes on the same command and refuses a disabled tool", { timeout: 5000 }, async () => {
  arrangeColumn();
  const before = stored();
  await run("core.card.menu", { card: "card-2", menu: "add" });
  assert.deepEqual([plane.pickerState().open, plane.pickerState().title], [true, "새 탭에 무엇을 띄울까"]);
  assert.deepEqual(keysOf(), [SESSION, EDITOR, PLAIN], "one item for each loaded plugin with a surface");
  assert.equal(stored(), before, "the menu changes no layout");
  await run("core.card.menu", { card: "card-2", menu: "add" });
  assert.equal(plane.pickerState().open, false, "the same command closes the menu");
  for (const menu of ["split-x", "split-y", "group-x", "group-y"]) {
    await run("core.card.menu", { card: "card-2", menu });
    assert.equal(plane.pickerState().title, "새 위치에 무엇을 띄울까", menu);
    assert.deepEqual(keysOf(), [SESSION, EDITOR, PLAIN], menu);
  }
  await run("core.picker.close", {});
  arrangeColumn(0.92);
  assert.equal(plane.cardActs("card-2")["split-x"].enabled, false, "the narrow card-2 cannot split across");
  await refused(run("core.card.menu", { card: "card-2", menu: "split-x" }), "card card-2 cannot split-x");
  assert.equal(plane.pickerState().open, false);
  await run("core.card.fullscreen", { card: "card-2" });
  await refused(run("core.card.menu", { card: "card-2", menu: "add" }), held("card-2", "card-2"));
  assert.equal(plane.pickerState().open, false);
  await run("core.card.fullscreen", { card: "card-2" });
});

// contract: card.tools.lists-the-folded-tools
test("the tool menu lists the enabled tools that the head folds, closes on the same command and runs its items", { timeout: 5000 }, async () => {
  arrangeColumn();
  // A head in the stage bar shows its tools and no ⋯, so the command of ⋯ is refused (docs/spec/example-model.md#card-tools).
  const wide = cardElement("card-2").querySelector(".chrome");
  Object.defineProperty(wide, "clientWidth", { value: 2000, configurable: true });
  wide.querySelector(".chrome__acts").getBoundingClientRect = () => ({ x: 0, y: 0, width: 200, height: 24, top: 0, left: 0, right: 200, bottom: 24 });
  plane.settle();
  assert.equal(wide.dataset.tools, "bar", "the head of card-2 shows its tools");
  await refused(run("core.card.tools", { card: "card-2" }), "card card-2 has no tool menu button");
  assert.equal(plane.pickerState().open, false, "the refused command opened a menu");
  const chrome = cardElement("card-2").querySelector(".chrome");
  Object.defineProperty(chrome, "clientWidth", { value: 120, configurable: true });
  chrome.querySelector(".chrome__acts").getBoundingClientRect = () => ({ x: 0, y: 0, width: 200, height: 24, top: 0, left: 0, right: 200, bottom: 24 });
  plane.settle();
  const acts = plane.cardActs("card-2");
  assert.equal(chrome.dataset.tools, "menu", "the head of card-2 folds its tools");
  const folded = [["add", "add"], ["split-x", "x"], ["split-y", "y"], ["group-x", "gx"], ["group-y", "gy"], ["leader", "leader"],
    ["fullscreen", "fullscreen"], ["close", "close"]].filter(([name]) => acts[name]?.enabled && acts[name]?.hidden);
  assert.ok(folded.some(([, key]) => key === "add"), "the head folds the add tool");
  await run("core.card.tools", { card: "card-2" });
  assert.equal(plane.pickerState().title, "카드 도구");
  assert.deepEqual(keysOf(), folded.map(([, key]) => key), "the enabled tools that the head does not show, in its order");
  assert.deepEqual(plane.pickerState().items.map((item) => item.name), folded.map(([name]) => acts[name].title));
  assert.equal(keysOf().includes("fullscreen"), false, "the head keeps the fullscreen toggle beside ⋯");
  await run("core.card.tools", { card: "card-2" });
  assert.equal(plane.pickerState().open, false, "the same command closes the menu");
  await run("core.card.tools", { card: "card-2" });
  await pickKey("add");
  assert.deepEqual([plane.pickerState().open, plane.pickerState().title], [true, "새 탭에 무엇을 띄울까"], "the add item opens the add menu");
  plane.closePicker("test end");
});

// contract: card.tab-list.selects-a-tab
test("the tab list lists the tabs of the card, closes on the same command and its pick selects a tab", { timeout: 5000 }, async () => {
  arrangeColumn();
  await run("core.card.tab-list", { card: "card-1" });
  assert.equal(plane.pickerState().title, "탭 2개");
  assert.deepEqual(plane.pickerState().items.map(({ key, active }) => [key, active]), [["tab-ccccc1", true], ["tab-ccccc2", false]]);
  await run("core.card.tab-list", { card: "card-1" });
  assert.equal(plane.pickerState().open, false, "the same command closes the list");
  await run("core.card.tab-list", { card: "card-1" });
  await pickKey("tab-ccccc2");
  assert.equal(plane.pickerState().open, false, "the pick closes the list");
  assert.equal(plane.currentGrid().card("card-1").data.activeId, "tab-ccccc2", "the picked tab is the active tab of card-1");
});

// contract: card.fullscreen.toggles-the-presentation
test("fullscreen presents the card across the plane, holds the layout tools, and the same command restores it", { timeout: 5000 }, async () => {
  arrangeColumn();
  await drawn();
  const before = stored();
  await run("core.card.fullscreen", { card: "card-1" });
  await drawn();
  const grid = await status("core.grid");
  assert.equal(grid.fullscreen, "card-1");
  const card = (id) => grid.cards.find((entry) => entry.id === id);
  assert.equal(card("card-1").fullscreen, true);
  assert.deepEqual([card("card-2").fullscreen, card("card-2").acts, card("card-2").pane], [false, null, null],
    "the hidden card-2 reports no acts and no pane");
  const names = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).cardTools;
  const acts = plane.cardActs("card-1");
  assert.deepEqual([acts.fullscreen.title, acts.close.enabled, acts.close.title],
    [names.restore, false, names["layout-held"]], "the toggle restores and the close holds the layout");
  assert.ok(cardElement("card-1").querySelector(".chrome__apps:not([hidden])"), "the head of card-1 shows the space apps button");
  assert.equal(stored(), before, "fullscreen changes no stored layout");
  await run("core.card.fullscreen", { card: "card-1" });
  await drawn();
  assert.equal((await status("core.grid")).fullscreen, null, "the same command restores the arrangement");
  assert.equal(stored(), before);
});

// contract: card.close.closes-or-refuses
test("close removes the card, clears the focus that it held and refuses the last card and a fullscreen layout", { timeout: 5000 }, async () => {
  arrangeColumn();
  await drawn();
  await run("core.card.fullscreen", { card: "card-1" });
  await drawn();
  assert.equal(plane.fullscreenCard(), "card-1");
  const before = stored();
  await refused(run("core.card.close", { card: "card-2" }), held("card-2", "card-1"));
  assert.equal(stored(), before);
  await run("core.card.fullscreen", { card: "card-1" });
  await drawn();
  assert.deepEqual(await run("core.card.close", { card: "card-1" }), { closed: true });
  assert.equal(plane.currentGrid().card("card-1"), undefined, "card-1 leaves the plane");
  await drawn();
  assert.equal((await status("core.grid")).cards.some((card) => card.focused), false, "the closed card-1 held the focus");
  assert.deepEqual(await run("core.card.close", { card: "card-3" }), { closed: true });
  const after = stored();
  await refused(run("core.card.close", { card: "card-2" }), "card card-2 cannot close");
  assert.equal(stored(), after);
});

// contract: group.leader.makes-the-card-lead
test("the leader command makes the card lead its level and answers the same again without a change", { timeout: 5000 }, async () => {
  arrange();
  assert.deepEqual(await run("core.group.leader", { card: "card-2" }), { card: "card-2", group: "card-4" });
  const after = stored();
  assert.deepEqual(await run("core.group.leader", { card: "card-2" }), { card: "card-2", group: "card-4" });
  assert.equal(stored(), after, "a second application changes nothing");
  assert.equal(plane.currentTree().leaderOf(plane.currentTree().parentOf("card-2")), "card-2");
  assert.deepEqual(await run("core.group.leader", { card: "card-3" }), { card: "card-3", group: null });
  await refused(run("core.group.leader", { card: "card-99" }), "card card-99 is not in the layout of window main");
  await refused(run("core.group.leader", { card: "card-8" }), "card card-8 is in space spc-bbbbbb, which is not active");
});

// contract: space.apps.lists-the-tabs-by-card
test("the space apps list the tabs of the space by card in the order of the slicing tree and their pick moves fullscreen", { timeout: 5000 }, async () => {
  arrangeColumn();
  await refused(run("core.space.apps", { card: "card-1" }), "card card-1 is not fullscreen");
  await run("core.card.fullscreen", { card: "card-1" });
  await run("core.space.apps", { card: "card-1" });
  const state = plane.pickerState();
  assert.equal(state.title, "스페이스 앱 4개");
  assert.deepEqual(state.groups, [{ id: "card-1", name: "카드 1", depth: 1 }, { id: "card-3", name: "카드 2", depth: 1 },
    { id: "card-2", name: "카드 3", depth: 0 }]);
  assert.deepEqual(state.items.map(({ key, group, active }) => [key, group, active]), [["card-1/tab-ccccc1", "card-1", true],
    ["card-1/tab-ccccc2", "card-1", false], ["card-3/tab-ccccc3", "card-3", false], ["card-2/tab-ccccc4", "card-2", false]]);
  await run("core.space.apps", { card: "card-1" });
  assert.equal(plane.pickerState().open, false, "the same command closes the list");
  await run("core.space.apps", { card: "card-1" });
  await pickKey("card-3/tab-ccccc3");
  assert.equal(plane.fullscreenCard(), "card-3", "the pick moves fullscreen to card-3");
  await run("core.space.apps", { card: "card-3" });
  await pickKey("card-1/tab-ccccc2");
  assert.equal(plane.fullscreenCard(), "card-1");
  assert.equal(plane.currentGrid().card("card-1").data.activeId, "tab-ccccc2", "the pick shows the picked tab");
  await run("core.card.fullscreen", { card: "card-1" });
  // The cut beside the window sidebar top divides no listed card, so it adds no depth (docs/spec/example-model.md#card-fullscreen).
  const cards = plane.currentGrid().toJSON().root;
  assert.deepEqual(plane.slicedCards({ cut: "y", kids: [{ share: 0.2, node: { card: "top" } }, { share: 0.8, node: cards }] }),
    [{ card: "card-1", depth: 1 }, { card: "card-3", depth: 1 }, { card: "card-2", depth: 0 }], "the cut beside the window sidebar added a depth");
});

// The id, the plugin and the title of each tab of the card id.
const tabRows = (id) => plane.tabsOf(plane.currentGrid().card(id)).map((t) => [t.id, t.plugin, t.title]);
// The group card that holds the card id, or null in the root level.
const parentCard = (id) => plane.currentTree().parentOf(id)?.card ?? null;

// contract: card.add-tab.adds-a-tab
test("add-tab adds a named tab to the card, or a card with the tab to the group card", { timeout: 5000 }, async () => {
  arrange();
  const { tab } = await run("core.card.add-tab", { card: "card-3", plugin: PLAIN });
  assert.deepEqual(tabRows("card-3"), [["tab-aaaaa3", PLAIN, "tab-aaaaa3"], [tab, PLAIN, "탭 1"]],
    "the tab is the last tab of card-3, named with the next number");
  assert.equal(plane.currentGrid().card("card-3").data.activeId, tab, "the tab is the active tab");
  assert.equal(plane.capture().focusedId, "card-3", "the card of the tab takes the focus");
  const again = await run("core.card.add-tab", { card: "card-3", plugin: PLAIN });
  assert.deepEqual(tabRows("card-3")[2], [again.tab, PLAIN, "탭 2"], "a second application adds another tab");
  const grouped = await run("core.card.add-tab", { card: "card-4", plugin: PLAIN });
  assert.deepEqual(tabRows("card-5"), [[grouped.tab, PLAIN, "탭 3"]], "the group card takes a new card with the tab");
  assert.equal(parentCard("card-5"), "card-4", "the new card card-5 stands inside the group card card-4");
  assert.equal(plane.capture().focusedId, "card-5");
  const before = stored();
  await refused(run("core.card.add-tab", { card: "card-3", plugin: "fixture-gone" }), "unknown plugin fixture-gone");
  await refused(run("core.card.add-tab", { card: "card-3", plugin: PLAIN, params: { path: "a" } }), `plugin ${PLAIN} declares no tab params`);
  await run("core.card.fullscreen", { card: "card-1" });
  await refused(run("core.card.add-tab", { card: "card-3", plugin: PLAIN }), held("card-3", "card-1"));
  await run("core.card.fullscreen", { card: "card-1" });
  assert.equal(stored(), before, "a refused add changes no layout");
});

// contract: card.split.puts-a-new-card-beside-the-card
test("split puts a new card with a tab beside the card, or beside the group card in its level", { timeout: 5000 }, async () => {
  arrange();
  const made = await run("core.card.split", { card: "card-3", side: "bottom", plugin: PLAIN });
  assert.equal(made.card, "card-5", "the new card takes the next card number");
  assert.deepEqual(tabRows("card-5"), [[made.tab, PLAIN, "탭 1"]]);
  assert.deepEqual(plane.currentGrid().toJSON().root.kids[1].node.kids.map((kid) => kid.node.card), ["card-3", "card-5"],
    "card-5 stands below card-3");
  assert.equal(plane.capture().focusedId, "card-5", "the new card takes the focus");
  assert.equal((await run("core.card.split", { card: "card-3", side: "bottom", plugin: PLAIN })).card, "card-6",
    "a second application splits again");
  const beside = await run("core.card.split", { card: "card-4", side: "bottom", plugin: PLAIN });
  assert.equal(beside.card, "card-7");
  assert.equal(parentCard("card-7"), null, "the new card stands below the group card in the level that holds it");
  const before = stored();
  await refused(run("core.card.split", { card: "card-3", side: "right", plugin: "fixture-gone" }), "unknown plugin fixture-gone");
  await run("core.card.fullscreen", { card: "card-1" });
  await refused(run("core.card.split", { card: "card-3", side: "right", plugin: PLAIN }), held("card-3", "card-1"));
  await run("core.card.fullscreen", { card: "card-1" });
  assert.equal(stored(), before, "a refused split changes no layout");
});

// contract: group.create.groups-the-card-with-a-new-card
test("group create groups the card once, and again for a new request", { timeout: 5000 }, async () => {
  arrangeColumn();
  const params = { card: "card-1", side: "bottom", plugin: PLAIN };
  const made = await run("core.group.create", params);
  assert.deepEqual(made, { group: "card-4", card: "card-5", tab: made.tab },
    "the group card takes the next card number and the new card the one after it");
  const tree = plane.currentTree();
  assert.deepEqual([tree.node("card-4").name, tree.leaderOf(tree.parentOf("card-1"))], ["그룹 1", "card-1"],
    "the group card is named with the smallest free number and card-1 leads it");
  assert.deepEqual([parentCard("card-1"), parentCard("card-5")], ["card-4", "card-4"]);
  assert.deepEqual(tabRows("card-5"), [[made.tab, PLAIN, "탭 1"]]);
  assert.deepEqual([plane.capture().leader, plane.capture().focusedId], ["card-4", "card-5"],
    "the group card takes the leader mark of card-1, and the new card the focus");
  const after = stored();
  assert.deepEqual(await run("core.group.create", params), made, "a second application answers the same");
  assert.equal(stored(), after, "and changes nothing");
  const request = { ...params, side: "right", request: "r1" };
  const first = await run("core.group.create", request);
  assert.deepEqual([first.group, first.card], ["card-6", "card-7"], "a new request groups the card again");
  const regrouped = stored();
  assert.deepEqual(await run("core.group.create", request), first, "a request that the space answered answers its first answer");
  assert.equal(stored(), regrouped, "and changes nothing");
  await refused(run("core.group.create", { card: "card-2", side: "bottom", plugin: PLAIN, request: "" }),
    "core.group.create: request must be a string of 1 to 128 characters");
  await refused(run("core.group.create", { card: "card-2", side: "bottom", plugin: "fixture-gone" }), "unknown plugin fixture-gone");
  await refused(run("core.group.create", { card: "card-99", side: "bottom", plugin: PLAIN }), "card card-99 is not in the layout of window main");
  await refused(run("core.group.create", { card: "card-8", side: "bottom", plugin: PLAIN }),
    "card card-8 is in space spc-bbbbbb, which is not active");
  await run("core.card.fullscreen", { card: "card-2" });
  await refused(run("core.group.create", { card: "card-2", side: "bottom", plugin: PLAIN }), held("card-2", "card-2"));
  await run("core.card.fullscreen", { card: "card-2" });
  assert.equal(stored(), regrouped, "a refused group changes no layout");
});

// contract: tab.close.new-tabs-take-other-ids
test("a new tab takes no identifier of a tab that the window closed", { timeout: 5000 }, async () => {
  plane.closePicker("fixture reset");
  if (plane.currentGrid()) for (const card of plane.currentGrid().cards) for (const held of plane.tabsOf(card)) reports.forgetTab(held.id);
  plane.adopt({ focusedId: "card-1", named: 0, windowSidebars: {}, sidebars: {}, lastCard: 2, leader: "card-1",
    state: { root: row([[0.5, content("card-1", [view("tab-ffffff", PLAIN), view("tab-cccccc", PLAIN)])],
      [0.5, content("card-2", [view("tab-dddddd", PLAIN)])]]) } }, "spc-aaaaaa");
  plane.settle();
  assert.deepEqual(await run("core.tab.close", { tab: "tab-cccccc" }), { closed: true });
  assert.deepEqual(await run("core.card.close", { card: "card-2" }), { closed: true });
  // The source draws the bytes of tab-cccccc, then of tab-dddddd, then of tab-eeeeee for the tab of a new space.
  let draws = 2;
  const made = plane.fresh((bytes) => bytes.fill(draws++));
  assert.deepEqual(made.state.root.data.tabs.map(({ id }) => id), ["tab-eeeeee"], "the new tab took the identifier of a closed tab");
  assert.equal(draws, 5, "the source was not drawn once for each closed tab and once for the new tab");
});

// contract: card.commands.refuse-a-plugin-without-a-surface
test("add-tab, split and group create refuse a loaded plugin without a surface as an unknown plugin", { timeout: 5000 }, async () => {
  arrange();
  const before = stored();
  for (const [command, params] of [
    ["core.card.add-tab", { card: "card-3", plugin: SERVICE }],
    ["core.card.split", { card: "card-3", side: "right", plugin: SERVICE }],
    ["core.group.create", { card: "card-3", side: "bottom", plugin: SERVICE }],
  ]) {
    await refused(run(command, params), `unknown plugin ${SERVICE}`);
  }
  assert.equal(stored(), before, "a refused command changes no layout");
});

test("an error toast that opens and closes redraws the plane under an open menu, which only a change of the layout closes", { timeout: 5000 }, async () => {
  arrangeColumn();
  const before = stored();
  await run("core.card.menu", { card: "card-2", menu: "add" });
  const id = reports.reportPageNotice({ kind: "error", title: "menu toast", text: "the menu stays open" }, PLAIN);
  assert.equal(plane.pickerState().open, true, "the toast that opened closed the menu");
  await run("core.notices.close", { id });
  assert.equal(plane.pickerState().open, true, "the toast that closed closed the menu");
  assert.equal(stored(), before, "a toast changes no layout");
  plane.settle();
  assert.equal(plane.pickerState().open, false, "a change of the layout closes the menu");
});

// contract: picker.items.draw-their-icons
test("each item of the menus of the card head draws the icon of its plugin, of the plugin of its tab or of its tool", { timeout: 5000 }, async () => {
  arrangeColumn();
  const icons = () => plane.pickerState().items.map(({ key, icon }) => [key, icon]);
  await run("core.card.menu", { card: "card-2", menu: "add" });
  assert.deepEqual(icons(), [[SESSION, true], [EDITOR, true], [PLAIN, true]], "the add menu draws the icon of each plugin");
  await run("core.card.tab-list", { card: "card-1" });
  assert.deepEqual(icons(), [["tab-ccccc1", true], ["tab-ccccc2", true]], "the tab list draws the icon of the plugin of each tab");
  const chrome = cardElement("card-2").querySelector(".chrome");
  Object.defineProperty(chrome, "clientWidth", { value: 120, configurable: true });
  chrome.querySelector(".chrome__acts").getBoundingClientRect = () => ({ x: 0, y: 0, width: 200, height: 24, top: 0, left: 0, right: 200, bottom: 24 });
  plane.settle();
  await run("core.card.tools", { card: "card-2" });
  assert.ok(icons().length > 0 && icons().every(([, icon]) => icon), `the tool menu draws the icon of each tool: ${JSON.stringify(icons())}`);
  plane.closePicker("test step");
  await run("core.card.fullscreen", { card: "card-1" });
  await run("core.space.apps", { card: "card-1" });
  assert.ok(icons().length === 4 && icons().every(([, icon]) => icon), "the space apps draw the icon of the plugin of each tab");
  plane.closePicker("test end");
  await run("core.card.fullscreen", { card: "card-1" });
});

// contract: picker.escape-closes-the-layer
test("each key that the shortcut table binds to core.picker.close closes the open menu of the card head and changes no layout",
  { timeout: 5000 }, async () => {
  const keys = JSON.parse(readFileSync(new URL("../shortcuts.json", import.meta.url), "utf8")).shortcuts
    .filter((row) => row.owner === "workbench" && row.command === "core.picker.close").map((row) => row.key);
  assert.notEqual(keys.length, 0, "the shortcut table binds no key to core.picker.close");
  for (const key of keys) {
    arrangeColumn();
    const before = stored();
    await run("core.card.tab-list", { card: "card-1" });
    assert.equal(plane.pickerState().open, true);
    // A key of the table is its modifiers and its key joined by +, such as shift+Tab.
    const parts = key.split("+");
    const modifiers = parts.slice(0, -1);
    document.dispatchEvent(new dom.window.KeyboardEvent("keydown", {
      key: parts.at(-1),
      shiftKey: modifiers.includes("shift"),
      altKey: modifiers.includes("opt"),
      metaKey: modifiers.includes("cmd"),
      ctrlKey: modifiers.includes("ctrl"),
      bubbles: true,
    }));
    await drawn();
    assert.equal(plane.pickerState().open, false, `${key} closes the menu`);
    assert.equal(stored(), before, `${key} changes no layout`);
  }
});

// contract: picker.arrows-move-between-the-items
test("ArrowDown and ArrowUp move the focus between the items of the open menu and wrap at the ends", { timeout: 5000 }, async () => {
  arrangeColumn();
  const before = stored();
  await run("core.card.tab-list", { card: "card-1" });
  const { items, focused } = plane.pickerState();
  const count = items.length;
  assert.ok(count >= 2, `the tab list holds at least two items: ${count}`);
  assert.equal(focused, items.findIndex((item) => item.active), "the shown tab holds the focus when the menu opens");
  const key = async (name) => {
    document.activeElement.dispatchEvent(new dom.window.KeyboardEvent("keydown", { key: name, bubbles: true }));
    await drawn();
    return plane.pickerState();
  };
  assert.equal((await key("ArrowDown")).focused, (focused + 1) % count, "ArrowDown focuses the next item");
  assert.equal((await key("ArrowUp")).focused, focused, "ArrowUp focuses the previous item");
  const last = await key("ArrowUp");
  assert.equal(last.focused, (focused - 1 + count) % count, "ArrowUp wraps from the first item to the last");
  assert.equal((await key("ArrowDown")).focused, focused, "ArrowDown wraps from the last item to the first");
  assert.equal(last.open, true, "the menu stays open");
  assert.equal(stored(), before, "the arrow keys change no layout");
  plane.closePicker("test end");
});

// contract: picker.enter-and-space-pick-the-focused-item
test("Enter and Space pick the focused item of the open menu", { timeout: 5000 }, async () => {
  for (const key of ["Enter", " "]) {
    arrangeColumn();
    await run("core.card.tab-list", { card: "card-1" });
    document.activeElement.dispatchEvent(new dom.window.KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    await drawn();
    const { items, focused } = plane.pickerState();
    const item = document.activeElement;
    assert.equal(item.tagName, "BUTTON", "the focused item is a button");
    assert.equal(item.disabled, false, "the focused item is enabled");
    // The HTML standard activates a focused button on Enter at keydown and on Space at keyup unless a listener cancels the event.
    // jsdom implements no activation of a button by a key, so the test checks that no listener cancels the key and activates the
    // button as the browser does.
    const down = new dom.window.KeyboardEvent("keydown", { key, bubbles: true, cancelable: true });
    const up = new dom.window.KeyboardEvent("keyup", { key, bubbles: true, cancelable: true });
    item.dispatchEvent(down);
    item.dispatchEvent(up);
    assert.equal(down.defaultPrevented || up.defaultPrevented, false, `a listener cancels ${JSON.stringify(key)} at the item`);
    item.click();
    await drawn();
    assert.equal(plane.pickerState().open, false, `${JSON.stringify(key)} closes the menu`);
    assert.equal(plane.currentGrid().card("card-1").data.activeId, items[focused].key, `${JSON.stringify(key)} picks the focused item`);
  }
});

// contract: grid.focused.reports-the-focused-card
test("core.grid reports the focused card, the first content card of a focused group card and no card after a focus of null", { timeout: 5000 }, async () => {
  arrange();
  const focusedCards = async () => (await status("core.grid")).cards.filter((card) => card.focused).map((card) => card.id);
  assert.deepEqual(await focusedCards(), ["card-1"], "the stored focus is on card-1");
  await run("core.card.focus", { card: "card-3" });
  assert.deepEqual(await focusedCards(), ["card-3"], "the focus moves to card-3");
  await run("core.card.focus", { card: "card-4" });
  assert.deepEqual(await focusedCards(), ["card-1"], "a focus of card-4 focuses its first content card");
  await run("core.card.focus", { card: null });
  assert.deepEqual(await focusedCards(), [], "no card is focused");
});

// contract: grid.minimum.holds-the-minimum-card-width
test("the grid keeps each card at least the minimum card width and refuses a split below it", { timeout: 5000 }, async () => {
  arrangeColumn();
  assert.deepEqual((await status("core.grid")).minimum, { width: 126, height: 96 }, "the minimum card width and the height minimum");
  // Each split toward right adds a card to the row of card-2, so the cards of the row narrow until a split is refused.
  let refusal = null;
  for (let step = 0; step < 20 && refusal === null; step++) {
    await run("core.card.split", { card: "card-2", side: "right", plugin: PLAIN }).catch((error) => { refusal = error.message; });
  }
  assert.match(refusal ?? "", /below its minimum 126x96$/, "the refusal names the minimum card width");
  const before = stored();
  await assert.rejects(run("core.card.split", { card: "card-2", side: "right", plugin: PLAIN }), "the split is refused again");
  assert.equal(stored(), before, "a refused split changes no layout");
});

// contract: card.focus.restores-the-arrangement
test("a focus of a card that the fullscreen card hides restores the arrangement, and a focus of the fullscreen card keeps it", { timeout: 5000 }, async () => {
  arrangeColumn();
  await run("core.card.fullscreen", { card: "card-1" });
  await run("core.card.focus", { card: "card-1" });
  assert.deepEqual([plane.fullscreenCard(), plane.focused()], ["card-1", "card-1"], "a focus of the fullscreen card keeps it");
  await run("core.card.focus", { card: null });
  assert.deepEqual([plane.fullscreenCard(), plane.focused()], ["card-1", null], "a focus of no card keeps the fullscreen card");
  await run("core.card.focus", { card: "card-2" });
  await drawn();
  assert.equal((await status("core.grid")).fullscreen, null, "a focus of the hidden card-2 restores the arrangement");
  assert.equal(plane.focused(), "card-2");
});

// contract: card.commands.refuse-an-unknown-card
test("each command of a card refuses a card that is not in the plane with no card and changes no layout", { timeout: 5000 }, async () => {
  arrangeColumn();
  const before = stored();
  for (const [name, params] of [
    ["core.card.focus", { card: "card-9" }],
    ["core.card.menu", { card: "card-9", menu: "add" }],
    ["core.card.tools", { card: "card-9" }],
    ["core.card.tab-list", { card: "card-9" }],
    ["core.space.apps", { card: "card-9" }],
    ["core.card.fullscreen", { card: "card-9" }],
    ["core.card.close", { card: "card-9" }],
    ["core.card.add-tab", { card: "card-9", plugin: PLAIN }],
    ["core.card.split", { card: "card-9", side: "right", plugin: PLAIN }],
  ]) {
    await refused(run(name, params), "no card card-9");
  }
  assert.equal(stored(), before, "a refused command changes no layout");
});
