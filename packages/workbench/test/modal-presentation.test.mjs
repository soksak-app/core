// The modals of the main page (docs/spec/plugins.md#presentations): core.layout.open with presentation modal opens the surface of a plugin
// that declares it as a dialog surface over the window, the modals wait in the order of their opens, core.modal.place turns a modal into a
// tab at its place with its params and its last tab state, core.modal.close ends it, and neighbour of core.layout.open joins the card toward
// the side. The page runs without a host, as in the browser runtime.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { Soksak } from "soksak";
import { pageMemorySaver } from "./support/memory-saver.mjs";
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
const WEB = "fixture-web";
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
  { id: WEB, package: "@fixture/web", version: "0.0.1", folder: "/installed/plugin", manifest: { categories: ["web"], ...manifest(WEB, {
    params: { type: "object", properties: { url: { type: "string" } }, required: ["url"] }, presentations: ["tab", "modal"],
    unload: { format: 1, maxBytes: 4096 } }) } },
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

// The project of the window has the shown space and a space that is not active, which holds the card other and the tab tab-ooooo1.
const view = (id, plugin, params) => ({ id, plugin, title: id, origin: { directory: null }, role: null, ...(params === undefined ? {} : { params }) });
const OTHER_SPACE = { id: "spc-bbbbbb", title: "SPACE2", layout: { focusedId: "other", named: 0, windowSidebars: {}, sidebars: {}, leader: "other", lastCard: 1, state: {
  root: { card: "other", data: { tabs: [view("tab-ooooo1", PLAIN)], activeId: "tab-ooooo1" } } } } };
begin({ common: {}, open: [], projects: [{ id: "prj-aaaaaa", root: "/work/project", spaces: [
  { id: "spc-aaaaaa", title: "SPACE1", layout: { focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: 1, state: {
    root: { card: "main", data: { tabs: [view("tab-aaaaa1", PLAIN)], activeId: "tab-aaaaa1" } } } } },
  OTHER_SPACE,
], activeSpaceId: "spc-aaaaaa", named: 2 }] });

/** The members of a stored layout without groups over state: the first card in reading order leads, and lastCard is the largest card number or 1. */
const emptyTree = (state) => {
  const cards = new Soksak(state).cards;
  return {
    leader: [...cards].sort((a, b) => (a.r0 - b.r0) || (a.c0 - b.c0))[0].id,
    lastCard: Math.max(1, ...cards.map(({ id }) => Number(/^card-(\d+)$/.exec(id)?.[1] ?? 0))),
  };
};

/** The tree root with each card node {card, tabs, active} given the card data of its tabs. */
const withData = (node) => {
  if (node.cut !== undefined) return { ...node, kids: node.kids.map((kid) => ({ ...kid, node: withData(kid.node) })) };
  const { tabs, active, ...card } = node;
  return { ...card, data: { tabs, activeId: active ?? tabs[0].id } };
};

/** Shows the layout of the tree root, whose card nodes are {card, tabs, active}, with the card focused in the shown space. */
function arrange(root, focused) {
  plane.closePicker("fixture reset");
  if (plane.currentGrid()) for (const card of plane.currentGrid().cards) for (const tab of plane.tabsOf(card)) reports.forgetTab(tab.id);
  const state = { root: withData(root) };
  plane.adopt({ focusedId: focused, named: 0, windowSidebars: {}, sidebars: {}, ...emptyTree(state), state }, "spc-aaaaaa");
}
const single = (tabs) => arrange({ card: "main", tabs }, "main");
const run = (name, params) => registry.run(name, params);
const layout = () => plane.layoutDescription();
/** Applies the operation twice and returns the result of the first after it checks that the second answers and leaves the same. */
async function twice(name, params) {
  const first = await run(name, params);
  const after = layout();
  const second = await run(name, params);
  assert.deepEqual(second, first, `the second ${name} answered another result`);
  assert.deepEqual(layout(), after, `the second ${name} changed the layout`);
  return first;
}
const cardNode = (root, id) => {
  if (root.card === id) return root;
  for (const child of root.children ?? []) {
    const found = cardNode(child, id);
    if (found) return found;
  }
  return null;
};
const cardIds = (root) => (root.card ? [root.card] : root.children.flatMap(cardIds));
const refuses = (promise, text) => assert.rejects(promise, (error) => error.message === text, `does not fail with ${text}`);

const dialogs = await import("../dialogs.js");
const modals = () => registry.handle({ id: null, method: "status.get", params: { name: "core.modals" } }).then((reply) => reply.result);
const modalId = (n) => `dialog/${WINDOW}/${WEB}/@modal-${n}`;
let opened = 0;
/** Opens a modal of the web fixture with the address, which answers the id of the next modal. */
const openModal = (url, place = { card: "main", side: "right", neighbour: true }) =>
  run("core.layout.open", { ...place, plugin: WEB, params: { url }, presentation: "modal" });
/** Ends every modal of the page, so each case starts without one. */
async function noModals() {
  // default: a page without modals has none to end.
  for (const entry of [...(dialogs.modalEntries?.() ?? [])]) await run("core.modal.close", { tab: entry.id });
}

test("core.layout.open with presentation modal opens the surface as a modal over the window and leaves the layout", { timeout: 5000 }, async () => {
  await noModals();
  single([view("tab-aaaaa1", PLAIN)]);
  const before = layout();
  const result = await openModal("https://example.com/a");
  opened += 1;
  assert.deepEqual(result, { card: null, tab: modalId(opened) });
  assert.deepEqual(layout(), before, "a modal changed the layout");
  assert.deepEqual(await modals(), [{ tab: modalId(opened), plugin: WEB, params: { url: "https://example.com/a" }, title: null,
    place: { card: "main", side: "right", neighbour: true }, opener: "core", shown: true }]);
  assert.deepEqual(dialogs.dialogState(), { surface: modalId(opened), plugin: WEB, name: "@modal", opener: "core" });
  assert.deepEqual(await openModal("https://example.com/a"), result, "an equal open answered another modal");
  assert.equal((await modals()).length, 1);
});

test("a modal of a plugin without the presentation, of a path, and neighbour without a side are refused", { timeout: 5000 }, async () => {
  await noModals();
  single([view("tab-aaaaa1", PLAIN)]);
  await refuses(run("core.layout.open", { card: "main", plugin: SESSION, params: { name: "x" }, presentation: "modal" }),
    `plugin ${SESSION} does not declare the presentation modal`);
  await refuses(run("core.layout.open", { card: "main", path: "a.html", presentation: "modal" }), "core.layout.open takes path only for a tab");
  await refuses(run("core.layout.open", { card: "main", plugin: SESSION, params: { name: "x" }, neighbour: true }), "neighbour needs a side");
  assert.deepEqual(await modals(), []);
});

test("modals wait in the order of their opens and the next is shown when the shown one ends", { timeout: 5000 }, async () => {
  await noModals();
  single([view("tab-aaaaa1", PLAIN)]);
  const first = (await openModal("https://example.com/1")).tab;
  const second = (await openModal("https://example.com/2")).tab;
  const third = (await openModal("https://example.com/3")).tab;
  opened += 3;
  assert.deepEqual((await modals()).map(({ tab, shown }) => ({ tab, shown })),
    [{ tab: first, shown: true }, { tab: second, shown: false }, { tab: third, shown: false }]);
  assert.deepEqual(await run("core.modal.close", { tab: second }), { closed: true });
  assert.deepEqual((await modals()).map(({ tab }) => tab), [first, third]);
  // The view of the shown modal closes it as a dialog view closes its dialog.
  dialogs.closeDialog(first, null);
  assert.deepEqual((await modals()).map(({ tab, shown }) => ({ tab, shown })), [{ tab: third, shown: true }]);
  assert.equal(dialogs.dialogState().surface, third);
  assert.deepEqual(await run("core.modal.close", { tab: third }), { closed: true });
  assert.deepEqual(await run("core.modal.close", { tab: third }), { closed: true }, "an ended modal did not answer closed again");
  await refuses(run("core.modal.close", { tab: "tab-aaaaa1" }), `tab tab-aaaaa1 is no modal of window ${WINDOW}`);
  assert.equal(dialogs.dialogState(), null);
});

test("core.modal.place turns the modal into a tab at its place, and a second place toward the side joins the card it made", { timeout: 5000 }, async () => {
  await noModals();
  single([view("tab-aaaaa1", PLAIN)]);
  const first = (await openModal("https://example.com/p1")).tab;
  opened += 1;
  const placed = await run("core.modal.place", { tab: first });
  const { root } = layout();
  assert.deepEqual(cardIds(root), ["main", placed.card], "the place did not split the card toward the right");
  assert.deepEqual(cardNode(root, placed.card).tabs.map(({ tab, plugin, params, active }) => ({ tab, plugin, params, active })),
    [{ tab: placed.tab, plugin: WEB, params: { url: "https://example.com/p1" }, active: true }]);
  assert.deepEqual(await modals(), []);
  await refuses(run("core.modal.place", { tab: first }), `tab ${first} is no modal of window ${WINDOW}`);
  const second = (await openModal("https://example.com/p2")).tab;
  opened += 1;
  const again = await run("core.modal.place", { tab: second });
  assert.equal(again.card, placed.card, "the second place split the card again");
  assert.deepEqual(cardIds(layout().root), ["main", placed.card]);
  assert.deepEqual(cardNode(layout().root, placed.card).tabs.map(({ tab }) => tab), [placed.tab, again.tab]);
});

test("core.modal.place with a card and no side adds the tab to that card, and with a side splits the card that has no neighbour", { timeout: 5000 }, async () => {
  await noModals();
  single([view("tab-aaaaa1", PLAIN)]);
  const first = (await openModal("https://example.com/c1")).tab;
  opened += 1;
  const same = await run("core.modal.place", { tab: first, card: "main" });
  assert.equal(same.card, "main");
  assert.deepEqual(layout().root.tabs.map(({ tab }) => tab), ["tab-aaaaa1", same.tab]);
  const second = (await openModal("https://example.com/c2")).tab;
  opened += 1;
  const below = await run("core.modal.place", { tab: second, card: "main", side: "bottom" });
  assert.deepEqual(cardIds(layout().root), ["main", below.card]);
  assert.equal(layout().root.direction, "column");
});

test("core.layout.open with neighbour joins the card toward the side and splits only when there is none", { timeout: 5000 }, async () => {
  await noModals();
  single([view("tab-aaaaa1", PLAIN)]);
  const first = await run("core.layout.open", { card: "main", side: "right", neighbour: true, plugin: SESSION, params: { name: "a" } });
  const second = await run("core.layout.open", { card: "main", side: "right", neighbour: true, plugin: SESSION, params: { name: "b" } });
  assert.equal(second.card, first.card, "the second open split the card again");
  assert.deepEqual(cardIds(layout().root), ["main", first.card]);
  assert.deepEqual(cardNode(layout().root, first.card).tabs.map(({ tab }) => tab), [first.tab, second.tab]);
  const plain = await run("core.layout.open", { card: "main", side: "right", plugin: SESSION, params: { name: "c" } });
  assert.notEqual(plain.card, first.card, "an open without neighbour joined the neighbour");
});

// core.url.open (docs/spec/cli.md#opening-an-address): the address opens in the web plugin of the window, at the target, for the caller.
const openUrl = (params, caller) => registry.handle({ id: 7, method: "command.run", params: { name: "core.url.open", params, caller } })
  .then((reply) => { if (reply.error) throw new Error(reply.error.message); return reply.result; });
const fromTab = (surface) => ({ kind: "surface", surface });

test("core.url.open of a tab opens a modal by default whose place is the right of the card of the caller", { timeout: 5000 }, async () => {
  await noModals();
  single([view("tab-aaaaa1", PLAIN)]);
  const result = await openUrl({ url: "https://sign.test/a" }, fromTab("tab-aaaaa1"));
  opened += 1;
  assert.deepEqual(result, { target: "modal", plugin: WEB, card: null, tab: modalId(opened) });
  const [entry] = await modals();
  assert.deepEqual({ place: entry.place, opener: entry.opener, params: entry.params },
    { place: { card: "main", side: "right", neighbour: true }, opener: "tab-aaaaa1", params: { url: "https://sign.test/a" } });
});

test("core.url.open with the targets tab, split and card opens tabs, and split joins the neighbour it made", { timeout: 5000 }, async () => {
  await noModals();
  single([view("tab-aaaaa1", PLAIN)]);
  const here = await openUrl({ url: "https://sign.test/t", target: "tab" }, fromTab("tab-aaaaa1"));
  assert.deepEqual({ target: here.target, card: here.card }, { target: "tab", card: "main" });
  const below = await openUrl({ url: "https://sign.test/b1", target: "split:bottom" }, fromTab("tab-aaaaa1"));
  const again = await openUrl({ url: "https://sign.test/b2", target: "split:bottom" }, fromTab("tab-aaaaa1"));
  assert.equal(again.card, below.card, "a second split toward the side split again");
  assert.deepEqual(cardIds(layout().root), ["main", below.card]);
  const there = await openUrl({ url: "https://sign.test/c", target: `card:${below.card},plugin=${WEB}` }, { kind: "core" });
  assert.equal(there.card, below.card);
  assert.deepEqual(cardNode(layout().root, below.card).tabs.map(({ params }) => params.url),
    ["https://sign.test/b1", "https://sign.test/b2", "https://sign.test/c"]);
});

test("core.url.open refuses an address, a target and a caller outside every surface, and opens nothing", { timeout: 5000 }, async () => {
  await noModals();
  single([view("tab-aaaaa1", PLAIN)]);
  await refuses(openUrl({ url: "file:///etc/passwd" }, fromTab("tab-aaaaa1")), "file:///etc/passwd is not an http or https address");
  await refuses(openUrl({ url: "https://sign.test/", target: "window" }, fromTab("tab-aaaaa1")),
    "target window: window is not modal, tab, card:<id> or split:<side>");
  await refuses(openUrl({ url: "https://sign.test/" }, { kind: "outside" }),
    "core.url.open opens an address for a surface or for core; the caller is outside every surface");
  await refuses(openUrl({ url: "https://sign.test/", target: "modal,plugin=other" }, fromTab("tab-aaaaa1")),
    "plugin other is not a web plugin of the window");
  assert.deepEqual(await modals(), []);
  assert.deepEqual(layout().root.tabs.map(({ tab }) => tab), ["tab-aaaaa1"]);
});

test("core.url.open needs one web plugin of the window or the one that plugin= names", { timeout: 5000 }, () => {
  single([view("tab-aaaaa1", PLAIN)]);
  assert.throws(() => plane.openUrlInLayout({ url: "https://sign.test/" }, { kind: "core" }, []), { message: "the window has no web plugin" });
  assert.throws(() => plane.openUrlInLayout({ url: "https://sign.test/" }, { kind: "core" }, [{ id: "a" }, { id: "b" }]),
    { message: "the window has the web plugins a, b; name one with plugin=<id>" });
});

test("the view of a shown modal reads the frame text size, because it is in no card", { timeout: 5000 }, async () => {
  await noModals();
  single([view("tab-aaaaa1", PLAIN)]);
  const { tab } = await openModal("https://sign.test/size");
  opened += 1;
  const { surfaceTextSize } = await import("../text-size.js");
  assert.equal(typeof surfaceTextSize(tab), "number", "the modal has no text size");
});

// The controls of the frame of a modal are elements of the window (docs/spec/plugins.md#presentations): the view of a modal starts with
// their declarations and registers them, and core.modal.place and core.modal.close stay commands of the main page that no view registers.
test("the view of a modal registers the elements of its frame, and no view registers the commands of the modals", { timeout: 5000 }, async () => {
  await noModals();
  single([view("tab-aaaaa1", PLAIN)]);
  const { tab } = await openModal("https://sign.test/elements");
  opened += 1;
  const declarations = registry.surfaceDeclarations();
  assert.deepEqual(declarations.element.map(({ name }) => name).filter((name) => name.startsWith("core.modal.")),
    ["core.modal.place", "core.modal.places", "core.modal.close"]);
  assert.equal(declarations.commands.some(({ name }) => name.startsWith("core.modal.")), false, "a view starts with a command of the modals");
  for (const name of ["core.modal.place", "core.modal.places", "core.modal.close"]) registry.registered({ surface: tab, kind: "element", name });
  assert.throws(() => registry.registered({ surface: tab, kind: "command", name: "core.modal.place" }),
    { message: `surface ${tab} registered undeclared command core.modal.place` });
});
